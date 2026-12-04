use std::marker::PhantomData;
use std::rc::Rc;

use okinawa_rc_state_tls::RcStateChannel;
use okinawa_rc_state_tls_relay::{
    RcStateRelayChannel,
    Subscription,
};
use typed_tls::TlsKey;

use super::{
    RcRecomposer,
    RecomposerState,
};

/// Owns a running composition and its relay subscription.
///
/// Drop it before the relay's block returns. Its subscription ends before the
/// composition runs its final lifecycle callbacks.
pub struct SubscribedRcRecomposer<K: RcStateChannel> {
    // Rust drops fields in declaration order.
    _subscription: Box<dyn Subscription>,
    recomposer: RcRecomposer<K>,
}

impl<K: RcStateChannel> SubscribedRcRecomposer<K> {
    /// Subscribes to the installed relay and returns the wrapper and the first composition result.
    /// Panics if the channel has no installed relay or the relay is dispatching an event.
    #[track_caller]
    pub fn start_subscribed<T: 'static>(composition: impl FnMut() -> T + 'static) -> (Self, T)
    where
        K: RcStateRelayChannel,
    {
        let state = Rc::new(RecomposerState::new());
        let (subscription, result) = state.with_active_listener::<K, _>(|inner| {
            let subscription = K::RelayKey::with(|relay| relay.subscribe(state.clone()));
            let result = RcRecomposer::<K>::run_initial(inner, composition);
            (subscription, result)
        });

        (
            Self {
                _subscription: subscription,
                recomposer: RcRecomposer {
                    state,
                    channel: PhantomData,
                },
            },
            result,
        )
    }

    /// Runs queued work. See [`RcRecomposer::recompose`].
    #[track_caller]
    pub fn recompose(&self) {
        self.recomposer.recompose();
    }
}
