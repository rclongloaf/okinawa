use okinawa_rc_state::RcState;

use crate::RcStateChannel;

/// Access to a raw state through an explicitly selected TLS observation channel.
///
/// Use the same channel for all reads and writes of an allocation. The direct
/// API uses `get_with_listener` and `set_with_listener`; TLS methods keep short names.
/// Both methods panic if the selected channel has no installed listener.
pub trait RcStateExt<T>
where
    T: Clone + PartialEq + 'static,
{
    /// Reads the state using the listener installed under `K`.
    fn get<K>(&self) -> T
    where
        K: RcStateChannel;

    /// Writes the state using the listener installed under `K`.
    fn set<K>(&self, value: T)
    where
        K: RcStateChannel;
}

impl<T> RcStateExt<T> for RcState<T>
where
    T: Clone + PartialEq + 'static,
{
    #[track_caller]
    fn get<K>(&self) -> T
    where
        K: RcStateChannel,
    {
        K::KEY.with(|listener| self.get_with_listener(listener))
    }

    #[track_caller]
    fn set<K>(&self, value: T)
    where
        K: RcStateChannel,
    {
        K::KEY.with(|listener| self.set_with_listener(value, listener));
    }
}
