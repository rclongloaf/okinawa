use okinawa_scope::CachedScopeHolder;
use okinawa_scope_tls::CachedScopeExt;
use okinawa_slots::SlotGroupSession;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;

pub trait CachedScopeSlotGroupExt {
    /// Remembers the scope and its slots, then supplies a fresh calculation for this call.
    fn remember_called_cached_scope<I, O>(
        &mut self,
        input: I,
        calculation: impl FnOnce(I, &mut SlotGroupSession) -> O,
    ) -> O
    where
        I: Clone + PartialEq + 'static,
        O: Clone + 'static;
}

impl CachedScopeSlotGroupExt for SlotGroupSession {
    fn remember_called_cached_scope<I, O>(
        &mut self,
        input: I,
        calculation: impl FnOnce(I, &mut SlotGroupSession) -> O,
    ) -> O
    where
        I: Clone + PartialEq + 'static,
        O: Clone + 'static,
    {
        let (scope, group) = self.remember(|| (CachedScopeHolder::new(), TrackedSlotGroup::new()));
        scope.call(input, |input| {
            group.enter(|slots| calculation(input, slots))
        })
    }
}
