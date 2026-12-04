use std::cell::{
    Cell,
    RefCell,
};
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};
use std::rc::Rc;

use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_rc_state_tls_relay::{
    RcStateRelayChannel,
    RcStateSubscriptions,
    RelayChain,
    Subscription,
};
use okinawa_rc_state_tls_relay_slotmap::RcStateEventRelay;
use typed_tls::{
    TlsKey,
    typed_tls,
};

typed_tls!(TestChannel: dyn RcStateListener);
typed_tls!(TestRelayKey: dyn RcStateSubscriptions<TestChannel>);
impl RcStateChannel for TestChannel {}
impl RcStateRelayChannel for TestChannel {
    type RelayKey = TestRelayKey;
}

typed_tls!(OtherChannel: dyn RcStateListener);
typed_tls!(OtherRelayKey: dyn RcStateSubscriptions<OtherChannel>);
impl RcStateChannel for OtherChannel {}
impl RcStateRelayChannel for OtherChannel {
    type RelayKey = OtherRelayKey;
}

#[test]
fn nested_relays_find_their_channel_and_forward_to_the_previous_listener() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let state = ScopedRcState::<_, TestChannel>::new(1);
    let relay = RcStateEventRelay::<TestChannel>::new();
    let outer_listener = |_| events.borrow_mut().push("outer");
    let other = RcStateEventRelay::<OtherChannel>::new();

    TestChannel::set(&outer_listener, || {
        assert!(!TestRelayKey::is_set());
        relay.with_installed(|| {
            assert!(TestRelayKey::is_set());
            assert!(!OtherRelayKey::is_set());
            assert!(TestRelayKey::try_with(|_| ()).is_ok());
            other.with_installed(|| {
                assert!(OtherRelayKey::is_set());
                let observed = events.clone();
                let guard = TestRelayKey::with(|relay| {
                    relay.subscribe(Rc::new(move |_| observed.borrow_mut().push("subscriber")))
                });
                assert_eq!(state.get(), 1);
                drop(guard);
                assert!(!relay.has_subscriptions());
            });
            assert!(OtherRelayKey::try_with(|_| ()).is_err());
        });
        assert!(!TestRelayKey::is_set());
        state.get();
    });

    assert_eq!(*events.borrow(), ["subscriber", "outer", "outer"]);
    assert!(!TestChannel::is_set());
}

#[test]
fn a_nested_dispatch_panics_and_the_relay_can_dispatch_again() {
    let relay = RcStateEventRelay::<TestChannel>::new();
    let state = ScopedRcState::<_, TestChannel>::new(1);
    let calls = Rc::new(Cell::new(0));

    relay.with_installed(|| {
        let source = state.clone();
        let observed = calls.clone();
        let _guard = TestRelayKey::with(|relay| {
            relay.subscribe(Rc::new(move |_| {
                if observed.replace(observed.get() + 1) == 0 {
                    source.get();
                }
            }))
        });

        let panic = catch_unwind(AssertUnwindSafe(|| state.get())).unwrap_err();
        assert_eq!(
            panic.downcast_ref::<&str>(),
            Some(&"okinawa_rc_state_tls_relay_slotmap: nested dispatch"),
        );
        assert_eq!(calls.get(), 1);
        assert_eq!(state.get(), 1);
        assert_eq!(calls.get(), 2);
    });
}

#[test]
fn subscribing_during_dispatch_panics() {
    let relay = RcStateEventRelay::<TestChannel>::new();
    let state = ScopedRcState::<_, TestChannel>::new(1);

    relay.with_installed(|| {
        let guard = TestRelayKey::with(|relay| {
            relay.subscribe(Rc::new(|_| {
                let _guard = TestRelayKey::with(|relay| relay.subscribe(Rc::new(|_| {})));
            }))
        });

        let panic = catch_unwind(AssertUnwindSafe(|| state.get())).unwrap_err();
        assert_eq!(
            panic.downcast_ref::<&str>(),
            Some(&"okinawa_rc_state_tls_relay_slotmap: cannot subscribe during dispatch"),
        );
        drop(guard);
        let _guard = TestRelayKey::with(|relay| relay.subscribe(Rc::new(|_| {})));
        assert_eq!(state.get(), 1);
    });
}

#[test]
fn unsubscribing_during_dispatch_panics_before_removing_the_listener() {
    let relay = RcStateEventRelay::<TestChannel>::new();
    let state = ScopedRcState::<_, TestChannel>::new(1);
    let subscription = Rc::new(RefCell::new(None::<Box<dyn Subscription>>));

    let panic = catch_unwind(AssertUnwindSafe(|| {
        relay.with_installed(|| {
            let captured = subscription.clone();
            *subscription.borrow_mut() = Some(TestRelayKey::with(|relay| {
                relay.subscribe(Rc::new(move |_| {
                    let guard = captured.borrow_mut().take();
                    drop(guard);
                }))
            }));
            state.get();
        });
    }))
    .unwrap_err();
    assert_eq!(
        panic.downcast_ref::<&str>(),
        Some(&"okinawa_rc_state_tls_relay_slotmap: cannot unsubscribe during dispatch"),
    );
    assert!(relay.has_subscriptions());
    assert!(!TestChannel::is_set());
}

#[test]
fn leaving_a_relay_with_live_subscriptions_panics_and_restores_tls() {
    let relay = RcStateEventRelay::<TestChannel>::new();
    let result = catch_unwind(AssertUnwindSafe(|| {
        relay.with_installed(|| TestRelayKey::with(|relay| relay.subscribe(Rc::new(|_| {}))))
    }));
    assert!(result.is_err());
    assert!(!TestRelayKey::is_set());
    assert!(!TestChannel::is_set());
    assert!(!relay.has_subscriptions());

    relay.with_installed(|| {});
}

#[test]
fn subscriptions_can_be_dropped_out_of_order() {
    let relay = RcStateEventRelay::<TestChannel>::new();
    let calls = Rc::new(Cell::new(0));
    let state = ScopedRcState::<_, TestChannel>::new(1);

    relay.with_installed(|| {
        let first = TestRelayKey::with(|relay| {
            relay.subscribe(Rc::new(|_| panic!("removed subscriber called")))
        });
        let recorded = calls.clone();
        let second = TestRelayKey::with(|relay| {
            relay.subscribe(Rc::new(move |_| recorded.set(recorded.get() + 1)))
        });
        drop(first);
        state.get();
        assert_eq!(calls.get(), 1);
        drop(second);
    });
}

#[test]
fn nested_relays_on_one_channel_dispatch_to_inner_then_outer() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let state = ScopedRcState::<_, TestChannel>::new(1);
    let outer = RcStateEventRelay::<TestChannel>::new();
    let inner = RcStateEventRelay::<TestChannel>::new();

    outer.with_installed(|| {
        let observed = events.clone();
        let _outer = TestRelayKey::with(|relay| {
            relay.subscribe(Rc::new(move |_| observed.borrow_mut().push("outer")))
        });

        inner.with_installed(|| {
            let observed = events.clone();
            let _inner = TestRelayKey::with(|relay| {
                relay.subscribe(Rc::new(move |_| observed.borrow_mut().push("inner")))
            });
            state.get();
        });
        state.get();
    });

    assert_eq!(*events.borrow(), ["inner", "outer", "outer"]);
}

#[test]
fn chained_relays_forward_per_channel_and_restore_tls_after_unwind() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let source = ScopedRcState::<_, TestChannel>::new(1);
    let other_source = ScopedRcState::<_, OtherChannel>::new(2);
    let outer = RcStateEventRelay::<TestChannel>::new();
    let other = RcStateEventRelay::<OtherChannel>::new();
    let inner = RcStateEventRelay::<TestChannel>::new();
    let previous = |_| events.borrow_mut().push("previous");

    TestChannel::set(&previous, || {
        let panic = catch_unwind(AssertUnwindSafe(|| {
            outer.with_installed(|| {
                let observed = events.clone();
                let _first = TestRelayKey::with(|relay| {
                    relay.subscribe(Rc::new(move |_| observed.borrow_mut().push("outer")))
                });
                other.then(&inner).run(|| {
                    let observed = events.clone();
                    let _second = OtherRelayKey::with(|relay| {
                        relay.subscribe(Rc::new(move |_| observed.borrow_mut().push("other")))
                    });
                    let observed = events.clone();
                    let _last = TestRelayKey::with(|relay| {
                        relay.subscribe(Rc::new(move |_| observed.borrow_mut().push("inner")))
                    });
                    source.get();
                    other_source.get();
                    panic!("leave the chain");
                });
            });
        }))
        .unwrap_err();

        assert_eq!(panic.downcast_ref::<&str>(), Some(&"leave the chain"));
        assert!(!TestRelayKey::is_set());
        assert!(!OtherRelayKey::is_set());
        assert!(!OtherChannel::is_set());
        assert!(!outer.has_subscriptions());
        assert!(!inner.has_subscriptions());
        assert!(!other.has_subscriptions());
        source.get();
    });

    assert_eq!(
        *events.borrow(),
        ["inner", "outer", "previous", "other", "previous"]
    );
}

#[test]
fn relay_chains_forward_through_each_installation() {
    struct RecordingRelay<'a> {
        relay: &'a RcStateEventRelay<TestChannel>,
        events: Rc<RefCell<Vec<usize>>>,
        index: usize,
    }

    impl RelayChain for RecordingRelay<'_> {
        fn run<R>(self, body: impl FnOnce() -> R) -> R {
            let Self {
                relay,
                events,
                index,
            } = self;
            relay.with_installed(|| {
                let _guard = TestRelayKey::with(|relay| {
                    relay.subscribe(Rc::new(move |_| events.borrow_mut().push(index)))
                });
                body()
            })
        }
    }

    let events = Rc::new(RefCell::new(Vec::new()));
    let source = ScopedRcState::<_, TestChannel>::new(1);
    let relays: [_; 5] = std::array::from_fn(|_| RcStateEventRelay::<TestChannel>::new());
    let [first, second, third, fourth, fifth] = std::array::from_fn(|index| RecordingRelay {
        relay: &relays[index],
        events: events.clone(),
        index,
    });
    let previous = |_| events.borrow_mut().push(5);

    TestChannel::set(&previous, || {
        let output = first
            .then(second)
            .then(third)
            .then(fourth)
            .then(fifth)
            .run(|| source.get());

        assert_eq!(output, 1);
        assert!(!TestRelayKey::is_set());
        source.get();
    });

    assert_eq!(*events.borrow(), [4, 3, 2, 1, 0, 5, 5]);
    assert!(!TestChannel::is_set());
}
