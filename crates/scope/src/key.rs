use std::any::Any;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::Rc;

/// Stable key identifying one memoized computation scope.
///
/// The erased `Rc` shares the scope-state allocation itself. Producing a key
/// only increments that allocation's reference count; it does not allocate a
/// separate identity object.
#[derive(Clone)]
pub struct RecomposeScopeKey {
    allocation: Rc<dyn Any>,
}

impl RecomposeScopeKey {
    pub(super) fn from_allocation<T>(allocation: Rc<T>) -> Self
    where
        T: 'static,
    {
        Self { allocation }
    }

    fn ptr(&self) -> *const () {
        Rc::as_ptr(&self.allocation).cast::<()>()
    }
}

impl PartialEq for RecomposeScopeKey {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.allocation, &other.allocation)
    }
}

impl Eq for RecomposeScopeKey {}

impl Hash for RecomposeScopeKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ptr().hash(state);
    }
}

impl fmt::Debug for RecomposeScopeKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("RecomposeScopeKey")
            .field(&self.ptr())
            .finish()
    }
}
