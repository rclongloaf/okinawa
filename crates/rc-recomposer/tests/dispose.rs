mod support;

use okinawa_rc_state::RcStateListener;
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
use okinawa_lifecycle_tls::{
    LifecycleObserverSlotGroupExt,
    LifecycleOccurrenceExt,
};

type RcRecomposer = support::TestRecomposer<RcChannel>;

use okinawa_rc_state::RcState;
use okinawa_rc_state_tls::{
    RcStateChannel,
    RcStateExt,
};
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::RestartableScopeExt;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;

const DISPOSED: &str = "okinawa_recomposer.contract: disposed recomposer reused";
const POISONED: &str = "okinawa_recomposer.contract: poisoned recomposer reused";

fn assert_panic(message: &str, body: impl FnOnce()) {
    let payload = catch_unwind(AssertUnwindSafe(body)).expect_err("expected panic");
    let actual = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str));

    assert_eq!(actual, Some(message));
}

struct RecordingObserver {
    name: &'static str,
    events: Rc<RefCell<Vec<String>>>,
}

impl LifecycleObserver for RecordingObserver {
    fn on_activated(&mut self) {
        self.events.borrow_mut().push(format!("+{}", self.name));
    }

    fn on_deactivated(&mut self) {
        self.events.borrow_mut().push(format!("-{}", self.name));
    }

    fn on_activation_cancelled(&mut self) {
        self.events.borrow_mut().push(format!("!{}", self.name));
    }
}

fn observer(name: &'static str, events: &Rc<RefCell<Vec<String>>>) -> LifecycleObserverHolder {
    LifecycleObserverHolder::new(RecordingObserver {
        name,
        events: events.clone(),
    })
}

struct OnDeactivate<F>(F);

impl<F: FnMut() + 'static> LifecycleObserver for OnDeactivate<F> {
    fn on_deactivated(&mut self) {
        (self.0)();
    }
}

#[test]
fn dispose_retires_in_reverse_order_clears_slots_and_releases_scope_captures() {
    let recomposer = RcRecomposer::new();
    let events = Rc::new(RefCell::new(Vec::new()));
    let events_for_root = events.clone();
    let events_for_child = events.clone();
    let child = RestartableScopeHolder::new(move |()| {
        observer("inner", &events_for_child).occur();
    });
    let marker = Rc::new(());
    let weak = Rc::downgrade(&marker);
    let runs = Rc::new(Cell::new(0));
    let runs_for_root = runs.clone();
    let source = RcState::new(0);
    let source_for_root = source.clone();
    let retained_slots = Rc::new(RefCell::new(None));
    let slots_for_root = retained_slots.clone();
    let root = RestartableScopeHolder::new(move |group: TrackedSlotGroup| {
        drop(marker.clone());
        runs_for_root.set(runs_for_root.get() + 1);
        source_for_root.get::<RcChannel>();

        let slots = group.occur();

        *slots_for_root.borrow_mut() = Some(slots.clone());
        slots.enter(|slots| {
            slots.remember_occurred_lifecycle_observer(|| RecordingObserver {
                name: "outer",
                events: events_for_root.clone(),
            });
            child.call(());
            observer("last", &events_for_root).occur();
        });
    });
    let group = TrackedSlotGroup::new();

    recomposer.run_initial(|| root.call(group.clone()));
    drop(root);

    assert!(weak.upgrade().is_some());
    assert_eq!(&*events.borrow(), &["+outer", "+inner", "+last"]);

    events.borrow_mut().clear();

    // Dirty work must be retired, not recomputed by dispose.
    recomposer.with_observation(|| source.set::<RcChannel>(1));
    recomposer.dispose();

    assert_eq!(runs.get(), 1);
    assert!(weak.upgrade().is_none());
    assert_eq!(&*events.borrow(), &["-last", "-inner", "-outer"]);
    assert_eq!(
        retained_slots
            .borrow()
            .as_ref()
            .unwrap()
            .enter(|slots| slots.remember(|| 123_u32)),
        123
    );
}

#[test]
fn dispose_deactivates_the_current_observer_after_completed_passes() {
    for reuse in [false, true] {
        let recomposer = RcRecomposer::new();
        let events = Rc::new(RefCell::new(Vec::new()));
        let a = observer("a", &events);

        let b = if reuse {
            a.clone()
        } else {
            observer("b", &events)
        };

        let phase = RcState::new(0);
        let phase_for_root = phase.clone();
        let root = RestartableScopeHolder::new(move |()| match phase_for_root.get::<RcChannel>() {
            0 => a.occur(),
            1 => (),
            _ => b.occur(),
        });

        recomposer.run_initial(|| root.call(()));

        for value in [1, 2] {
            recomposer.with_observation(|| phase.set::<RcChannel>(value));
            recomposer.recompose();
        }

        recomposer.dispose();

        let expected = if reuse {
            vec!["+a", "-a", "+a", "-a"]
        } else {
            vec!["+a", "-a", "+b", "-b"]
        };

        assert_eq!(&*events.borrow(), &expected);
    }
}

#[test]
fn disposal_callbacks_can_use_state_but_cannot_reenter_the_closed_recomposer() {
    let recomposer = RcRecomposer::new();
    let callback_recomposer = recomposer.clone();
    let state = RcState::new(1);
    let state_for_observer = state.clone();
    let effect = LifecycleObserverHolder::new(OnDeactivate(move || {
        state_for_observer.set::<RcChannel>(state_for_observer.get::<RcChannel>() + 1);
        assert_panic(DISPOSED, || callback_recomposer.dispose());
        assert_panic(DISPOSED, || {
            callback_recomposer.recompose();
        });
    }));
    let root = RestartableScopeHolder::new(move |()| effect.occur());

    recomposer.run_initial(|| root.call(()));
    recomposer.dispose();

    assert_eq!(state.get_with_listener(&|_| {}), 2);

    assert_panic(DISPOSED, || {
        recomposer.with_observation(|| state.set::<RcChannel>(3))
    });

    assert_eq!(state.get_with_listener(&|_| {}), 2);
}

#[test]
fn disposal_is_terminal_even_before_initialization_and_for_all_clones() {
    let recomposer = RcRecomposer::new();
    let other = recomposer.clone();

    recomposer.dispose();
    assert_panic(DISPOSED, || other.dispose());
    assert_panic(DISPOSED, || other.run_initial(|| panic!("must not run")));
    assert_panic(DISPOSED, || {
        other.recompose();
    });
}

#[test]
fn disposal_during_a_scope_panics_and_poisons_without_dispatching() {
    let recomposer = RcRecomposer::new();
    let nested = recomposer.clone();
    let root = RestartableScopeHolder::new(move |()| nested.dispose());

    assert_panic(
        "okinawa_recomposer.contract: lifecycle dispatch during an active pass",
        || {
            recomposer.run_initial(|| root.call(()));
        },
    );
    assert_panic(POISONED, || recomposer.dispose());
}

#[test]
fn disposal_during_activation_is_rejected() {
    struct DisposeOnActivation(RcRecomposer);

    impl LifecycleObserver for DisposeOnActivation {
        fn on_activated(&mut self) {
            self.0.dispose();
        }
    }

    let recomposer = RcRecomposer::new();
    let effect = LifecycleObserverHolder::new(DisposeOnActivation(recomposer.clone()));
    let root = RestartableScopeHolder::new(move |()| effect.occur());

    assert_panic(
        "okinawa_recomposer.contract: nested lifecycle dispatch",
        || {
            recomposer.run_initial(|| root.call(()));
        },
    );
    assert_panic(POISONED, || recomposer.dispose());
}

#[test]
fn disposal_panic_drops_remaining_callbacks_without_retry() {
    let recomposer = RcRecomposer::new();
    let called = Rc::new(Cell::new(false));
    let called_for_observer = called.clone();
    let first = LifecycleObserverHolder::new(OnDeactivate(move || called_for_observer.set(true)));
    let last = LifecycleObserverHolder::new(OnDeactivate(|| panic!("dispose failure")));
    let root = RestartableScopeHolder::new(move |()| {
        first.occur();
        last.occur();
    });

    recomposer.run_initial(|| root.call(()));
    assert_panic("dispose failure", || recomposer.dispose());

    assert!(!called.get());

    assert_panic(POISONED, || recomposer.dispose());
}

typed_tls!(RcChannel: dyn RcStateListener);
impl RcStateChannel for RcChannel {}
