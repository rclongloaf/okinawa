use crate::erased::ErasedRecomposeScopeHolder;
use crate::key::RecomposeScopeKey;

/// One direct event produced by the okinawa-scope implementation.
///
/// A calculation panic unwinds directly to the caller and does not produce a
/// `Closed` event. The external owner decides whether and where to catch it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecomposeScopeEvent {
    Opened(RecomposeScopeKey),
    Closed {
        key: RecomposeScopeKey,
        output_changed: bool,
    },
    CacheReturned(RecomposeScopeKey),
}

/// Result of externally validating an unchanged scope input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheValidity {
    Valid,
    Invalid,
}

/// Listener and cache-decision contract declared by
/// [`RecomposeScopeHolder`](crate::RecomposeScopeHolder).
///
/// The scope owns only its calculation and cached input/output. A listener supplied
/// by an external recomposer owns structural ordering, dependency tracking and
/// the decision whether an unchanged cached value is still valid.
pub trait RecomposeScopeListener: 'static {
    /// Reports one structural occurrence to an external owner.
    fn on_scope_occurrence(&self, scope: ErasedRecomposeScopeHolder);

    /// Decides whether the holder's cached output remains valid in the
    /// listener-owned dependency and occurrence graph.
    fn validate_scope(&self, key: &RecomposeScopeKey) -> CacheValidity;

    fn on_scope_event(&self, event: RecomposeScopeEvent);
}
