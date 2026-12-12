//! Optional thread-local syntax for okinawa-scope listeners.

#![forbid(unsafe_code)]

mod cached;
mod common;
mod restartable;

pub use cached::CachedScopeExt;
pub use common::{
    with_current_scope_listener,
    with_scope_listener,
};
pub use restartable::RestartableScopeExt;
