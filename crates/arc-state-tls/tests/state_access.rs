use okinawa_arc_state::{
    ArcState,
    ArcStateEvent,
    ArcStateListener,
};
use okinawa_arc_state_tls::{
    ArcStateChannel,
    ArcStateExt,
    ScopedArcState,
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

typed_tls!(Domain: dyn ArcStateListener);
impl ArcStateChannel for Domain {}

typed_tls!(Data: dyn ArcStateListener);
impl ArcStateChannel for Data {}

#[test]
fn shared_handles_use_each_workers_local_listener() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ScopedArcState<i32, Domain>>();

    let state = ScopedArcState::<_, Domain>::new(7);
    let parent_events = Rc::new(RefCell::new(Vec::new()));
    let recorded = parent_events.clone();
    Domain::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let keys = std::thread::scope(|threads| {
            let workers = (0..2)
                .map(|_| {
                    let state = state.clone();
                    threads.spawn(move || {
                        // A parent thread's listener is never inherited by a worker.
                        assert!(catch_unwind(AssertUnwindSafe(|| state.get())).is_err());
                        let events = Rc::new(RefCell::new(Vec::new()));
                        let recorded = events.clone();
                        Domain::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
                            assert_eq!(state.get(), 7);
                            assert_eq!(events.borrow().len(), 1);
                            let ArcStateEvent::Read(key) = events.borrow()[0].clone() else {
                                panic!("expected a worker-local read");
                            };
                            key
                        })
                    })
                })
                .collect::<Vec<_>>();
            workers
                .into_iter()
                .map(|worker| worker.join().unwrap())
                .collect::<Vec<_>>()
        });

        assert_eq!(keys[0], keys[1]);
        assert!(parent_events.borrow().is_empty());
        assert_eq!(state.get(), 7);
        assert_eq!(
            *parent_events.borrow(),
            [ArcStateEvent::Read(keys[0].clone())]
        );
    });
}

#[test]
fn keyed_raw_and_scoped_access_route_to_independent_listeners() {
    let domain_events = Rc::new(RefCell::new(Vec::new()));
    let data_events = Rc::new(RefCell::new(Vec::new()));
    let events = domain_events.clone();
    Domain::KEY.set(&move |event| events.borrow_mut().push(event), || {
        let events = data_events.clone();
        Data::KEY.set(&move |event| events.borrow_mut().push(event), || {
            let input = ArcState::new(1);
            let output = ScopedArcState::<_, Data>::new(10);

            assert_eq!(input.get::<Domain>(), 1);

            input.set::<Domain>(2);
            output.set(20);

            assert_eq!(output.get(), 20);
            assert_eq!(
                *domain_events.borrow(),
                vec![
                    ArcStateEvent::Read(input.key()),
                    ArcStateEvent::Write(input.key()),
                    ArcStateEvent::Changed(input.key()),
                ]
            );

            let ArcStateEvent::Write(output_key) = data_events.borrow()[0].clone() else {
                panic!("expected output write");
            };

            assert_eq!(
                *data_events.borrow(),
                vec![
                    ArcStateEvent::Write(output_key.clone()),
                    ArcStateEvent::Changed(output_key.clone()),
                    ArcStateEvent::Read(output_key.clone()),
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
        let state = ScopedArcState::<_, Domain>::new(1);
        let cloned = state.clone();

        assert_eq!(state, cloned);
        assert_ne!(state, ScopedArcState::<_, Domain>::new(1));
        assert_eq!(
            std::mem::size_of_val(&state),
            std::mem::size_of::<ArcState<i32>>()
        );

        cloned.set(1);

        let ArcStateEvent::Write(key) = events.borrow()[0].clone() else {
            panic!("expected equal write attempt");
        };

        assert_eq!(*events.borrow(), vec![ArcStateEvent::Write(key.clone())]);

        cloned.set(2);

        assert_eq!(state.get(), 2);
        assert_eq!(
            *events.borrow(),
            vec![
                ArcStateEvent::Write(key.clone()),
                ArcStateEvent::Write(key.clone()),
                ArcStateEvent::Changed(key.clone()),
                ArcStateEvent::Read(key),
            ]
        );
    });
}

#[test]
fn another_channel_is_not_a_fallback_for_missing_observation() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    Data::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let state = ScopedArcState::<_, Domain>::new(1);

        assert!(catch_unwind(AssertUnwindSafe(|| state.get())).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| state.set(2))).is_err());

        let raw = ArcState::new(1);

        assert!(catch_unwind(AssertUnwindSafe(|| raw.get::<Domain>())).is_err());
        assert!(catch_unwind(AssertUnwindSafe(|| raw.set::<Domain>(2))).is_err());

        // Explicit-listener access stays available and the failed write did not mutate.
        assert_eq!(raw.get_with_listener(&|_| {}), 1);
        assert!(events.borrow().is_empty());
    });
}

#[test]
fn raw_extensions_preserve_equal_writes_and_the_explicit_listener_api() {
    let state = ArcState::new(1);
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
                ArcStateEvent::Write(state.key()),
                ArcStateEvent::Write(state.key()),
                ArcStateEvent::Changed(state.key()),
                ArcStateEvent::Read(state.key()),
            ]
        );
    });
}
