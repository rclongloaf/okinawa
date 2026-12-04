use okinawa_arc_state_tls::{
    ArcStateChannel,
    ScopedArcState,
};
use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};
use okinawa_slots::SlotGroupSession;

/// ArcState-specific dynamic binding operations for [`ProviderMap`].
pub trait ArcStateProviderMapExt<C: ArcStateChannel> {
    /// Returns a child map with one remembered ArcState binding updated to `value`.
    fn with_arc_state_binding<K, T>(&self, group: &mut SlotGroupSession, value: T) -> ProviderMap
    where
        T: Clone + PartialEq + Send + Sync + 'static,
        K: ProviderKey<Value = ScopedArcState<T, C>>;

    /// Runs `body` with a child snapshot containing an updated ArcState binding.
    fn provide_arc_state<K, T, R>(
        &self,
        group: &mut SlotGroupSession,
        value: T,
        body: impl FnOnce(&ProviderMap) -> R,
    ) -> R
    where
        T: Clone + PartialEq + Send + Sync + 'static,
        K: ProviderKey<Value = ScopedArcState<T, C>>;

    /// Observably reads the value of an ArcState binding.
    fn read_arc_state<K, T>(&self) -> T
    where
        T: Clone + PartialEq + Send + Sync + 'static,
        K: ProviderKey<Value = ScopedArcState<T, C>>;
}

impl<C: ArcStateChannel> ArcStateProviderMapExt<C> for ProviderMap {
    fn with_arc_state_binding<K, T>(&self, group: &mut SlotGroupSession, value: T) -> ProviderMap
    where
        T: Clone + PartialEq + Send + Sync + 'static,
        K: ProviderKey<Value = ScopedArcState<T, C>>,
    {
        let initial = value.clone();
        let state = group.remember(move || ScopedArcState::<T, C>::new(initial));

        state.set(value);

        self.with_binding::<K>(state)
    }

    fn provide_arc_state<K, T, R>(
        &self,
        group: &mut SlotGroupSession,
        value: T,
        body: impl FnOnce(&ProviderMap) -> R,
    ) -> R
    where
        T: Clone + PartialEq + Send + Sync + 'static,
        K: ProviderKey<Value = ScopedArcState<T, C>>,
    {
        let child = self.with_arc_state_binding::<K, T>(group, value);

        body(&child)
    }

    fn read_arc_state<K, T>(&self) -> T
    where
        T: Clone + PartialEq + Send + Sync + 'static,
        K: ProviderKey<Value = ScopedArcState<T, C>>,
    {
        self.binding::<K>().get()
    }
}
