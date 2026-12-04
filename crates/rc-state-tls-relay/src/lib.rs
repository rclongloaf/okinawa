//! TLS channel keys, subscription interfaces, and guards for RcState event relays.

#![forbid(unsafe_code)]

mod relay_chain;

pub use relay_chain::{
    RelayChain,
    RelayPair,
};

use std::rc::Rc;

use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::RcStateChannel;
use typed_tls::{
    ScopedValue,
    TlsKey,
};

/// Subscription access for the relay installed on a channel.
pub trait RcStateSubscriptions<K: RcStateChannel> {
    /// Registers a listener and returns a guard that unregisters it on drop.
    #[must_use = "dropping the guard immediately removes the subscription"]
    fn subscribe(&self, listener: Rc<dyn RcStateListener>) -> Box<dyn Subscription>;
}

/// Associates an RcState channel with its TLS key for event relays.
/// Declare a separate relay key for each channel.
///
/// ```
/// use okinawa_rc_state::RcStateListener;
/// use okinawa_rc_state_tls_relay::{RcStateRelayChannel, RcStateSubscriptions};
/// use okinawa_rc_state_tls::RcStateChannel;
/// use typed_tls::typed_tls;
///
/// typed_tls!(UiChannel: dyn RcStateListener);
/// typed_tls!(UiRelayKey: dyn RcStateSubscriptions<UiChannel>);
/// impl RcStateChannel for UiChannel {}
/// impl RcStateRelayChannel for UiChannel {
///     type RelayKey = UiRelayKey;
/// }
///
/// typed_tls!(DataChannel: dyn RcStateListener);
/// typed_tls!(DataRelayKey: dyn RcStateSubscriptions<DataChannel>);
/// impl RcStateChannel for DataChannel {}
/// impl RcStateRelayChannel for DataChannel {
///     type RelayKey = DataRelayKey;
/// }
/// ```
pub trait RcStateRelayChannel: RcStateChannel + Sized {
    /// Declare a key for `dyn RcStateSubscriptions<Self>` with `typed_tls::typed_tls!`.
    type RelayKey: TlsKey<
        Item = dyn for<'scope> ScopedValue<'scope, Value = dyn RcStateSubscriptions<Self> + 'scope>,
    >;
}

/// A subscription guard. Dropping the guard releases the registration.
///
/// ```
/// use std::{cell::Cell, rc::Rc};
/// use okinawa_rc_state_tls_relay::Subscription;
///
/// struct Guard(Rc<Cell<bool>>);
/// impl Subscription for Guard {}
/// impl Drop for Guard {
///     fn drop(&mut self) {
///         self.0.set(false);
///     }
/// }
///
/// let active = Rc::new(Cell::new(true));
/// let guard: Box<dyn Subscription> = Box::new(Guard(active.clone()));
/// drop(guard);
/// assert!(!active.get());
/// ```
pub trait Subscription {}
