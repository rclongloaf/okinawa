use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::sync::{
    Arc,
    RwLock,
};

use super::{
    ArcStateEvent,
    ArcStateKey,
    ArcStateListener,
};

/// Shared, reference-counted state with explicit listener injection.
pub struct ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    inner: Arc<RwLock<T>>,
}

impl<T> ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    pub fn new(value: T) -> Self {
        Self {
            inner: Arc::new(RwLock::new(value)),
        }
    }

    /// Returns a weak allocation identity without keeping the state value alive
    /// or allocating a new box.
    pub fn key(&self) -> ArcStateKey {
        ArcStateKey::from_allocation(&self.inner)
    }

    pub fn get_with_listener(&self, listener: &dyn ArcStateListener) -> T {
        let value = self
            .inner
            .read()
            .expect("okinawa_arc_state.state.contract: state lock poisoned")
            .clone();

        listener.on_state_event(ArcStateEvent::Read(self.key()));

        value
    }

    pub fn set_with_listener(&self, value: T, listener: &dyn ArcStateListener) {
        let key = self.key();

        listener.on_state_event(ArcStateEvent::Write(key.clone()));

        let previous = {
            let mut current = self
                .inner
                .write()
                .expect("okinawa_arc_state.state.contract: state lock poisoned");

            if *current == value {
                None
            } else {
                Some(std::mem::replace(&mut *current, value))
            }
        };

        if let Some(previous) = previous {
            // Value destructors may re-enter state access; never run them under the lock.
            drop(previous);
            listener.on_state_event(ArcStateEvent::Changed(key));
        }
    }
}

impl<T> Clone for ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T> PartialEq for ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<T> Eq for ArcState<T> where T: Clone + PartialEq + Send + Sync + 'static {}

impl<T> Hash for ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.inner).hash(state);
    }
}

impl<T> fmt::Debug for ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ArcState")
            .field(&Arc::as_ptr(&self.inner))
            .finish()
    }
}
