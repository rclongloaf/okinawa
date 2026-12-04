use okinawa_lifecycle::LifecycleObserver;
use okinawa_lifecycle_tls::LifecycleObserverSlotGroupExt;
use okinawa_recomposer::{
    DependencyEvent,
    Recomposer,
};
use okinawa_scope::{
    CacheValidity,
    ErasedRecomposeScopeHolder,
    RecomposeScopeEvent,
    RecomposeScopeHolder,
    RecomposeScopeKey,
    RecomposeScopeListener,
};
use okinawa_scope_slots_tls::RecomposeScopeSlotsExt;
use okinawa_scope_tls::RecomposeScopeExt;
use std::{
    cell::{
        Cell,
        RefCell,
    },
    rc::Rc,
};

#[test]
fn cached_calls_and_recalculations_preserve_slots() {
    let recomposer = Recomposer::<u8>::new();
    let executions = Rc::new(Cell::new(0));
    let recorded = executions.clone();
    let reader = recomposer.clone();
    let mut count = 0;
    let child = RecomposeScopeHolder::new_with_slots(move |input: usize, slots| {
        reader.dependency_event(DependencyEvent::Read(1));
        count += 1;
        recorded.set(count);

        (slots.remember(|| Rc::new(42)), input)
    });
    let input = Rc::new(Cell::new(0));
    let read_input = input.clone();
    let reader = recomposer.clone();
    let nested = child.clone();
    let root = RecomposeScopeHolder::new(move |()| {
        reader.dependency_event(DependencyEvent::Read(0));
        nested.call(read_input.get());
    });

    recomposer.run_initial(|| root.call(()));

    let original = child.cached_output().unwrap().0;

    assert_eq!(executions.get(), 1);

    recomposer.dependency_event(DependencyEvent::Changed(0));
    recomposer.recompose();

    assert_eq!(
        executions.get(),
        1,
        "unchanged input returns the child's cache"
    );

    recomposer.dependency_event(DependencyEvent::Changed(1));
    recomposer.recompose();

    assert_eq!(
        executions.get(),
        2,
        "isolated recomposition executes the child"
    );
    assert!(Rc::ptr_eq(&original, &child.cached_output().unwrap().0));

    input.set(7);
    recomposer.dependency_event(DependencyEvent::Changed(0));
    recomposer.recompose();

    let (remembered, output) = child.cached_output().unwrap();

    assert_eq!(executions.get(), 3);
    assert_eq!(output, 7);
    assert!(Rc::ptr_eq(&original, &remembered));

    recomposer.dispose();
}

struct SlotValue(Rc<RefCell<Vec<&'static str>>>);

impl Drop for SlotValue {
    fn drop(&mut self) {
        self.0.borrow_mut().push("drop");
    }
}

struct Observer(Rc<RefCell<Vec<&'static str>>>);

impl LifecycleObserver for Observer {
    fn on_activated(&mut self) {
        self.0.borrow_mut().push("activate");
    }

    fn on_deactivated(&mut self) {
        self.0.borrow_mut().push("deactivate");
    }
}

#[test]
fn retired_scope_clears_slots_after_observers_and_reenters_with_fresh_values() {
    let recomposer = Recomposer::<()>::new();
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    let child = RecomposeScopeHolder::new_with_slots(move |(), slots| {
        slots.remember(|| Rc::new(SlotValue(recorded.clone())));
        slots.remember_occurred_lifecycle_observer(|| Observer(recorded.clone()));
    });
    let visible = Rc::new(Cell::new(true));
    let read_visible = visible.clone();
    let reader = recomposer.clone();
    let nested = child.clone();
    let root = RecomposeScopeHolder::new(move |()| {
        reader.dependency_event(DependencyEvent::Read(()));

        if read_visible.get() {
            nested.call(());
        }
    });

    recomposer.run_initial(|| root.call(()));

    assert_eq!(*events.borrow(), ["activate"]);

    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(
        *events.borrow(),
        ["activate"],
        "cache must retain the slot lifecycle"
    );

    visible.set(false);
    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(*events.borrow(), ["activate", "deactivate", "drop"]);

    visible.set(true);
    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(
        *events.borrow(),
        ["activate", "deactivate", "drop", "activate"]
    );

    recomposer.dispose();

    assert_eq!(
        *events.borrow(),
        [
            "activate",
            "deactivate",
            "drop",
            "activate",
            "deactivate",
            "drop"
        ]
    );

    // Keeping the holder alive must not postpone slot cleanup.
    assert_eq!(child.cached_output(), Some(()));
}

struct DirectScopeListener;

impl RecomposeScopeListener for DirectScopeListener {
    fn on_scope_occurrence(&self, _: ErasedRecomposeScopeHolder) {}

    fn validate_scope(&self, _: &RecomposeScopeKey) -> CacheValidity {
        CacheValidity::Valid
    }

    fn on_scope_event(&self, _: RecomposeScopeEvent) {}
}

#[test]
#[should_panic(expected = "no LifecycleOccurrenceListener is installed")]
fn execution_requires_the_lifecycle_listener() {
    let scope = RecomposeScopeHolder::new_with_slots(|(), _| ());

    scope.call_with_listener(&DirectScopeListener, ());
}

#[test]
#[should_panic(expected = "calculation panic")]
fn calculation_panic_propagates() {
    let scope = RecomposeScopeHolder::new_with_slots(|(), _| -> () {
        panic!("calculation panic");
    });

    Recomposer::<()>::new().run_initial(|| scope.call(()));
}
