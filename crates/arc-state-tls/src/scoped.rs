use crate::ArcStateExt;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::marker::PhantomData;

use crate::ArcStateChannel;
use okinawa_arc_state::ArcState;

/// An ArcState whose TLS observation channel is fixed by `K`.
///
/// Clones share the allocation and preserve the channel. The marker takes no
/// storage and adds no allocation. Low-level, explicitly keyed access to raw
/// ArcState remains available through [`ArcStateExt`]; all accesses to one
/// allocation must use the same observation channel to deliver changes to its readers.
///
/// Only observed value access is exposed; identity keys come from listener events.
/// ```compile_fail,E0599
/// # use okinawa_arc_state::ArcStateListener;
/// # use okinawa_arc_state_tls::{ArcStateChannel, ScopedArcState};
/// # use typed_tls::typed_tls;
/// # typed_tls!(Events: dyn ArcStateListener);
/// # impl ArcStateChannel for Events {}
/// # fn invalid(state: ScopedArcState<i32, Events>) {
/// state.key();
/// # }
/// ```
pub struct ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
    state: ArcState<T>,
    channel: PhantomData<fn() -> K>,
}

impl<T, K> Default for ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + Default + 'static,
    K: ArcStateChannel,
{
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T, K> ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
    pub fn new(value: T) -> Self {
        Self {
            state: ArcState::new(value),
            channel: PhantomData,
        }
    }

    #[track_caller]
    pub fn get(&self) -> T {
        self.state.get::<K>()
    }

    #[track_caller]
    pub fn set(&self, value: T) {
        self.state.set::<K>(value);
    }
}

impl<T, K> Clone for ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            channel: PhantomData,
        }
    }
}

impl<T, K> PartialEq for ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
    }
}

impl<T, K> Eq for ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
}

impl<T, K> Hash for ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        self.state.hash(hasher);
    }
}

impl<T, K> fmt::Debug for ScopedArcState<T, K>
where
    T: Clone + PartialEq + Send + Sync + 'static,
    K: ArcStateChannel,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ScopedArcState").field(&self.state).finish()
    }
}
