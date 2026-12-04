//! Optional thread-local syntax for the ArcState family.
//!
//! State handles can cross threads. Each thread installs its own local
//! `&dyn ArcStateListener` under the same key; TLS never broadcasts changes.

#![forbid(unsafe_code)]

mod extensions;
mod scoped;

use okinawa_arc_state::ArcStateListener;
use typed_tls::{
    ScopedValue,
    TlsKey,
};

pub use extensions::ArcStateExt;
pub use scoped::ScopedArcState;

/// Selects the TLS listener for one ArcState observation channel.
///
/// Declare a channel with `typed_tls::typed_tls!(Channel: dyn ArcStateListener)`
/// and implement this trait for it. Scoped state handles
/// carry the channel in their type.
pub trait ArcStateChannel:
    TlsKey<Item = dyn for<'scope> ScopedValue<'scope, Value = dyn ArcStateListener + 'scope>> + 'static
{
}
