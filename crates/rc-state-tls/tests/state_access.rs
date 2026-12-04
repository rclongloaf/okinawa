use okinawa_rc_state::{
    RcState,
    RcStateEvent,
    RcStateListener,
};
use okinawa_rc_state_tls::{
    RcStateChannel,
    RcStateExt,
    ScopedRcState,
};
use std::cell::RefCell;
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};
use std::rc::Rc;
use typed_tls::{
    TlsKey,
    typed_tls,
};

typed_tls!(Domain: dyn RcStateListener);
impl RcStateChannel for Domain {}

typed_tls!(Data: dyn RcStateListener);
impl RcStateChannel for Data {}

#[test]
fn keyed_raw_and_scoped_access_route_to_independent_listeners() {
    let domain_events = RefCell::new(Vec::new());
    let data_events = RefCell::new(Vec::new());
    Domain::KEY.set(&|event| domain_events.borrow_mut().push(event), || {
        Data::KEY.set(&|event| data_events.borrow_mut().push(event), || {
            let input = RcState::new(1);
            let output = ScopedRcState::<_, Data>::new(10);

            assert_eq!(input.get::<Domain>(), 1);

            input.set::<Domain>(2);
            output.set(20);

            assert_eq!(output.get(), 20);
            assert_eq!(
                *domain_events.borrow(),
                vec![
                    RcStateEvent::Read(input.key()),
                    RcStateEvent::Write(input.key()),
                    RcStateEvent::Changed(input.key()),
                ]
            );

            let RcStateEvent::Write(output_key) = data_events.borrow()[0].clone() else {
                panic!("expected output write");
            };

            assert_eq!(
                *data_events.borrow(),
                vec![
                    RcStateEvent::Write(output_key.clone()),
                    RcStateEvent::Changed(output_key.clone()),
                    RcStateEvent::Read(output_key.clone()),
                ]
            );
        });
    });
}

#[test]
fn scoped_clones_keep_identity_channel_and_equal_write_semantics() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    Domain::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let state = ScopedRcState::<_, Domain>::new(1);
        let cloned = state.clone();

        assert_eq!(state, cloned);
        assert_ne!(state, ScopedRcState::<_, Domain>::new(1));
        assert_eq!(
            std::mem::size_of_val(&state),
            std::mem::size_of::<RcState<i32>>()
        );

        cloned.set(1);

        let RcStateEvent::Write(key) = events.borrow()[0].clone() else {
            panic!("expected equal write attempt");
        };

        assert_eq!(*events.borrow(), vec![RcStateEvent::Write(key.clone())]);

        cloned.set(2);

        assert_eq!(state.get(), 2);
        assert_eq!(
            *events.borrow(),
            vec![
                RcStateEvent::Write(key.clone()),
                RcStateEvent::Write(key.clone()),
                RcStateEvent::Changed(key.clone()),
                RcStateEvent::Read(key),
            ]
        );
    });
}

#[test]
fn another_channel_is_not_a_fallback_for_missing_observation() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    Data::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let state = ScopedRcState::<_, Domain>::new(1);

        assert!(catch_unwind(AssertUnwindSafe(|| state.get())).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| state.set(2))).is_err());

        let raw = RcState::new(1);

        assert!(catch_unwind(AssertUnwindSafe(|| raw.get::<Domain>())).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| raw.set::<Domain>(2))).is_err());

        // Explicit-listener access stays available and the failed write did not mutate.
        assert_eq!(raw.get_with_listener(&|_| {}), 1);
        assert!(events.borrow().is_empty());
    });
}

#[test]
fn raw_extensions_preserve_equal_writes_and_the_explicit_listener_api() {
    let state = RcState::new(1);
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    Domain::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        state.set_with_listener(2, &|_| {});
        state.set::<Domain>(2);
        state.set::<Domain>(3);

        assert_eq!(state.get::<Domain>(), 3);
        assert_eq!(state.get_with_listener(&|_| {}), 3);
        assert_eq!(
            *events.borrow(),
            vec![
                RcStateEvent::Write(state.key()),
                RcStateEvent::Write(state.key()),
                RcStateEvent::Changed(state.key()),
                RcStateEvent::Read(state.key()),
            ]
        );
    });
}
