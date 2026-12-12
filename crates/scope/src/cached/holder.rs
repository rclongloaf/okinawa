use std::cell::RefCell;
use std::rc::Rc;

use crate::common::ScopeCache;
use crate::{
    CacheValidity,
    ScopeEvent,
    ScopeKey,
    ScopeListener,
    ScopeOccurrence,
};

/// Holds the last input and output of a calculation evaluated at its call site.
pub struct CachedScopeHolder<I, O> {
    scope: Rc<RefCell<ScopeCache<I, O>>>,
}

impl<I, O> Default for CachedScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<I, O> CachedScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + 'static,
{
    pub fn new() -> Self {
        Self {
            scope: Rc::new(RefCell::new(ScopeCache::new())),
        }
    }

    pub fn key(&self) -> ScopeKey {
        ScopeKey::from_allocation(Rc::clone(&self.scope))
    }

    pub fn cached_output(&self) -> Option<O> {
        self.scope.borrow().output().cloned()
    }

    /// Reports an occurrence and consumes this call's calculation only on a cache miss.
    pub fn call_with_listener(
        &self,
        listener: &dyn ScopeListener,
        input: I,
        calculation: impl FnOnce(I) -> O,
    ) -> O {
        let key = self.key();
        listener.on_scope_occurrence(ScopeOccurrence::Cached(key.clone()));

        let input_matches = self.scope.borrow().matches(&input);
        let output = if input_matches && listener.validate_scope(&key) == CacheValidity::Valid {
            self.cached_output()
                .expect("validated scope has cached output")
        } else {
            self.scope.borrow_mut().begin();
            listener.on_scope_event(ScopeEvent::Opened(key.clone()));
            let output = calculation(input.clone());
            self.scope.borrow_mut().finish(input, output.clone());
            listener.on_scope_event(ScopeEvent::Closed {
                key: key.clone(),
                output_changed: false,
            });
            output
        };
        listener.on_scope_event(ScopeEvent::CacheReturned(key));
        output
    }
}

impl<I, O> Clone for CachedScopeHolder<I, O> {
    fn clone(&self) -> Self {
        Self {
            scope: Rc::clone(&self.scope),
        }
    }
}

impl<I, O> PartialEq for CachedScopeHolder<I, O> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.scope, &other.scope)
    }
}

impl<I, O> Eq for CachedScopeHolder<I, O> {}
