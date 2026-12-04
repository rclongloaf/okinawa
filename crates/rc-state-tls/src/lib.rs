//! Optional thread-local syntax for the RcState family.

#![forbid(unsafe_code)]

mod extensions;
mod scoped;

use okinawa_rc_state::{
    RcStateEvent,
    RcStateListener,
};
use typed_tls::{
    ScopedValue,
    TlsKey,
};

pub use extensions::RcStateExt;
pub use scoped::ScopedRcState;

/// Selects the TLS listener for one RcState observation channel.
///
/// Declare a channel with `typed_tls::typed_tls!(Channel: dyn RcStateListener)`
/// and implement this trait for it. Distinct channel types
/// let scoped state and nodes enforce their channel at compile time.
pub trait RcStateChannel:
    TlsKey<Item = dyn for<'scope> ScopedValue<'scope, Value = dyn RcStateListener + 'scope>> + 'static
{
}

/// Temporarily delivers channel events to `listener` and then the previous one.
pub fn with_forwarding_listener<K: RcStateChannel, R>(
    listener: &dyn RcStateListener,
    body: impl FnOnce() -> R,
) -> R {
    let mut body = Some(body);
    match K::try_with(|previous| {
        let forward = |event: RcStateEvent| {
            listener.on_state_event(event.clone());
            previous.on_state_event(event);
        };
        K::set(&forward, body.take().expect("listener body called once"))
    }) {
        Ok(result) => result,
        Err(_) => K::set(listener, body.take().expect("listener body called once")),
    }
}
