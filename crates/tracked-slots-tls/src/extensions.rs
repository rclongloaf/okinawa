use okinawa_lifecycle_tls::with_current_lifecycle_occurrence_listener;
use okinawa_slots::{
    SlotGroup,
    SlotGroupSession,
};

use okinawa_tracked_slots::TrackedSlotGroup;

/// Enters a tracked group through the lifecycle listener installed in TLS.
pub trait TrackedSlotGroupExt {
    /// Reports ownership and returns a raw group without entering it.
    /// Panics if no lifecycle occurrence listener is installed.
    fn occur(&self) -> SlotGroup;

    /// Records the group's lifecycle occurrence and enters its slots.
    ///
    /// Panics if no lifecycle occurrence listener is installed.
    fn enter<R>(&self, body: impl FnOnce(&mut SlotGroupSession) -> R) -> R;
}

impl TrackedSlotGroupExt for TrackedSlotGroup {
    #[track_caller]
    fn occur(&self) -> SlotGroup {
        with_current_lifecycle_occurrence_listener(|listener| self.occur_with_listener(listener))
    }

    #[track_caller]
    fn enter<R>(&self, body: impl FnOnce(&mut SlotGroupSession) -> R) -> R {
        self.occur().enter(body)
    }
}
