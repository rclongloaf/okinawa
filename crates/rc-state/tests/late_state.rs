use okinawa_rc_state::{
    LateRcState,
    RcStateEvent,
};
use std::{
    cell::RefCell,
    panic::{
        AssertUnwindSafe,
        catch_unwind,
    },
    rc::Rc,
};

#[test]
fn value_is_required_before_read_and_initial_assignment_is_observed() {
    let state = LateRcState::<Option<u32>>::new();
    let clone = state.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let observed = events.clone();
    let listener = move |event| observed.borrow_mut().push(event);

    assert_eq!(state.key(), clone.key());
    assert!(catch_unwind(AssertUnwindSafe(|| state.get_with_listener(&listener))).is_err());

    events.borrow_mut().clear();
    clone.set_with_listener(None, &listener);

    assert!(matches!(
        &events.borrow()[..],
        [RcStateEvent::Write(_), RcStateEvent::Changed(_)]
    ));
    assert_eq!(
        state.get_with_listener(&listener),
        None,
        "None is a valid initialized value"
    );

    events.borrow_mut().clear();
    state.set_with_listener(None, &listener);

    assert!(matches!(&events.borrow()[..], [RcStateEvent::Write(_)]));

    clone.set_with_listener(Some(9), &listener);

    assert_eq!(state.get_with_listener(&listener), Some(9));
}
