use okinawa_scope::RestartableScopeHolder;
use okinawa_slots::SlotGroupSession;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;

/// Opt-in construction of a scope owning one lifecycle-tracked slot group.
pub trait RestartableScopeSlotsExt<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    /// Creates the group once and enters it whenever the calculation executes.
    ///
    /// The callback receives the scope input first, followed by the slot session.
    /// Returning a cached output does not enter or trim the slots; the external
    /// recomposer must retain the scope's cached occurrence subtree as usual.
    /// Retiring that subtree clears slots through the group's lifecycle observer,
    /// even while callers retain clones of the scope holder.
    ///
    /// Construction needs no listener. Execution requires the lifecycle listener
    /// installed in TLS and panics if absent. Calculation panics propagate without
    /// rollback. Scope validation and lifecycle dispatch remain external policy.
    fn new_with_slots(calculation: impl FnMut(I, &mut SlotGroupSession) -> O + 'static) -> Self;
}

impl<I, O> RestartableScopeSlotsExt<I, O> for RestartableScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn new_with_slots(
        mut calculation: impl FnMut(I, &mut SlotGroupSession) -> O + 'static,
    ) -> Self {
        let group = TrackedSlotGroup::new();

        Self::new(move |input| group.enter(|slots| calculation(input, slots)))
    }
}
