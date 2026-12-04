use okinawa_slots::{
    SlotGroup,
    SlotGroupSession,
    remember_captured,
};
use std::{
    cell::Cell,
    rc::Rc,
};

type Callback = Rc<dyn Fn() -> (String, usize)>;

fn callback(label: String, count: usize, slots: &mut SlotGroupSession) -> Callback {
    let result = remember_captured!(slots, [label, count,] => {
        Rc::new(move || (label.clone(), count)) as Callback
    },);

    // Neither Copy nor non-Copy captures are moved from the caller.
    assert!(!label.is_empty());
    assert!(count > 0);

    result
}

#[test]
fn equal_captures_reuse_callback_and_each_changed_capture_rebuilds_it() {
    let group = SlotGroup::new();
    let run = |label: &str, count| group.enter(|slots| callback(label.into(), count, slots));
    let first = run("first", 1);
    let reused = run("first", 1);

    assert!(Rc::ptr_eq(&first, &reused));

    let changed_label = run("second", 1);
    let changed_count = run("second", 2);

    assert!(!Rc::ptr_eq(&first, &changed_label));
    assert!(!Rc::ptr_eq(&changed_label, &changed_count));
    assert_eq!(first(), ("first".into(), 1));
    assert_eq!(changed_label(), ("second".into(), 1));
    assert_eq!(changed_count(), ("second".into(), 2));
}

#[test]
fn accepts_a_cloneable_closure_without_allocating_a_holder() {
    let group = SlotGroup::new();
    let label = String::from("owned");
    let result = group.enter(|slots| remember_captured!(slots, [label] => move || label.clone()));

    assert_eq!(result(), label);
}

#[test]
fn empty_captures_keep_independent_positional_values() {
    let group = SlotGroup::new();
    let run = || {
        group.enter(|slots| {
            let first = remember_captured!(slots, [] => Rc::new(10));
            let second = remember_captured!(slots, [] => Rc::new(20),);

            (first, second)
        })
    };
    let first = run();
    let second = run();

    assert!(Rc::ptr_eq(&first.0, &second.0));
    assert!(Rc::ptr_eq(&first.1, &second.1));
    assert!(!Rc::ptr_eq(&first.0, &first.1));
}

#[test]
fn evaluates_slot_expression_once_and_does_not_consume_the_session() {
    let group = SlotGroup::new();
    let visits = Cell::new(0);
    let value = String::from("capture");

    group.enter(|slots| {
        let cached = remember_captured!({
            visits.set(visits.get() + 1);

            &mut *slots
        }, [value] => Rc::new(value));

        assert_eq!(*cached, "capture");
        assert_eq!(slots.remember(|| 42), 42);
    });

    assert_eq!(visits.get(), 1);
}

#[test]
fn clearing_slots_releases_the_cached_callback_and_its_captures() {
    let group = SlotGroup::new();
    let value = Rc::new(String::from("capture"));
    let weak_capture = Rc::downgrade(&value);
    let cached =
        group.enter(|slots| remember_captured!(slots, [value] => Rc::new(move || value.clone())));
    let weak_callback = Rc::downgrade(&cached);

    drop(value);
    drop(cached);

    assert!(weak_callback.upgrade().is_some());
    assert!(weak_capture.upgrade().is_some());

    group.clear_slots();

    assert!(weak_callback.upgrade().is_none());
    assert!(weak_capture.upgrade().is_none());
}
