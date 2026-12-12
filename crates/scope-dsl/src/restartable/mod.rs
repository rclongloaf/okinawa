use okinawa_scope_slots_tls::RestartableScopeSlotGroupExt;
use okinawa_slots::SlotGroupSession;

/// Remembers a calculation with all changing data supplied through its input.
/// The function pointer rejects hidden captures, including `Copy` locals.
#[doc(hidden)]
pub fn restartable<I, R>(
    slots: &mut SlotGroupSession,
    input: I,
    calculation: fn(I, &mut SlotGroupSession) -> R,
) -> R
where
    I: Clone + PartialEq + 'static,
    R: Clone + PartialEq + 'static,
{
    slots.remember_called_restartable_scope(input, calculation)
}
