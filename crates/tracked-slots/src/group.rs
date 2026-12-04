use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
    LifecycleOccurrenceListener,
};
use okinawa_slots::SlotGroup;

struct SlotGroupLifetime {
    group: SlotGroup,
}

impl LifecycleObserver for SlotGroupLifetime {
    fn on_deactivated(&mut self) {
        self.group.clear_slots();
    }

    fn on_activation_cancelled(&mut self) {
        self.group.clear_slots();
    }
}

/// A slot group whose retained contents follow one explicit lifecycle occurrence.
///
/// The lifetime occurrence is emitted before the group body. A coordinator
/// which retires occurrences in reverse structural order can therefore close
/// participants used by the body before clearing this group's slots.
#[derive(Clone)]
pub struct TrackedSlotGroup {
    slots: SlotGroup,
    lifetime: LifecycleObserverHolder,
}

impl Default for TrackedSlotGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackedSlotGroup {
    pub fn new() -> Self {
        let slots = SlotGroup::new();
        let lifetime = LifecycleObserverHolder::new(SlotGroupLifetime {
            group: slots.clone(),
        });

        Self { slots, lifetime }
    }

    /// Reports ownership and returns the raw group for use by this owner/its consumers.
    ///
    /// Call once at the owning place. Entering the returned group does not report
    /// another occurrence; keeping a clone does not postpone lifecycle cleanup.
    pub fn occur_with_listener(&self, listener: &dyn LifecycleOccurrenceListener) -> SlotGroup {
        self.lifetime.occur_with_listener(listener);

        self.slots.clone()
    }
}

impl PartialEq for TrackedSlotGroup {
    fn eq(&self, other: &Self) -> bool {
        self.slots == other.slots
    }
}

impl Eq for TrackedSlotGroup {}
