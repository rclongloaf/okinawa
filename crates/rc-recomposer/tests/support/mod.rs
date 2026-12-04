#![allow(dead_code)]

use std::marker::PhantomData;

use okinawa_rc_recomposer::RcStateRecomposerListener;
use okinawa_rc_state::RcStateKey;
use okinawa_rc_state_tls::RcStateChannel;
use okinawa_recomposer::Recomposer;

pub struct TestRecomposer<K: RcStateChannel> {
    inner: Recomposer<RcStateKey>,
    state_listener: RcStateRecomposerListener<RcStateKey>,
    channel: PhantomData<fn() -> K>,
}

impl<K: RcStateChannel> TestRecomposer<K> {
    pub fn new() -> Self {
        let inner = Recomposer::new();
        let state_listener = RcStateRecomposerListener::new(inner.clone());

        Self {
            inner,
            state_listener,
            channel: PhantomData,
        }
    }

    pub fn with_observation<R>(&self, body: impl FnOnce() -> R) -> R {
        K::set(&self.state_listener, body)
    }

    pub fn run_initial<R>(&self, body: impl FnOnce() -> R) -> R {
        self.with_observation(|| self.inner.run_initial(body))
    }

    pub fn recompose(&self) {
        self.with_observation(|| self.inner.recompose());
    }

    pub fn dispose(&self) {
        self.with_observation(|| self.inner.dispose());
    }
}

impl<K: RcStateChannel> Clone for TestRecomposer<K> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            state_listener: self.state_listener.clone(),
            channel: PhantomData,
        }
    }
}
