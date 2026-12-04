use std::cell::RefCell;
use std::rc::Rc;

use okinawa_lifecycle::LifecycleObserverHolder;
use okinawa_tracked_slots::TrackedSlotGroup;

#[test]
fn occurrence_returns_retained_storage_without_opening_or_trimming_it() {
    let occurrences = Rc::new(RefCell::new(Vec::new()));
    let recorded = occurrences.clone();
    let listener = move |observer| recorded.borrow_mut().push(observer);
    let group = TrackedSlotGroup::new();
    let raw = group.occur_with_listener(&listener);
    let value = Rc::new(());
    let weak = Rc::downgrade(&value);

    raw.enter(|slots| {
        slots.remember(|| value.clone());
    });
    drop(value);

    let again = group.occur_with_listener(&listener);

    assert!(raw == again);
    assert!(weak.upgrade().is_some()); // occur did not enter an empty session and trim slots.

    for _ in 0..2 {
        again.enter(|slots| {
            let _: Rc<()> = slots.remember(|| panic!("must reuse retained slot"));
        });
    }

    assert_eq!(occurrences.borrow().len(), 2); // Raw enter does not reoccur ownership.
    assert_eq!(occurrences.borrow()[0], occurrences.borrow()[1]);

    let observer = occurrences.borrow()[0].clone();

    observer.dispatch_activated();
    observer.dispatch_deactivated();

    assert!(weak.upgrade().is_none()); // Even externally retained raw handles are cleared.
    assert_eq!(raw.enter(|slots| slots.remember(|| 123_u32)), 123);
}

#[test]
fn explicit_occurrence_precedes_body_and_retains_slots() {
    let occurrences = Rc::new(RefCell::new(Vec::new()));
    let recorded = occurrences.clone();
    let listener = move |observer| recorded.borrow_mut().push(observer);
    let group = TrackedSlotGroup::new();

    assert_eq!(
        group.occur_with_listener(&listener).enter(|slots| {
            assert_eq!(occurrences.borrow().len(), 1);

            slots.remember(|| 42)
        }),
        42
    );
    assert_eq!(
        group.clone().occur_with_listener(&listener).enter(|slots| {
            assert_eq!(occurrences.borrow().len(), 2);

            slots.remember(|| -> i32 { panic!("retained slot must not be recreated") })
        }),
        42
    );

    let occurrences = occurrences.borrow();

    assert_eq!(occurrences[0], occurrences[1]);
}

#[test]
fn closing_lifecycle_clears_slots_for_both_retirement_paths() {
    for close in [
        LifecycleObserverHolder::dispatch_deactivated,
        LifecycleObserverHolder::dispatch_activation_cancelled,
    ] {
        let occurrences = Rc::new(RefCell::new(Vec::new()));
        let recorded = occurrences.clone();
        let listener = move |observer| recorded.borrow_mut().push(observer);
        let group = TrackedSlotGroup::new();
        let retained = Rc::new(());
        let weak = Rc::downgrade(&retained);

        group.occur_with_listener(&listener).enter(|slots| {
            slots.remember(|| retained.clone());
        });
        drop(retained);

        assert!(weak.upgrade().is_some());

        let observer = occurrences.borrow()[0].clone();

        close(&observer);

        assert!(weak.upgrade().is_none());

        // The cleared group may now store an entirely new slot type.
        assert_eq!(
            group
                .occur_with_listener(&listener)
                .enter(|slots| slots.remember(|| 7)),
            7
        );
    }
}
