use okinawa_arc_state::ArcState;

use crate::ArcStateChannel;

/// Access to a raw state through an explicitly selected TLS observation channel.
///
/// Use the same channel for all reads and writes of an allocation. The direct
/// API uses `get_with_listener` and `set_with_listener`; TLS methods keep short names.
/// Both methods panic if the selected channel has no installed listener.
pub trait ArcStateExt<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    /// Reads the state using the listener installed under `K`.
    fn get<K>(&self) -> T
    where
        K: ArcStateChannel;

    /// Writes the state using the listener installed under `K`.
    fn set<K>(&self, value: T)
    where
        K: ArcStateChannel;
}

impl<T> ArcStateExt<T> for ArcState<T>
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    #[track_caller]
    fn get<K>(&self) -> T
    where
        K: ArcStateChannel,
    {
        K::KEY.with(|listener| self.get_with_listener(listener))
    }

    #[track_caller]
    fn set<K>(&self, value: T)
    where
        K: ArcStateChannel,
    {
        K::KEY.with(|listener| self.set_with_listener(value, listener));
    }
}
