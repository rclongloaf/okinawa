//! Relays RcState events to subscribers and to the previous TLS listener.

#![forbid(unsafe_code)]

use std::cell::{
    Cell,
    RefCell,
};
use std::marker::PhantomData;
use std::rc::{
    Rc,
    Weak,
};

use okinawa_rc_state::{
    RcStateEvent,
    RcStateListener,
};
use okinawa_rc_state_tls::with_forwarding_listener;
use okinawa_rc_state_tls_relay::{
    RcStateRelayChannel,
    RcStateSubscriptions,
    RelayChain,
    Subscription,
};
use slotmap::{
    DefaultKey,
    DenseSlotMap,
};
use typed_tls::TlsKey;

#[derive(Default)]
struct Registry {
    listeners: RefCell<DenseSlotMap<DefaultKey, Rc<dyn RcStateListener>>>,
    installed: Cell<bool>,
    dispatching: Cell<bool>,
}

impl Registry {
    fn dispatch(&self, event: &RcStateEvent) {
        assert!(
            !self.dispatching.replace(true),
            "okinawa_rc_state_tls_relay_slotmap: nested dispatch",
        );
        let _dispatch = ResetFlag(&self.dispatching);
        for listener in self.listeners.borrow().values() {
            listener.on_state_event(event.clone());
        }
    }
}

/// Installs one subscription registry for a particular RcState channel.
pub struct RcStateEventRelay<K: RcStateRelayChannel> {
    registry: Rc<Registry>,
    channel: PhantomData<fn() -> K>,
}

impl<K: RcStateRelayChannel> Default for RcStateEventRelay<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: RcStateRelayChannel> RcStateEventRelay<K> {
    pub fn new() -> Self {
        Self {
            registry: Rc::new(Registry::default()),
            channel: PhantomData,
        }
    }

    /// Installs the relay for this block and forwards events to the previous listener.
    ///
    /// Every subscription must be released before the block returns. Subscribers
    /// are called in unspecified order. Dispatching another event through this
    /// relay, adding a subscription, or dropping one during dispatch panics.
    pub fn with_installed<R>(&self, body: impl FnOnce() -> R) -> R {
        assert!(
            !self.registry.installed.replace(true),
            "okinawa_rc_state_tls_relay_slotmap: relay already installed",
        );
        let _reset = ResetFlag(&self.registry.installed);

        let subscriptions = RegistrySubscriptions(&self.registry);
        K::RelayKey::set(&subscriptions, || {
            with_forwarding_listener::<K, _>(&|event| self.registry.dispatch(&event), || {
                let result = body();
                assert!(
                    !self.has_subscriptions(),
                    "okinawa_rc_state_tls_relay_slotmap: subscriptions outlived the relay block",
                );
                result
            })
        })
    }

    pub fn has_subscriptions(&self) -> bool {
        !self.registry.listeners.borrow().is_empty()
    }
}

impl<K: RcStateRelayChannel> RelayChain for &RcStateEventRelay<K> {
    fn run<R>(self, body: impl FnOnce() -> R) -> R {
        self.with_installed(body)
    }
}

struct RegistrySubscriptions<'a>(&'a Rc<Registry>);

impl<K: RcStateRelayChannel> RcStateSubscriptions<K> for RegistrySubscriptions<'_> {
    fn subscribe(&self, listener: Rc<dyn RcStateListener>) -> Box<dyn Subscription> {
        let registry = self.0;
        assert!(
            !registry.dispatching.get(),
            "okinawa_rc_state_tls_relay_slotmap: cannot subscribe during dispatch",
        );
        let key = registry.listeners.borrow_mut().insert(listener);
        Box::new(RegistrySubscription {
            registry: Rc::downgrade(registry),
            key,
        })
    }
}

struct RegistrySubscription {
    registry: Weak<Registry>,
    key: DefaultKey,
}

impl Subscription for RegistrySubscription {}

impl Drop for RegistrySubscription {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.upgrade() {
            assert!(
                !registry.dispatching.get(),
                "okinawa_rc_state_tls_relay_slotmap: cannot unsubscribe during dispatch",
            );
            let removed = registry.listeners.borrow_mut().remove(self.key);
            drop(removed);
        }
    }
}

struct ResetFlag<'a>(&'a Cell<bool>);

impl Drop for ResetFlag<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}
