//! Independently stored lifecycle observers with explicit occurrence reporting.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::Rc;

/// Receives transitions for one independently stored lifecycle participant.
///
/// # Reuse invariant
///
/// Reusing an observer instance requires its implementation and caller to
/// correctly handle the deferred lifecycle events chosen by the coordinator,
/// including completion of an earlier lifecycle and activation of a new one.
/// A new occurrence may happen before pending callbacks are dispatched; those
/// callbacks must not make the new use inconsistent. Dispatch ordering alone
/// does not guarantee this invariant, and the lifecycle primitive does not
/// validate it.
pub trait LifecycleObserver: 'static {
    /// Called when activation is dispatched after a successful occurrence.
    fn on_activated(&mut self) {}

    /// Called after an active observer stops occurring in the retained structure.
    fn on_deactivated(&mut self) {}

    /// Called when a pending observer disappears before activation is dispatched.
    fn on_activation_cancelled(&mut self) {}
}

/// Stable identity and ownership of one lifecycle observer.
///
/// Storage is deliberately independent from slot groups. The reference may be
/// remembered in a slot, captured by a callback, or owned by user code.
/// Reuse of the same instance must satisfy the [`LifecycleObserver`] invariant.
#[derive(Clone)]
pub struct LifecycleObserverHolder {
    inner: Rc<RefCell<dyn LifecycleObserver>>,
}

impl LifecycleObserverHolder {
    pub fn new<T: LifecycleObserver>(value: T) -> Self {
        let inner: Rc<RefCell<dyn LifecycleObserver>> = Rc::new(RefCell::new(value));

        Self { inner }
    }

    /// Reports this observer's occurrence through an explicitly supplied listener.
    pub fn occur_with_listener(&self, listener: &dyn LifecycleOccurrenceListener) {
        listener.on_lifecycle_occurrence(self.clone());
    }

    /// Invokes `on_activated` for a lifecycle coordinator.
    pub fn dispatch_activated(&self) {
        self.inner.borrow_mut().on_activated();
    }

    /// Invokes `on_deactivated` for a lifecycle coordinator.
    pub fn dispatch_deactivated(&self) {
        self.inner.borrow_mut().on_deactivated();
    }

    /// Invokes `on_activation_cancelled` for a lifecycle coordinator.
    pub fn dispatch_activation_cancelled(&self) {
        self.inner.borrow_mut().on_activation_cancelled();
    }

    fn ptr(&self) -> *const () {
        Rc::as_ptr(&self.inner) as *const ()
    }
}

impl PartialEq for LifecycleObserverHolder {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for LifecycleObserverHolder {}

impl Hash for LifecycleObserverHolder {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ptr().hash(state);
    }
}

impl fmt::Debug for LifecycleObserverHolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("LifecycleObserverHolder")
            .field(&self.ptr())
            .finish()
    }
}

/// Listener for explicit lifecycle-observer occurrences.
pub trait LifecycleOccurrenceListener: 'static {
    fn on_lifecycle_occurrence(&self, observer: LifecycleObserverHolder);
}

impl<F> LifecycleOccurrenceListener for F
where
    F: Fn(LifecycleObserverHolder) + 'static,
{
    fn on_lifecycle_occurrence(&self, observer: LifecycleObserverHolder) {
        self(observer);
    }
}
