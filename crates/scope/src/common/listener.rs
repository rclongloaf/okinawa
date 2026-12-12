use super::ScopeKey;
use crate::ErasedRestartableScopeHolder;

/// One direct event produced by the okinawa-scope implementation.
///
/// A calculation panic unwinds directly to the caller and does not produce a
/// `Closed` event. The external owner decides whether and where to catch it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScopeEvent {
    Opened(ScopeKey),
    /// Only a restartable scope can publish an output change to its owner.
    Closed {
        key: ScopeKey,
        output_changed: bool,
    },
    CacheReturned(ScopeKey),
}

/// Result of externally validating an unchanged scope input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheValidity {
    Valid,
    Invalid,
}

/// A scope occurrence can provide a driver for independent recomposition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScopeOccurrence {
    Restartable(ErasedRestartableScopeHolder),
    Cached(ScopeKey),
}

/// Listener and cache-decision contract for both scope types.
///
/// The scope owns only its calculation and cached input/output. A listener supplied
/// by an external recomposer owns structural ordering, dependency tracking and
/// the decision whether an unchanged cached value is still valid.
pub trait ScopeListener: 'static {
    /// Reports one structural occurrence to an external owner.
    fn on_scope_occurrence(&self, scope: ScopeOccurrence);

    /// Decides whether the holder's cached output remains valid in the
    /// listener-owned dependency and occurrence graph.
    fn validate_scope(&self, key: &ScopeKey) -> CacheValidity;

    fn on_scope_event(&self, event: ScopeEvent);
}
