use std::cell::{
    Cell,
    RefCell,
};
use std::rc::Rc;

use okinawa_lifecycle::LifecycleObserver;
use okinawa_lifecycle_tls::LifecycleObserverSlotGroupExt;
use okinawa_recomposer::{
    DependencyEvent,
    Recomposer,
};
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_slots_tls::{
    RestartableScopeSlotGroupExt,
    RestartableScopeSlotsExt,
};
use okinawa_scope_tls::RestartableScopeExt;
use okinawa_slots::SlotGroup;

#[test]
fn occurrence_returns_cached_values_and_retains_slots_and_calculation() {
    let recomposer = Recomposer::<u8>::new();
    let seed = Rc::new(Cell::new(10));
    let input = Rc::new(Cell::new(0));
    let latest = Rc::new(RefCell::new(None));
    let root = RestartableScopeHolder::new_with_slots({
        let recomposer = recomposer.clone();
        let seed = seed.clone();
        let input = input.clone();
        let latest = latest.clone();

        move |(), slots| {
            recomposer.dependency_event(DependencyEvent::Read(0));

            let captured_seed = seed.get();
            let reader = recomposer.clone();
            let mut executions = 0;
            let result =
                slots.remember_called_restartable_scope(input.get(), move |input, slots| {
                    reader.dependency_event(DependencyEvent::Read(1));
                    executions += 1;

                    (slots.remember(|| Rc::new(captured_seed)), input, executions)
                });

            *latest.borrow_mut() = Some(result);
        }
    });

    recomposer.run_initial(|| root.call(()));

    let first = latest.borrow().clone().unwrap();

    assert_eq!((*first.0, first.1, first.2), (10, 0, 1));

    seed.set(20);
    recomposer.dependency_event(DependencyEvent::Changed(0));
    recomposer.recompose();

    let cached = latest.borrow().clone().unwrap();

    assert!(Rc::ptr_eq(&first.0, &cached.0));
    assert_eq!((cached.1, cached.2), (0, 1));

    input.set(7);
    recomposer.dependency_event(DependencyEvent::Changed(0));
    recomposer.recompose();

    let recalculated = latest.borrow().clone().unwrap();

    assert!(Rc::ptr_eq(&first.0, &recalculated.0));
    assert_eq!((recalculated.1, recalculated.2), (7, 2));

    recomposer.dependency_event(DependencyEvent::Changed(1));
    recomposer.recompose();

    let isolated = latest.borrow().clone().unwrap();

    assert!(Rc::ptr_eq(&first.0, &isolated.0));
    assert_eq!((isolated.1, isolated.2), (7, 3));

    recomposer.dispose();
}

#[derive(PartialEq)]
struct LifetimeKey(u8); // Deliberately neither Clone, Eq nor Hash.

struct Observer(u8, Rc<RefCell<Vec<(&'static str, u8)>>>);

impl LifecycleObserver for Observer {
    fn on_activated(&mut self) {
        self.1.borrow_mut().push(("activate", self.0));
    }

    fn on_deactivated(&mut self) {
        self.1.borrow_mut().push(("deactivate", self.0));
    }
}

struct SlotValue(u8, Rc<RefCell<Vec<(&'static str, u8)>>>);

impl Drop for SlotValue {
    fn drop(&mut self) {
        self.1.borrow_mut().push(("drop", self.0));
    }
}

#[test]
fn keys_replace_the_scope_while_input_changes_preserve_its_slot_lifetime() {
    let recomposer = Recomposer::<()>::new();
    let key = Rc::new(Cell::new(1));
    let input = Rc::new(Cell::new(10));
    let visible = Rc::new(Cell::new(true));
    let events = Rc::new(RefCell::new(Vec::new()));
    let executions = Rc::new(RefCell::new(Vec::new()));
    let latest = Rc::new(Cell::new(0));
    let root = RestartableScopeHolder::new_with_slots({
        let recomposer = recomposer.clone();
        let key = key.clone();
        let input = input.clone();
        let visible = visible.clone();
        let events = events.clone();
        let executions = executions.clone();
        let latest = latest.clone();

        move |(), slots| {
            recomposer.dependency_event(DependencyEvent::Read(()));

            if visible.get() {
                let key = key.get();
                let events = events.clone();
                let executions = executions.clone();

                latest.set(slots.remember_called_restartable_scope_keyed(
                    LifetimeKey(key),
                    input.get(),
                    move |input, slots| {
                        slots.remember(|| Rc::new(SlotValue(key, events.clone())));
                        slots
                            .remember_occurred_lifecycle_observer(|| Observer(key, events.clone()));
                        executions.borrow_mut().push((key, input));

                        input
                    },
                ));
            }
        }
    });

    recomposer.run_initial(|| root.call(()));

    assert_eq!(latest.get(), 10);

    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(*executions.borrow(), [(1, 10)]);
    assert_eq!(*events.borrow(), [("activate", 1)]);

    input.set(20);
    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(latest.get(), 20);
    assert_eq!(*executions.borrow(), [(1, 10), (1, 20)]);
    assert_eq!(*events.borrow(), [("activate", 1)]);

    key.set(2);
    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(*executions.borrow(), [(1, 10), (1, 20), (2, 20)]);
    assert_eq!(
        *events.borrow(),
        [
            ("activate", 1),
            ("deactivate", 1),
            ("drop", 1),
            ("activate", 2)
        ]
    );

    visible.set(false);
    recomposer.dependency_event(DependencyEvent::Changed(()));
    recomposer.recompose();

    assert_eq!(
        *events.borrow(),
        [
            ("activate", 1),
            ("deactivate", 1),
            ("drop", 1),
            ("activate", 2),
            ("deactivate", 2),
            ("drop", 2)
        ]
    );

    recomposer.dispose();
}

#[test]
#[should_panic(expected = "no ScopeListener is installed")]
fn occurrence_requires_scope_tls() {
    SlotGroup::new().enter(|slots| slots.remember_called_restartable_scope((), |(), _| ()));
}

#[test]
#[should_panic(expected = "no ScopeListener is installed")]
fn keyed_occurrence_requires_scope_tls() {
    SlotGroup::new()
        .enter(|slots| slots.remember_called_restartable_scope_keyed(1, (), |(), _| ()));
}
