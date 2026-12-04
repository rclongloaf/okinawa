use std::any::Any;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::{
    Rc,
    Weak,
};

/// Allocation identity emitted by an [`RcState`](crate::RcState).
///
/// The erased `Weak` identifies the state allocation without keeping its value
/// alive. Constructing and cloning a key only increments the weak reference
/// count and never allocates a boxed dependency object per state event.
///
/// Equality and hashing remain valid after the last state handle is dropped.
/// The allocation itself remains reserved until the last weak reference is
/// dropped, so its address cannot be reused while a key still exists.
#[derive(Clone)]
pub struct RcStateKey {
    allocation: Weak<dyn Any>,
}

impl RcStateKey {
    pub(super) fn from_allocation<T>(allocation: &Rc<T>) -> Self
    where
        T: 'static,
    {
        let allocation = Rc::downgrade(allocation);

        Self { allocation }
    }

    fn address(&self) -> *const () {
        self.allocation.as_ptr().cast::<()>()
    }
}

impl PartialEq for RcStateKey {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.allocation, &other.allocation)
    }
}

impl Eq for RcStateKey {}

impl Hash for RcStateKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.address().hash(state);
    }
}

impl fmt::Debug for RcStateKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("RcStateKey")
            .field(&self.address())
            .finish()
    }
}
