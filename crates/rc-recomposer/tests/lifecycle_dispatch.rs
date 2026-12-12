mod support;

use std::cell::{
    Cell,
    RefCell,
};
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};
use std::rc::Rc;
use typed_tls::typed_tls;

use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
};
use okinawa_lifecycle_tls::LifecycleOccurrenceExt;
use okinawa_rc_state::{
    RcState,
    RcStateListener,
};
use okinawa_rc_state_tls::{
    RcStateChannel,
    RcStateExt,
};
use okinawa_recomposer::{
    DependencyEvent,
    Recomposer,
};
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::RestartableScopeExt;

typed_tls!(Channel: dyn RcStateListener);
impl RcStateChannel for Channel {}

type RcRecomposer = support::TestRecomposer<Channel>;

struct OnActivation<F>(F);

impl<F: FnMut() + 'static> LifecycleObserver for OnActivation<F> {
    fn on_activated(&mut self) {
        (self.0)();
    }
}

#[test]
fn direct_recomposer_dispatches_after_the_whole_initial_body() {
    let recomposer = Recomposer::<u8>::new();
    let activated = Rc::new(Cell::new(false));
    let inside_callback = activated.clone();
    let effect = LifecycleObserverHolder::new(OnActivation(move || inside_callback.set(true)));
    let root = RestartableScopeHolder::new(move |()| effect.occur());
    let result = recomposer.run_initial(|| {
        root.call(());

        assert!(!activated.get()); // A closed root is not the outer pass boundary.

        42
    });

    assert_eq!(result, 42);
    assert!(activated.get());

    recomposer.dispose();
}

#[test]
fn dispatch_waits_for_the_entire_pending_scope_drain() {
    let recomposer = RcRecomposer::new();
    let shown = RcState::new(false);
    let events = Rc::new(RefCell::new(Vec::new()));
    let make_child = |name, activated| {
        let shown = shown.clone();
        let events = events.clone();
        let callback_events = events.clone();
        let effect = LifecycleObserverHolder::new(OnActivation(move || {
            callback_events.borrow_mut().push(activated);
        }));

        RestartableScopeHolder::new(move |()| {
            events.borrow_mut().push(name);

            if shown.get::<Channel>() {
                effect.occur();
            }
        })
    };
    let first = make_child("calculate first", "activate first");
    let second = make_child("calculate second", "activate second");
    let root = RestartableScopeHolder::new(move |()| {
        first.call(());
        second.call(());
    });

    recomposer.run_initial(|| root.call(()));
    events.borrow_mut().clear();
    recomposer.with_observation(|| shown.set::<Channel>(true));

    recomposer.recompose();
    assert_eq!(
        *events.borrow(),
        [
            "calculate first",
            "calculate second",
            "activate first",
            "activate second",
        ]
    );

    recomposer.dispose();
}

#[test]
fn lifecycle_writes_have_state_context_and_remain_pending_for_the_next_call() {
    let recomposer = RcRecomposer::new();
    let value = RcState::new(0);
    let writer = value.clone();
    let effect = LifecycleObserverHolder::new(OnActivation(move || {
        writer.set::<Channel>(writer.get::<Channel>() + 1);
    }));
    let output = Rc::new(Cell::new(0));
    let runs = Rc::new(Cell::new(0));
    let in_scope = output.clone();
    let counter = runs.clone();
    let reader = value.clone();
    let root = RestartableScopeHolder::new(move |()| {
        effect.occur();
        in_scope.set(reader.get::<Channel>());
        counter.set(counter.get() + 1);
    });

    recomposer.run_initial(|| root.call(()));

    assert_eq!(value.get_with_listener(&|_| {}), 1);
    assert_eq!(output.get(), 0);
    assert_eq!(runs.get(), 1);
    recomposer.recompose();
    assert_eq!(output.get(), 1);
    assert_eq!(runs.get(), 2);

    recomposer.dispose();
}

#[test]
fn lifecycle_panic_from_pending_drain_drops_remaining_events_and_poisons() {
    let recomposer = RcRecomposer::new();
    let shown = RcState::new(false);
    let in_scope = shown.clone();
    let later_callback = Rc::new(Cell::new(false));
    let later = later_callback.clone();
    let first = LifecycleObserverHolder::new(OnActivation(|| panic!("activation failed")));
    let second = LifecycleObserverHolder::new(OnActivation(move || later.set(true)));
    let root = RestartableScopeHolder::new(move |()| {
        if in_scope.get::<Channel>() {
            first.occur();
            second.occur();
        }
    });

    recomposer.run_initial(|| root.call(()));
    recomposer.with_observation(|| shown.set::<Channel>(true));

    assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());
    assert!(!later_callback.get());
    assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());
    assert!(!later_callback.get());
}

#[test]
fn same_recomposer_cannot_start_a_pass_during_lifecycle_dispatch() {
    for initialize in [false, true] {
        let recomposer = Recomposer::<u8>::new();
        let nested = recomposer.clone();
        let called = Rc::new(Cell::new(false));
        let in_callback = called.clone();
        let effect = LifecycleObserverHolder::new(OnActivation(move || {
            // This dependency may be dirtied outside the graph pass, but its
            // calculation cannot be entered from inside lifecycle dispatch.
            nested.dependency_event(DependencyEvent::Changed(1));

            if initialize {
                nested.run_initial(|| in_callback.set(true));
            } else {
                nested.recompose();
            }
        }));
        let in_scope = recomposer.clone();
        let runs = Rc::new(Cell::new(0));
        let counter = runs.clone();
        let root = RestartableScopeHolder::new(move |()| {
            counter.set(counter.get() + 1);
            in_scope.dependency_event(DependencyEvent::Read(1));
            effect.occur();
        });
        let panic = catch_unwind(AssertUnwindSafe(|| {
            recomposer.run_initial(|| root.call(()))
        }))
        .expect_err("reentrant calculation must panic");

        assert_eq!(
            panic.downcast_ref::<&str>().copied(),
            Some("okinawa_recomposer.contract: composition during lifecycle dispatch",)
        );
        assert!(!called.get());
        assert_eq!(runs.get(), 1);
        assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());
    }
}
