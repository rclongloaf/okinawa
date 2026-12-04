use std::any::Any;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::sync::{
    Arc,
    Weak,
};

/// Allocation identity emitted by an [`ArcState`](crate::ArcState).
///
/// The erased `Weak` identifies the state allocation without keeping its value
/// alive. Constructing and cloning a key only increments the weak reference
/// count and never allocates a boxed dependency object per state event.
///
/// Equality and hashing remain valid after the last state handle is dropped.
/// The allocation itself remains reserved until the last weak reference is
/// dropped, so its address cannot be reused while a key still exists.
#[derive(Clone)]
pub struct ArcStateKey {
    allocation: Weak<dyn Any + Send + Sync>,
}

impl ArcStateKey {
    pub(super) fn from_allocation<T>(allocation: &Arc<T>) -> Self
    where
        T: Send + Sync + 'static,
    {
        let allocation = Arc::downgrade(allocation);

        Self { allocation }
    }

    fn address(&self) -> *const () {
        self.allocation.as_ptr().cast::<()>()
    }
}

impl PartialEq for ArcStateKey {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.allocation, &other.allocation)
    }
}

impl Eq for ArcStateKey {}

impl Hash for ArcStateKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.address().hash(state);
    }
}

impl fmt::Debug for ArcStateKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ArcStateKey")
            .field(&self.address())
            .finish()
    }
}
