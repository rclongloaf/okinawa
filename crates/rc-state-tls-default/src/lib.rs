//! A shared default observation channel for thread-local RcState.

#![forbid(unsafe_code)]

use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::RcStateChannel;
use okinawa_rc_state_tls_relay::{
    RcStateRelayChannel,
    RcStateSubscriptions,
};
use typed_tls::typed_tls;

typed_tls!(
    /// The default TLS channel for RcState observations.
    pub DefaultChannel: dyn RcStateListener
);

impl RcStateChannel for DefaultChannel {}

typed_tls!(
    /// The TLS key for the event relay installed on `DefaultChannel`.
    pub DefaultRelayKey: dyn RcStateSubscriptions<DefaultChannel>
);

impl RcStateRelayChannel for DefaultChannel {
    type RelayKey = DefaultRelayKey;
}
