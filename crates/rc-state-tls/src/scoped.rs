use crate::RcStateExt;
use std::fmt;
use std::hash::{
    Hash,
    Hasher,
};
use std::marker::PhantomData;

use crate::RcStateChannel;
use okinawa_rc_state::RcState;

/// An RcState whose TLS observation channel is fixed by `K`.
///
/// Clones share the allocation and preserve the channel. The marker takes no
/// storage and adds no allocation. Low-level, explicitly keyed access to raw
/// RcState remains available through [`RcStateExt`]; all accesses to one
/// allocation must use the same observation channel to deliver changes to its readers.
///
/// Only observed value access is exposed; identity keys come from listener events.
/// ```compile_fail,E0599
/// # use okinawa_rc_state::RcStateListener;
/// # use okinawa_rc_state_tls::{RcStateChannel, ScopedRcState};
/// # use typed_tls::typed_tls;
/// # typed_tls!(Events: dyn RcStateListener);
/// # impl RcStateChannel for Events {}
/// # fn invalid(state: ScopedRcState<i32, Events>) {
/// state.key();
/// # }
/// ```
pub struct ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    state: RcState<T>,
    channel: PhantomData<fn() -> K>,
}

impl<T, K> ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    pub fn new(value: T) -> Self {
        Self {
            state: RcState::new(value),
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

impl<T, K> Clone for ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            channel: PhantomData,
        }
    }
}

impl<T, K> PartialEq for ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
    }
}

impl<T, K> Eq for ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
}

impl<T, K> Hash for ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        self.state.hash(hasher);
    }
}

impl<T, K> fmt::Debug for ScopedRcState<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ScopedRcState").field(&self.state).finish()
    }
}
