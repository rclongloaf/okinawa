use okinawa_scope_slots_tls::CachedScopeSlotGroupExt;
use okinawa_slots::SlotGroupSession;

#[doc(hidden)]
pub fn cached<I, R>(
    slots: &mut SlotGroupSession,
    input: I,
    calculation: impl FnOnce(I, &mut SlotGroupSession) -> R,
) -> R
where
    I: Clone + PartialEq + 'static,
    R: Clone + 'static,
{
    slots.remember_called_cached_scope(input, calculation)
}
