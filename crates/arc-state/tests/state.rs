use okinawa_arc_state::{
    ArcState,
    ArcStateEvent,
    ArcStateKey,
};
use std::{
    cell::RefCell,
    panic::{
        AssertUnwindSafe,
        catch_unwind,
    },
    rc::Rc,
    sync::{
        Arc,
        Mutex,
        atomic::{
            AtomicUsize,
            Ordering,
        },
        mpsc,
    },
    time::Duration,
};

#[test]
fn handles_keys_and_events_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<ArcState<String>>();
    assert_send_sync::<ArcStateKey>();
    assert_send_sync::<ArcStateEvent>();
    let state = ArcState::new(1);
    assert_eq!(state, state.clone());
    assert_ne!(state, ArcState::new(1));
}

#[test]
fn local_listeners_observe_reads_write_attempts_and_installed_changes() {
    let state = ArcState::new(1);
    let observed = state.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();
    let listener = move |event| {
        let value = observed.get_with_listener(&|_| {});
        recorded.borrow_mut().push((event, value));
    };
    assert_eq!(state.get_with_listener(&listener), 1);
    state.set_with_listener(2, &listener);
    state.set_with_listener(2, &listener);
    assert_eq!(
        *events.borrow(),
        vec![
            (ArcStateEvent::Read(state.key()), 1),
            (ArcStateEvent::Write(state.key()), 1),
            (ArcStateEvent::Changed(state.key()), 2),
            (ArcStateEvent::Write(state.key()), 2),
        ]
    );
}

#[test]
fn listeners_can_reenter_writes_after_reads_and_changes() {
    let state = ArcState::new(1);
    let target = state.clone();
    assert_eq!(
        state.get_with_listener(&move |_| target.set_with_listener(2, &|_| {})),
        1
    );
    let target = state.clone();
    state.set_with_listener(3, &move |event| {
        if matches!(event, ArcStateEvent::Changed(_)) {
            target.set_with_listener(4, &|_| {});
        }
    });
    assert_eq!(state.get_with_listener(&|_| {}), 4);
}

#[derive(Clone)]
struct TrackedValue {
    value: u32,
    instance: u32,
    dropped: Arc<Mutex<Vec<u32>>>,
}

impl PartialEq for TrackedValue {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Drop for TrackedValue {
    fn drop(&mut self) {
        self.dropped.lock().unwrap().push(self.instance);
    }
}

#[test]
fn equivalent_write_preserves_the_installed_instance() {
    let dropped = Arc::new(Mutex::new(Vec::new()));
    let state = ArcState::new(TrackedValue {
        value: 1,
        instance: 1,
        dropped: dropped.clone(),
    });
    state.set_with_listener(
        TrackedValue {
            value: 1,
            instance: 2,
            dropped: dropped.clone(),
        },
        &|event| {
            assert!(matches!(event, ArcStateEvent::Write(_)));
        },
    );
    assert_eq!(*dropped.lock().unwrap(), [2]);
    drop(state);
    assert_eq!(*dropped.lock().unwrap(), [2, 1]);
}

#[test]
fn concurrent_equivalent_writes_emit_one_change() {
    let state = ArcState::new(0);
    let changes = Arc::new(AtomicUsize::new(0));
    let writes = Arc::new(AtomicUsize::new(0));
    std::thread::scope(|threads| {
        for _ in 0..8 {
            let state = state.clone();
            let changes = changes.clone();
            let writes = writes.clone();
            threads.spawn(move || {
                state.set_with_listener(1, &move |event| match event {
                    ArcStateEvent::Write(_) => {
                        writes.fetch_add(1, Ordering::Relaxed);
                    }
                    ArcStateEvent::Changed(_) => {
                        changes.fetch_add(1, Ordering::Relaxed);
                    }
                    ArcStateEvent::Read(_) => unreachable!(),
                })
            });
        }
    });
    assert_eq!(writes.load(Ordering::Relaxed), 8);
    assert_eq!(changes.load(Ordering::Relaxed), 1);
    assert_eq!(state.get_with_listener(&|_| {}), 1);
}

#[test]
fn read_locks_allow_concurrent_value_clones() {
    struct Value {
        entered: mpsc::Sender<()>,
        release: Arc<(Mutex<bool>, std::sync::Condvar)>,
    }
    impl PartialEq for Value {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }
    impl Clone for Value {
        fn clone(&self) -> Self {
            self.entered.send(()).unwrap();
            let (lock, ready) = &*self.release;
            let (released, _) = ready
                .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(10), |released| {
                    !*released
                })
                .unwrap();
            assert!(*released, "concurrent read did not finish in time");
            Self {
                entered: self.entered.clone(),
                release: self.release.clone(),
            }
        }
    }
    let (tx, rx) = mpsc::channel();
    let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let state = ArcState::new(Value {
        entered: tx,
        release: release.clone(),
    });
    std::thread::scope(|threads| {
        for _ in 0..2 {
            let state = state.clone();
            threads.spawn(move || {
                state.get_with_listener(&|_| {});
            });
        }
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let second = rx.recv_timeout(Duration::from_secs(5));
        *release.0.lock().unwrap() = true;
        release.1.notify_all();
        second.expect("both readers must hold the value lock concurrently");
    });
}

#[test]
fn a_rejected_write_does_not_mutate_or_poison_the_value() {
    let state = ArcState::new(1);
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            state.set_with_listener(2, &|_| panic!("write rejected"));
        }))
        .is_err()
    );
    assert_eq!(state.get_with_listener(&|_| {}), 1);
    state.set_with_listener(3, &|_| {});
    assert_eq!(state.get_with_listener(&|_| {}), 3);
}

#[test]
fn a_poisoned_write_lock_is_reported_on_later_access() {
    #[derive(Clone)]
    struct Value;
    impl PartialEq for Value {
        fn eq(&self, _: &Self) -> bool {
            panic!("equality failed")
        }
    }
    let state = ArcState::new(Value);
    assert!(catch_unwind(AssertUnwindSafe(|| state.set_with_listener(Value, &|_| {}))).is_err());
    assert!(catch_unwind(AssertUnwindSafe(|| state.get_with_listener(&|_| {}))).is_err());
    // Identity operations do not acquire the poisoned value lock.
    assert_eq!(state.key(), state.clone().key());
}
