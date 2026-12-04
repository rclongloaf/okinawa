//! Persistent typed provider snapshots without state or TLS policy.

#![forbid(unsafe_code)]

mod key;
mod map;
mod value;

pub use key::ProviderKey;
pub use map::ProviderMap;
