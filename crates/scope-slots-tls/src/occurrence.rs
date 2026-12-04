use okinawa_scope::RecomposeScopeHolder;
use okinawa_scope_tls::RecomposeScopeExt;
use okinawa_slots::SlotGroupSession;

use crate::RecomposeScopeSlotsExt;

/// Remember-and-call operations on a parent slot session.
pub trait RecomposeScopeSlotGroupExt {
    /// Remembers a scope at this position, reports its occurrence and returns its value.
    ///
    /// The calculation is retained only when the slot is first created. Later calls
    /// reuse it, so changing data must be passed through `input`, not new captures.
    /// Changed input recomputes the same scope without replacing its slots; valid
    /// unchanged input can reuse the cached output. Both paths report an occurrence.
    ///
    /// Scope and lifecycle listeners must be installed in TLS. Lifecycle and cleanup
    /// follow [`RecomposeScopeSlotsExt::new_with_slots`].
    fn remember_called_recompose_scope<I, O>(
        &mut self,
        input: I,
        calculation: impl FnMut(I, &mut SlotGroupSession) -> O + 'static,
    ) -> O
    where
        I: Clone + PartialEq + 'static,
        O: Clone + PartialEq + 'static;

    /// Like [`Self::remember_called_recompose_scope`], but replaces the holder and
    /// its slots when `keys` change according to [`SlotGroupSession::remember_keyed`].
    ///
    /// Equal keys retain the original calculation and captures. The old scope's
    /// lifecycle is retired by the external recomposer, not synchronously by this
    /// helper. Keys are recreation conditions, independently of `input`.
    fn remember_called_recompose_scope_keyed<K, I, O>(
        &mut self,
        keys: K,
        input: I,
        calculation: impl FnMut(I, &mut SlotGroupSession) -> O + 'static,
    ) -> O
    where
        K: PartialEq + 'static,
        I: Clone + PartialEq + 'static,
        O: Clone + PartialEq + 'static;
}

impl RecomposeScopeSlotGroupExt for SlotGroupSession {
    fn remember_called_recompose_scope<I, O>(
        &mut self,
        input: I,
        calculation: impl FnMut(I, &mut SlotGroupSession) -> O + 'static,
    ) -> O
    where
        I: Clone + PartialEq + 'static,
        O: Clone + PartialEq + 'static,
    {
        self.remember(|| RecomposeScopeHolder::new_with_slots(calculation))
            .call(input)
    }

    fn remember_called_recompose_scope_keyed<K, I, O>(
        &mut self,
        keys: K,
        input: I,
        calculation: impl FnMut(I, &mut SlotGroupSession) -> O + 'static,
    ) -> O
    where
        K: PartialEq + 'static,
        I: Clone + PartialEq + 'static,
        O: Clone + PartialEq + 'static,
    {
        self.remember_keyed(keys, || RecomposeScopeHolder::new_with_slots(calculation))
            .call(input)
    }
}
