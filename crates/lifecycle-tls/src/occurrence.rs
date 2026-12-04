use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
};
use okinawa_slots::SlotGroupSession;

use crate::LifecycleOccurrenceExt;

/// Remember-and-occur operations on a parent slot session.
pub trait LifecycleObserverSlotGroupExt {
    /// Remembers an observer at this position and reports its occurrence through TLS.
    ///
    /// `init` runs only when the slot is created. The helper returns the holder, but
    /// does not dispatch activation/deactivation: lifecycle policy stays external.
    /// Panics if the lifecycle occurrence listener is not installed.
    fn remember_occurred_lifecycle_observer<T>(
        &mut self,
        init: impl FnOnce() -> T,
    ) -> LifecycleObserverHolder
    where
        T: LifecycleObserver;

    /// Like [`Self::remember_occurred_lifecycle_observer`], recreating the observer
    /// when `keys` change. Old observer retirement and lifecycle dispatch remain
    /// the external owner's responsibility; this helper reports only the current
    /// observer's occurrence.
    fn remember_occurred_lifecycle_observer_keyed<K, T>(
        &mut self,
        keys: K,
        init: impl FnOnce() -> T,
    ) -> LifecycleObserverHolder
    where
        K: PartialEq + 'static,
        T: LifecycleObserver;
}

impl LifecycleObserverSlotGroupExt for SlotGroupSession {
    fn remember_occurred_lifecycle_observer<T>(
        &mut self,
        init: impl FnOnce() -> T,
    ) -> LifecycleObserverHolder
    where
        T: LifecycleObserver,
    {
        let observer = self.remember(|| LifecycleObserverHolder::new(init()));

        observer.occur();

        observer
    }

    fn remember_occurred_lifecycle_observer_keyed<K, T>(
        &mut self,
        keys: K,
        init: impl FnOnce() -> T,
    ) -> LifecycleObserverHolder
    where
        K: PartialEq + 'static,
        T: LifecycleObserver,
    {
        let observer = self.remember_keyed(keys, || LifecycleObserverHolder::new(init()));

        observer.occur();

        observer
    }
}
