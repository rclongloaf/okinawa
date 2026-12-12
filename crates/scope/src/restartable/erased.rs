use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::Rc;

use crate::{
    ScopeKey,
    ScopeListener,
};

pub(crate) trait ErasedRestartableScope: 'static {
    fn recompose_with_listener(&self, key: ScopeKey, listener: &dyn ScopeListener);
}

/// A type-erased holder passed across the object-safe listener boundary.
///
/// It retains the original scope allocation, compares by allocation identity,
/// and exposes only the operation required by an external recomposer adapter.
#[derive(Clone)]
pub struct ErasedRestartableScopeHolder {
    key: ScopeKey,
    scope: Rc<dyn ErasedRestartableScope>,
}

impl ErasedRestartableScopeHolder {
    pub(crate) fn from_allocation<T>(scope: Rc<T>) -> Self
    where
        T: ErasedRestartableScope,
    {
        Self {
            key: ScopeKey::from_allocation(scope.clone()),
            scope,
        }
    }

    pub fn key(&self) -> ScopeKey {
        self.key.clone()
    }

    /// Recomputes the retained scope using its last input.
    pub fn recompose_with_listener(&self, listener: &dyn ScopeListener) {
        self.scope
            .recompose_with_listener(self.key.clone(), listener)
    }
}

impl PartialEq for ErasedRestartableScopeHolder {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for ErasedRestartableScopeHolder {}

impl Hash for ErasedRestartableScopeHolder {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl fmt::Debug for ErasedRestartableScopeHolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ErasedRestartableScopeHolder")
            .field(&self.key)
            .finish()
    }
}
