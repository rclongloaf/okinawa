use std::cell::RefCell;
use std::rc::Rc;

use okinawa_lifecycle_tls::with_lifecycle_occurrence_listener;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;

#[test]
fn tls_occurrence_returns_the_group_before_entering_it() {
    let occurrences = Rc::new(RefCell::new(Vec::new()));
    let recorded = occurrences.clone();
    let group = TrackedSlotGroup::new();
    let raw = with_lifecycle_occurrence_listener(
        Rc::new(move |observer| recorded.borrow_mut().push(observer)),
        || group.occur(),
    );

    assert_eq!(occurrences.borrow().len(), 1);

    // The primitive group can now be passed on and entered without a TLS listener.
    assert_eq!(raw.enter(|slots| slots.remember(|| 42)), 42);

    let observer = occurrences.borrow()[0].clone();

    observer.dispatch_activation_cancelled();

    assert_eq!(raw.enter(|slots| slots.remember(|| 5_u8)), 5);
}

#[test]
#[should_panic(expected = "no LifecycleOccurrenceListener is installed")]
fn tls_occurrence_requires_a_listener() {
    TrackedSlotGroup::new().occur();
}

#[test]
fn tls_helper_uses_the_installed_lifecycle_listener() {
    let occurrences = Rc::new(RefCell::new(Vec::new()));
    let recorded = occurrences.clone();
    let group = TrackedSlotGroup::new();
    let result = with_lifecycle_occurrence_listener(
        Rc::new(move |observer| recorded.borrow_mut().push(observer)),
        || group.enter(|slots| slots.remember(|| 9)),
    );

    assert_eq!(result, 9);
    assert_eq!(occurrences.borrow().len(), 1);
}

#[test]
#[should_panic(expected = "no LifecycleOccurrenceListener is installed")]
fn tls_helper_requires_a_listener() {
    TrackedSlotGroup::new().enter(|_| ());
}
