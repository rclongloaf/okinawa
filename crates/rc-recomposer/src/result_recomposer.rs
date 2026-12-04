use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_rc_state_tls_relay::RcStateRelayChannel;

use crate::{
    RcRecomposer,
    SubscribedRcRecomposer,
    with_result_state,
};

/// Pairs a recomposer with the state holding its latest composition result.
///
/// The wrapper can own a subscribed recomposer or borrow a recomposer within
/// its observation block.
pub struct ResultRecomposer<K, T, R = SubscribedRcRecomposer<K>>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    recomposer: R,
    result: ScopedRcState<T, K>,
}

impl<K, T, R> ResultRecomposer<K, T, R>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    /// Pairs a recomposer with the state returned at startup by
    /// [`with_result_state`](crate::with_result_state).
    pub fn new(recomposer: R, result: ScopedRcState<T, K>) -> Self {
        Self { recomposer, result }
    }
}

impl<K, T> ResultRecomposer<K, T>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    /// Starts a composition using the installed relay and returns the wrapper
    /// and the first composition result.
    ///
    /// Drop the wrapper before the relay's block returns.
    #[track_caller]
    pub fn start_subscribed(composition: impl FnMut() -> T + 'static) -> (Self, T)
    where
        K: RcStateRelayChannel,
    {
        let (recomposer, result) =
            SubscribedRcRecomposer::start_subscribed(with_result_state::<K, _>(composition));
        let value = result.get();
        (Self::new(recomposer, result), value)
    }

    /// Starts a composition and passes its result wrapper to the observation block.
    pub fn start_with_observation<U>(
        composition: impl FnMut() -> T + 'static,
        body: impl for<'scope> FnOnce(ResultRecomposer<K, T, &'scope RcRecomposer<K>>) -> U,
    ) -> U {
        RcRecomposer::start_with_observation(
            with_result_state::<K, _>(composition),
            |recomposer, result| body(ResultRecomposer::new(recomposer, result)),
        )
    }

    /// Runs pending work, then returns the latest value.
    ///
    /// Call this while the relay for `K` is installed.
    #[track_caller]
    pub fn recompose(&self) -> T {
        self.recomposer.recompose();
        self.result.get()
    }
}

impl<K, T> ResultRecomposer<K, T, &RcRecomposer<K>>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    /// Runs pending work, then returns the latest value.
    #[track_caller]
    pub fn recompose(&self) -> T {
        self.recomposer.recompose();
        self.result.get()
    }
}
