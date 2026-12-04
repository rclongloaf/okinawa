use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::Rc;

use crate::key::RecomposeScopeKey;
use crate::listener::RecomposeScopeListener;

pub(crate) trait ErasedRecomposeScope: 'static {
    fn recompose_with_listener(
        &self,
        key: RecomposeScopeKey,
        listener: &dyn RecomposeScopeListener,
    );
}

/// A type-erased holder passed across the object-safe listener boundary.
///
/// It retains the original scope allocation, compares by allocation identity,
/// and exposes only the operation required by an external recomposer adapter.
#[derive(Clone)]
pub struct ErasedRecomposeScopeHolder {
    key: RecomposeScopeKey,
    scope: Rc<dyn ErasedRecomposeScope>,
}

impl ErasedRecomposeScopeHolder {
    pub(crate) fn from_allocation<T>(scope: Rc<T>) -> Self
    where
        T: ErasedRecomposeScope,
    {
        Self {
            key: RecomposeScopeKey::from_allocation(scope.clone()),
            scope,
        }
    }

    pub fn key(&self) -> RecomposeScopeKey {
        self.key.clone()
    }

    /// Recomputes the retained scope using its last input.
    pub fn recompose_with_listener(&self, listener: &dyn RecomposeScopeListener) {
        self.scope
            .recompose_with_listener(self.key.clone(), listener)
    }
}

impl PartialEq for ErasedRecomposeScopeHolder {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for ErasedRecomposeScopeHolder {}

impl Hash for ErasedRecomposeScopeHolder {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}

impl fmt::Debug for ErasedRecomposeScopeHolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ErasedRecomposeScopeHolder")
            .field(&self.key)
            .finish()
    }
}
