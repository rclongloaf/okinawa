use std::cell::{
    Cell,
    RefCell,
};
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};
use std::rc::Rc;

use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
};
use okinawa_lifecycle_tls::LifecycleOccurrenceExt;
use okinawa_rc_recomposer::{
    ObservationChain,
    RcRecomposer,
    ResultRecomposer,
    SubscribedRcRecomposer,
    observe,
    observe_with_result,
    with_result_state,
};
use okinawa_rc_state::RcStateEvent;
use okinawa_rc_state_tls::ScopedRcState;
use okinawa_rc_state_tls_default::{
    DefaultChannel,
    DefaultRelayKey,
};
use okinawa_rc_state_tls_relay_slotmap::RcStateEventRelay;
use typed_tls::{
    TlsKey,
    typed_tls,
};

#[test]
#[should_panic(
    expected = "typed_tls.contract: no value installed for okinawa_rc_state_tls_default::DefaultRelayKey"
)]
fn subscribed_start_requires_an_installed_relay() {
    SubscribedRcRecomposer::<DefaultChannel>::start_subscribed::<()>(|| {
        panic!("composition must not run")
    });
}

#[test]
fn subscribed_start_returns_initial_output_and_unsubscribes_on_drop() {
    let relay = RcStateEventRelay::<DefaultChannel>::new();
    let source = ScopedRcState::<_, DefaultChannel>::new(3);
    let renders = Rc::new(Cell::new(0));

    relay.with_installed(|| {
        let input = source.clone();
        let runs = renders.clone();
        let (recomposer, result) =
            SubscribedRcRecomposer::<DefaultChannel>::start_subscribed(move || {
                runs.set(runs.get() + 1);
                input.get() * 2
            });

        assert_eq!(renders.get(), 1);
        assert_eq!(result, 6);
        source.set(4);
        assert_eq!(renders.get(), 1);
        recomposer.recompose();
        assert_eq!(renders.get(), 2);

        assert!(relay.has_subscriptions());
        drop(recomposer);
        assert!(!relay.has_subscriptions());
        source.set(5);
    });
}

#[test]
fn result_state_keeps_the_same_handle_across_passes() {
    let source = ScopedRcState::<_, DefaultChannel>::new(20);
    let input = source.clone();

    RcRecomposer::<DefaultChannel>::start_with_observation(
        with_result_state::<DefaultChannel, _>(move || input.get() * 2),
        |recomposer, result| {
            let recomposer = ResultRecomposer::new(recomposer, result.clone());
            assert_eq!(recomposer.recompose(), 40);
            source.set(21);
            assert_eq!(result.get(), 40);

            assert_eq!(recomposer.recompose(), 42);
            assert_eq!(result.get(), 42);
        },
    );
}

#[test]
fn scoped_result_recomposer_passes_the_wrapper_to_the_observation_block() {
    let source = ScopedRcState::<_, DefaultChannel>::new(20);
    let input = source.clone();

    let value = ResultRecomposer::<DefaultChannel, _>::start_with_observation(
        move || input.get() * 2,
        |recomposer| {
            assert_eq!(recomposer.recompose(), 40);

            source.set(21);
            recomposer.recompose()
        },
    );
    assert_eq!(value, 42);
}

#[test]
fn subscribed_result_recomposer_returns_the_first_value_before_draining_pending_work() {
    struct SetOnActivate(ScopedRcState<i32, DefaultChannel>);

    impl LifecycleObserver for SetOnActivate {
        fn on_activated(&mut self) {
            self.0.set(21);
        }
    }

    let relay = RcStateEventRelay::<DefaultChannel>::new();
    let source = ScopedRcState::<_, DefaultChannel>::new(20);
    let input = source.clone();
    let update = LifecycleObserverHolder::new(SetOnActivate(source.clone()));

    relay.with_installed(|| {
        let (recomposer, result) =
            ResultRecomposer::<DefaultChannel, _>::start_subscribed(move || {
                update.occur();
                input.get() * 2
            });
        assert!(relay.has_subscriptions());
        assert_eq!(result, 40);
        assert_eq!(source.get(), 21);

        assert_eq!(recomposer.recompose(), 42);

        drop(recomposer);
        assert!(!relay.has_subscriptions());
    });
}

#[test]
fn observation_start_forwards_to_the_previous_listener_and_restores_it() {
    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let log = RefCell::new(Vec::new());
    let previous = |event| log.borrow_mut().push(event);
    let input = source.clone();

    DefaultChannel::set(&previous, || {
        RcRecomposer::<DefaultChannel>::start_with_observation(
            move || input.get(),
            |recomposer, result| {
                assert_eq!(result, 1);
                source.set(2);
                recomposer.recompose();
            },
        );
        let observed = log.borrow().len();
        assert_eq!(observed, 4);
        source.get();
        assert_eq!(log.borrow().len(), observed + 1);
    });
    assert!(!DefaultChannel::is_set());
}

#[test]
fn scoped_recomposition_tracks_reads_and_forwards_to_the_current_listener() {
    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let input = source.clone();
    let events = RefCell::new(Vec::new());

    RcRecomposer::<DefaultChannel>::start_with_observation(
        move || input.get(),
        |recomposer, result| {
            assert_eq!(result, 1);
            source.set(2);
            DefaultChannel::set(&|event| events.borrow_mut().push(event), || {
                recomposer.recompose();
            });
            assert!(matches!(
                events.borrow().as_slice(),
                [RcStateEvent::Read(_)]
            ));
        },
    );
}

struct OnDeactivate<F>(F);
impl<F: FnMut() + 'static> LifecycleObserver for OnDeactivate<F> {
    fn on_deactivated(&mut self) {
        (self.0)();
    }
}

#[test]
fn drop_runs_final_lifecycle_with_state_access_in_both_modes() {
    let relay = Rc::new(RcStateEventRelay::<DefaultChannel>::new());
    for subscribed in [false, true] {
        let source = ScopedRcState::<_, DefaultChannel>::new(1);
        let input = source.clone();
        let relay_for_observer = relay.clone();
        let observer = LifecycleObserverHolder::new(OnDeactivate(move || {
            assert!(!relay_for_observer.has_subscriptions());
            input.set(input.get() + 1);
        }));
        let composition = move || observer.occur();
        if subscribed {
            relay.with_installed(|| {
                let (recomposer, ()) =
                    SubscribedRcRecomposer::<DefaultChannel>::start_subscribed(move || {
                        composition()
                    });
                assert!(relay.has_subscriptions());
                drop(recomposer);
                assert_eq!(source.get(), 2);
            });
        } else {
            let log = Rc::new(RefCell::new(Vec::new()));
            DefaultChannel::set(&|event| log.borrow_mut().push(event), || {
                RcRecomposer::<DefaultChannel>::start_with_observation(composition, |_, ()| {
                    assert_eq!(source.get(), 1)
                });
                assert_eq!(source.get(), 2);
            });
        }
    }
}

#[test]
fn a_failed_pass_keeps_its_subscription_silent_until_drop() {
    let relay = RcStateEventRelay::<DefaultChannel>::new();
    let source = ScopedRcState::<_, DefaultChannel>::new(false);
    let input = source.clone();

    relay.with_installed(|| {
        let (recomposer, ()) =
            SubscribedRcRecomposer::<DefaultChannel>::start_subscribed(move || {
                assert!(!input.get(), "calculation failure");
            });
        source.set(true);
        assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());
        assert!(relay.has_subscriptions());
        source.set(false);
        let panic = catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).unwrap_err();
        assert_eq!(
            panic.downcast_ref::<&str>(),
            Some(&"okinawa_recomposer.contract: poisoned recomposer reused"),
        );
        drop(recomposer);
        assert!(!relay.has_subscriptions());
    });
}

typed_tls!(DuringComposition: dyn Fn());

#[test]
fn recompose_rejects_reentry_and_drops_later_outputs_in_both_modes() {
    struct Output(u32, Rc<RefCell<Vec<u32>>>);

    impl Drop for Output {
        fn drop(&mut self) {
            self.1.borrow_mut().push(self.0);
        }
    }

    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let composition = || {
        let input = source.clone();
        let drops = Rc::new(RefCell::new(Vec::new()));
        move || {
            let _ = DuringComposition::try_with(|callback| callback());
            Output(input.get(), drops.clone())
        }
    };
    let check = |recompose: &dyn Fn(), result: Output| {
        let next = result.0 + 1;
        let drops = result.1.clone();
        assert!(drops.borrow().is_empty());
        source.set(next);
        let calls = Cell::new(0);
        let reenter = || {
            let panic = catch_unwind(AssertUnwindSafe(|| {
                recompose();
            }))
            .unwrap_err();
            assert_eq!(
                panic.downcast_ref::<&str>(),
                Some(&"okinawa_rc_recomposer: recursive recomposition"),
            );
            calls.set(calls.get() + 1);
        };
        DuringComposition::set(&reenter, recompose);
        assert_eq!(calls.get(), 1);
        assert_eq!(*drops.borrow(), [next]);
        let result_value = result.0;
        drop(result);
        assert_eq!(*drops.borrow(), [next, result_value]);
    };

    RcRecomposer::<DefaultChannel>::start_with_observation(composition(), |recomposer, result| {
        check(&|| recomposer.recompose(), result);
    });

    let relay = RcStateEventRelay::<DefaultChannel>::new();
    relay.with_installed(|| {
        let (recomposer, result) =
            SubscribedRcRecomposer::<DefaultChannel>::start_subscribed(composition());
        check(&|| recomposer.recompose(), result);
    });
}

#[test]
fn a_pass_keeps_its_subscription_registered_and_forwards_reads() {
    let relay = RcStateEventRelay::<DefaultChannel>::new();
    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let reads = RefCell::new(Vec::new());
    let previous = |event| {
        if matches!(event, RcStateEvent::Read(_)) {
            reads.borrow_mut().push(relay.has_subscriptions());
        }
    };

    DefaultChannel::set(&previous, || {
        relay.with_installed(|| {
            let input = source.clone();
            let (recomposer, result) =
                SubscribedRcRecomposer::<DefaultChannel>::start_subscribed(move || input.get());
            assert_eq!(result, 1);
            assert_eq!(*reads.borrow(), [true]);

            source.set(2);
            recomposer.recompose();
            assert_eq!(*reads.borrow(), [true, true]);
        });
    });
}

#[test]
fn starting_during_dispatch_panics_before_running_the_composition() {
    let relay = RcStateEventRelay::<DefaultChannel>::new();
    let source = ScopedRcState::<_, DefaultChannel>::new(1);

    relay.with_installed(|| {
        let _observer = DefaultRelayKey::with(|relay| {
            relay.subscribe(Rc::new(move |event| {
                if matches!(event, RcStateEvent::Changed(_)) {
                    let _recomposer =
                        SubscribedRcRecomposer::<DefaultChannel>::start_subscribed::<()>(|| {
                            panic!("composition must not run")
                        });
                }
            }))
        });
        let panic = catch_unwind(AssertUnwindSafe(|| source.set(2))).unwrap_err();
        assert_eq!(
            panic.downcast_ref::<&str>(),
            Some(&"okinawa_rc_state_tls_relay_slotmap: cannot subscribe during dispatch"),
        );
    });
}

#[test]
fn a_disposal_panic_does_not_replace_an_unwinding_observation_block() {
    let effect = LifecycleObserverHolder::new(OnDeactivate(|| panic!("disposal failed")));
    let panic = catch_unwind(AssertUnwindSafe(|| {
        RcRecomposer::<DefaultChannel>::start_with_observation(
            move || effect.occur(),
            |_, ()| panic!("observation failed"),
        );
    }))
    .unwrap_err();

    assert_eq!(panic.downcast_ref::<&str>(), Some(&"observation failed"));
    assert!(!DefaultChannel::is_set());
}

#[test]
fn chained_observations_forward_writes_during_startup_and_the_body() {
    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let left = source.clone();
    let right = source.clone();
    let mut first_run = true;
    let observations = observe::<DefaultChannel, _>(move || left.get()).then(observe::<
        DefaultChannel,
        _,
    >(move || {
        if std::mem::take(&mut first_run) {
            right.set(2);
        }
        format!("value {}", right.get())
    }));
    let log = RefCell::new(Vec::new());
    let previous = |event| log.borrow_mut().push(event);

    DefaultChannel::set(&previous, || {
        observations.run(|((left, left_result), (right, right_result))| {
            assert_eq!(left_result, 1);
            assert_eq!(right_result, "value 2");
            left.recompose();

            source.set(3);
            // The outer recomposer can drain while the inner listener is current.
            left.recompose();
            right.recompose();
        });

        assert_eq!(log.borrow().len(), 9);
        source.get();
        assert_eq!(log.borrow().len(), 10);
    });
    assert!(!DefaultChannel::is_set());
}

#[test]
fn an_observation_chain_disposes_in_reverse_order_when_its_body_panics() {
    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = RefCell::new(Vec::new());
    let previous = |event| log.borrow_mut().push(event);

    let input = source.clone();
    let observed = events.clone();
    let first = LifecycleObserverHolder::new(OnDeactivate(move || {
        input.get();
        observed.borrow_mut().push("first");
    }));
    let input = source.clone();
    let observed = events.clone();
    let second = LifecycleObserverHolder::new(OnDeactivate(move || {
        input.get();
        observed.borrow_mut().push("second");
    }));

    DefaultChannel::set(&previous, || {
        let panic = catch_unwind(AssertUnwindSafe(|| {
            observe::<DefaultChannel, _>(move || first.occur())
                .then(observe::<DefaultChannel, _>(move || second.occur()))
                .run(|_| panic!("chain body"));
        }))
        .unwrap_err();

        assert_eq!(panic.downcast_ref::<&str>(), Some(&"chain body"));
        assert_eq!(*events.borrow(), ["second", "first"]);
        assert_eq!(log.borrow().len(), 2);
        source.get();
        assert_eq!(log.borrow().len(), 3);
    });
    assert!(!DefaultChannel::is_set());
}

#[test]
fn observation_chains_mix_result_wrappers_and_initial_values() {
    let count = ScopedRcState::<_, DefaultChannel>::new(20);
    let number = count.clone();
    let label = count.clone();

    observe_with_result::<DefaultChannel, _>(move || number.get() * 2)
        .then(observe::<DefaultChannel, _>(|| "ready"))
        .then(observe_with_result::<DefaultChannel, _>(move || {
            label.get().to_string()
        }))
        .run(|((number, (_, initial_status)), label)| {
            assert_eq!(initial_status, "ready");
            assert_eq!(number.recompose(), 40);

            count.set(21);
            assert_eq!(number.recompose(), 42);
            assert_eq!(label.recompose(), "21");
        });
}

#[test]
fn observation_chains_preserve_the_types_and_tls_of_every_step() {
    let source = ScopedRcState::<_, DefaultChannel>::new(1);
    let first = source.clone();
    let second = source.clone();
    let third = source.clone();
    let fourth = source.clone();
    let fifth = source.clone();
    let events = RefCell::new(Vec::new());
    let previous = |event| events.borrow_mut().push(event);

    DefaultChannel::set(&previous, || {
        observe::<DefaultChannel, _>(move || first.get())
            .then(observe::<DefaultChannel, _>(move || {
                second.get().to_string()
            }))
            .then(observe::<DefaultChannel, _>(move || third.get() == 2))
            .then(observe::<DefaultChannel, _>(move || vec![fourth.get()]))
            .then(observe::<DefaultChannel, _>(move || fifth.get() as u64))
            .run(|((((first, second), third), fourth), fifth)| {
                let (first, first_result) = first;
                let (second, second_result) = second;
                let (third, third_result) = third;
                let (fourth, fourth_result) = fourth;
                let (fifth, fifth_result) = fifth;
                assert_eq!(first_result, 1);
                assert_eq!(second_result, "1");
                assert!(!third_result);
                assert_eq!(fourth_result, [1]);
                assert_eq!(fifth_result, 1_u64);
                source.set(2);
                first.recompose();
                second.recompose();
                third.recompose();
                fourth.recompose();
                fifth.recompose();
            });

        assert_eq!(events.borrow().len(), 12);
        source.get();
        assert_eq!(events.borrow().len(), 13);
    });
    assert!(!DefaultChannel::is_set());
}
