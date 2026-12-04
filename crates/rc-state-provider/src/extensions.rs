use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};
use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_slots::SlotGroupSession;

/// RcState-specific dynamic binding operations for [`ProviderMap`].
pub trait RcStateProviderMapExt<C: RcStateChannel> {
    /// Returns a child map with one remembered RcState binding updated to `value`.
    fn with_state_binding<K, T>(&self, group: &mut SlotGroupSession, value: T) -> ProviderMap
    where
        T: Clone + PartialEq + 'static,
        K: ProviderKey<Value = ScopedRcState<T, C>>;

    /// Runs `body` with a child snapshot containing an updated RcState binding.
    fn provide_state<K, T, R>(
        &self,
        group: &mut SlotGroupSession,
        value: T,
        body: impl FnOnce(&ProviderMap) -> R,
    ) -> R
    where
        T: Clone + PartialEq + 'static,
        K: ProviderKey<Value = ScopedRcState<T, C>>;

    /// Observably reads the value of an RcState binding.
    fn read_state<K, T>(&self) -> T
    where
        T: Clone + PartialEq + 'static,
        K: ProviderKey<Value = ScopedRcState<T, C>>;
}

impl<C: RcStateChannel> RcStateProviderMapExt<C> for ProviderMap {
    fn with_state_binding<K, T>(&self, group: &mut SlotGroupSession, value: T) -> ProviderMap
    where
        T: Clone + PartialEq + 'static,
        K: ProviderKey<Value = ScopedRcState<T, C>>,
    {
        let initial = value.clone();
        let state = group.remember(move || ScopedRcState::<T, C>::new(initial));

        state.set(value);

        self.with_binding::<K>(state)
    }

    fn provide_state<K, T, R>(
        &self,
        group: &mut SlotGroupSession,
        value: T,
        body: impl FnOnce(&ProviderMap) -> R,
    ) -> R
    where
        T: Clone + PartialEq + 'static,
        K: ProviderKey<Value = ScopedRcState<T, C>>,
    {
        let child = self.with_state_binding::<K, T>(group, value);

        body(&child)
    }

    fn read_state<K, T>(&self) -> T
    where
        T: Clone + PartialEq + 'static,
        K: ProviderKey<Value = ScopedRcState<T, C>>,
    {
        self.binding::<K>().get()
    }
}
