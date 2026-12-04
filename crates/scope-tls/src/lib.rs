//! Optional thread-local syntax for okinawa-scope listeners.

#![forbid(unsafe_code)]

mod extensions;
mod listener_context;

pub use extensions::RecomposeScopeExt;
pub use listener_context::{
    with_current_recompose_scope_listener,
    with_recompose_scope_listener,
};
