use std::cell::{
    Cell,
    RefCell,
};
use std::rc::Rc;

use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
};
use okinawa_lifecycle_tls::{
    LifecycleObserverSlotGroupExt,
    with_lifecycle_occurrence_listener,
};
use okinawa_slots::SlotGroup;

struct Observer(Rc<Cell<usize>>);

impl LifecycleObserver for Observer {
    fn on_activated(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn remembered_observer_occurs_each_time_without_dispatching_activation() {
    let group = SlotGroup::new();
    let creations = Cell::new(0);
    let activations = Rc::new(Cell::new(0));
    let occurrences = Rc::new(RefCell::new(Vec::new()));
    let recorded = occurrences.clone();
    let listener = Rc::new(move |observer: LifecycleObserverHolder| {
        recorded.borrow_mut().push(observer);
    });

    with_lifecycle_occurrence_listener(listener, || {
        for _ in 0..3 {
            let observer = group.enter(|slots| {
                slots.remember_occurred_lifecycle_observer(|| {
                    creations.set(creations.get() + 1);

                    Observer(activations.clone())
                })
            });

            assert_eq!(observer, *occurrences.borrow().last().unwrap());
        }
    });

    assert_eq!(creations.get(), 1);
    assert_eq!(activations.get(), 0);

    let occurrences = occurrences.borrow();

    assert_eq!(occurrences.len(), 3);
    assert_eq!(occurrences[0], occurrences[1]);
    assert_eq!(occurrences[1], occurrences[2]);

    occurrences[0].dispatch_activated();

    assert_eq!(activations.get(), 1);
}

#[derive(PartialEq)]
struct Key(u8);

#[test]
fn keyed_occurrence_replaces_only_when_keys_change() {
    let group = SlotGroup::new();
    let creations = Cell::new(0);
    let activations = Rc::new(Cell::new(0));
    let occurrences = Rc::new(RefCell::new(Vec::new()));
    let recorded = occurrences.clone();
    let listener = Rc::new(move |observer: LifecycleObserverHolder| {
        recorded.borrow_mut().push(observer);
    });

    with_lifecycle_occurrence_listener(listener, || {
        for key in [Key(1), Key(1), Key(2)] {
            let observer = group.enter(|slots| {
                slots.remember_occurred_lifecycle_observer_keyed(key, || {
                    creations.set(creations.get() + 1);

                    Observer(activations.clone())
                })
            });

            assert_eq!(observer, *occurrences.borrow().last().unwrap());
        }
    });

    assert_eq!(creations.get(), 2);
    assert_eq!(activations.get(), 0);

    let occurrences = occurrences.borrow();

    assert_eq!(occurrences.len(), 3);
    assert_eq!(occurrences[0], occurrences[1]);
    assert_ne!(occurrences[1], occurrences[2]);
}

#[test]
#[should_panic(expected = "no LifecycleOccurrenceListener is installed")]
fn occurrence_requires_lifecycle_tls() {
    SlotGroup::new().enter(|slots| {
        slots.remember_occurred_lifecycle_observer(|| Observer(Rc::new(Cell::new(0))))
    });
}

#[test]
#[should_panic(expected = "no LifecycleOccurrenceListener is installed")]
fn keyed_occurrence_requires_lifecycle_tls() {
    SlotGroup::new().enter(|slots| {
        slots.remember_occurred_lifecycle_observer_keyed(Key(1), || Observer(Rc::new(Cell::new(0))))
    });
}
