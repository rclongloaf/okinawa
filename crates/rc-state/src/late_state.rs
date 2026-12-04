use crate::{
    RcState,
    RcStateKey,
    RcStateListener,
};
use std::{
    fmt,
    hash::{
        Hash,
        Hasher,
    },
};

/// A separate, late-initialized wrapper over an ordinary `RcState<Option<T>>`.
/// No unsafe storage, reset operation or changes to RcState's contract are needed.
/// The first assignment is an ordinary observed None -> Some(value) transition.
pub struct LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    state: RcState<Option<T>>,
}

impl<T> LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    pub fn new() -> Self {
        Self {
            state: RcState::new(None),
        }
    }

    pub fn new_with_value(value: T) -> Self {
        Self {
            state: RcState::new(Some(value)),
        }
    }

    pub fn key(&self) -> RcStateKey {
        self.state.key()
    }

    #[track_caller]
    pub fn get_with_listener(&self, listener: &dyn RcStateListener) -> T {
        self.state
            .get_with_listener(listener)
            .expect("okinawa_rc_state.late_state.contract: read before first assignment")
    }

    pub fn set_with_listener(&self, value: T, listener: &dyn RcStateListener) {
        self.state.set_with_listener(Some(value), listener);
    }
}

impl<T> Default for LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

impl<T> PartialEq for LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
    }
}

impl<T> Eq for LateRcState<T> where T: Clone + PartialEq + 'static {}

impl<T> Hash for LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        self.state.hash(hasher);
    }
}

impl<T> fmt::Debug for LateRcState<T>
where
    T: Clone + PartialEq + 'static,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LateRcState").field(&self.state).finish()
    }
}
