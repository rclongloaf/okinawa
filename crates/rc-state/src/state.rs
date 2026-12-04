use std::cell::RefCell;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::Rc;

use super::{
    RcStateEvent,
    RcStateKey,
    RcStateListener,
};

/// Reference-counted local state with explicit listener injection.
pub struct RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    inner: Rc<RefCell<T>>,
}

impl<T> RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    pub fn new(value: T) -> Self {
        Self {
            inner: Rc::new(RefCell::new(value)),
        }
    }

    /// Returns a weak allocation identity without keeping the state value alive
    /// or allocating a new box.
    pub fn key(&self) -> RcStateKey {
        RcStateKey::from_allocation(&self.inner)
    }

    pub fn get_with_listener(&self, listener: &dyn RcStateListener) -> T {
        let value = self.inner.borrow().clone();

        listener.on_state_event(RcStateEvent::Read(self.key()));

        value
    }

    pub fn set_with_listener(&self, value: T, listener: &dyn RcStateListener) {
        let key = self.key();

        listener.on_state_event(RcStateEvent::Write(key.clone()));

        let previous = {
            let mut current = self.inner.borrow_mut();

            if *current == value {
                None
            } else {
                Some(std::mem::replace(&mut *current, value))
            }
        };

        if let Some(previous) = previous {
            // Destructors can access this state again after the borrow ends.
            drop(previous);
            listener.on_state_event(RcStateEvent::Changed(key));
        }
    }
}

impl<T> Clone for RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<T> PartialEq for RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<T> Eq for RcState<T> where T: Clone + PartialEq + 'static {}

impl<T> Hash for RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.inner).hash(state);
    }
}

impl<T> fmt::Debug for RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("RcState")
            .field(&Rc::as_ptr(&self.inner))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{
        Cell,
        RefCell,
    };

    use super::*;

    struct RecordingListener {
        write_attempts: Cell<u32>,
        changes: Cell<u32>,
        observed: RcState<u32>,
    }

    impl RcStateListener for RecordingListener {
        fn on_state_event(&self, event: RcStateEvent) {
            match event {
                RcStateEvent::Read(_) => {}
                RcStateEvent::Write(_) => {
                    let attempts = self.write_attempts.get();

                    assert_eq!(
                        *self.observed.inner.borrow(),
                        if attempts == 0 { 1 } else { 2 }
                    );

                    self.write_attempts.set(attempts + 1);
                }
                RcStateEvent::Changed(_) => {
                    self.changes.set(self.changes.get() + 1);

                    assert_eq!(*self.observed.inner.borrow(), 2);
                }
            }
        }
    }

    #[test]
    fn explicit_listener_observes_installed_value() {
        let state = RcState::new(1_u32);
        let listener = RecordingListener {
            write_attempts: Cell::new(0),
            changes: Cell::new(0),
            observed: state.clone(),
        };

        state.set_with_listener(2, &listener);

        assert_eq!(listener.changes.get(), 1);
        assert_eq!(listener.write_attempts.get(), 1);

        state.set_with_listener(2, &listener);

        assert_eq!(listener.changes.get(), 1);
        assert_eq!(listener.write_attempts.get(), 2);
    }

    #[test]
    fn clones_share_state_and_dependency_identity() {
        let first = RcState::new(1_u32);
        let clone = first.clone();
        let second = RcState::new(1_u32);

        assert_eq!(first, clone);
        assert_ne!(first, second);
        assert_eq!(first.key(), clone.key());
        assert_ne!(first.key(), second.key());
    }

    #[derive(Clone)]
    struct DropTrackedValue {
        semantic_value: u32,
        instance: u32,
        dropped: Rc<RefCell<Vec<u32>>>,
    }

    impl PartialEq for DropTrackedValue {
        fn eq(&self, other: &Self) -> bool {
            self.semantic_value == other.semantic_value
        }
    }

    impl Drop for DropTrackedValue {
        fn drop(&mut self) {
            self.dropped.borrow_mut().push(self.instance);
        }
    }

    #[test]
    fn equivalent_write_keeps_the_installed_instance() {
        let dropped = Rc::new(RefCell::new(Vec::new()));
        let state = RcState::new(DropTrackedValue {
            semantic_value: 1,
            instance: 1,
            dropped: Rc::clone(&dropped),
        });
        let write_attempts = Rc::new(Cell::new(0_u32));
        let attempts_for_listener = Rc::clone(&write_attempts);
        let listener = move |event: RcStateEvent| match event {
            RcStateEvent::Write(_) => attempts_for_listener.set(attempts_for_listener.get() + 1),
            RcStateEvent::Changed(_) => panic!("equivalent write must not emit Changed"),
            RcStateEvent::Read(_) => panic!("set must not emit Read"),
        };

        state.set_with_listener(
            DropTrackedValue {
                semantic_value: 1,
                instance: 2,
                dropped: Rc::clone(&dropped),
            },
            &listener,
        );

        assert_eq!(dropped.borrow().as_slice(), [2]);
        assert_eq!(write_attempts.get(), 1);
    }

    #[test]
    fn replaced_value_can_read_new_state_during_drop() {
        struct Session {
            state: RcState<Option<Rc<Session>>>,
            events: Rc<RefCell<Vec<&'static str>>>,
        }

        impl PartialEq for Session {
            fn eq(&self, other: &Self) -> bool {
                std::ptr::eq(self, other)
            }
        }

        impl Drop for Session {
            fn drop(&mut self) {
                assert!(self.state.get_with_listener(&|_| {}).is_none());
                self.events.borrow_mut().push("drop");
            }
        }

        let state = RcState::new(None);
        let events = Rc::new(RefCell::new(Vec::new()));
        state.set_with_listener(
            Some(Rc::new(Session {
                state: state.clone(),
                events: Rc::clone(&events),
            })),
            &|_| {},
        );

        let listener_events = Rc::clone(&events);
        state.set_with_listener(None, &move |event| {
            if matches!(event, RcStateEvent::Changed(_)) {
                listener_events.borrow_mut().push("changed");
            }
        });

        assert_eq!(events.borrow().as_slice(), ["drop", "changed"]);
    }
}
