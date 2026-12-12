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
use typed_tls::{
    TlsKey,
    typed_tls,
};

type RcRecomposer = support::TestRecomposer<RcChannel>;

use okinawa_rc_state::{
    RcState,
    RcStateEvent,
};
use okinawa_rc_state_tls::{
    RcStateChannel,
    RcStateExt,
};
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::RestartableScopeExt;

fn observing(state: &RcState<u32>) -> (RcRecomposer, Rc<Cell<u32>>) {
    let recomposer = RcRecomposer::new();
    let output = Rc::new(Cell::new(0));
    let observed = output.clone();
    let state = state.clone();
    let root = RestartableScopeHolder::new(move |()| observed.set(state.get::<RcChannel>()));

    recomposer.run_initial(|| root.call(()));

    (recomposer, output)
}

#[test]
fn observation_records_external_changes_without_running_recomposition() {
    let state = RcState::new(1);
    let (recomposer, output) = observing(&state);

    recomposer.with_observation(|| {
        // An outside read does not become a scope dependency or a write conflict.
        assert_eq!(state.get::<RcChannel>(), 1);

        state.set::<RcChannel>(1);

        state.set::<RcChannel>(2);

        assert_eq!(output.get(), 1);
        recomposer.recompose();
        assert_eq!(output.get(), 2);

        // A nested recomposition restores the surrounding observation context.
        state.set::<RcChannel>(3);
    });

    assert_eq!(output.get(), 2);
    recomposer.recompose();
    assert_eq!(output.get(), 3);
    assert!(catch_unwind(AssertUnwindSafe(|| state.get::<RcChannel>())).is_err());
}

#[test]
fn unwinding_restores_a_previous_listener_without_reverting_external_changes() {
    let state = RcState::new(1);
    let (recomposer, output) = observing(&state);
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();

    RcChannel::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let result = catch_unwind(AssertUnwindSafe(|| {
            recomposer.with_observation(|| {
                state.set::<RcChannel>(2);
                panic!("outside composition");
            });
        }));

        assert!(result.is_err());
        assert_eq!(state.get::<RcChannel>(), 2);
        assert_eq!(*events.borrow(), vec![RcStateEvent::Read(state.key())]);
        recomposer.recompose();
        assert_eq!(output.get(), 2);
    });

    assert!(catch_unwind(AssertUnwindSafe(|| state.get::<RcChannel>())).is_err());
}

#[test]
fn callback_listener_context_restores_an_outer_listener() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let state = RcState::new(1);
    let nested_events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();

    RcChannel::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let recorded = nested_events.clone();

        RcChannel::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
            state.get::<RcChannel>()
        });
        state.get::<RcChannel>();
    });

    assert_eq!(*events.borrow(), vec![RcStateEvent::Read(state.key())]);
    assert_eq!(
        *nested_events.borrow(),
        vec![RcStateEvent::Read(state.key())]
    );
}

typed_tls!(RcChannel: dyn RcStateListener);
impl RcStateChannel for RcChannel {}
