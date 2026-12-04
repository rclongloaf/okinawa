//! Typed ProviderMap extensions for remembered RcState bindings.
//!
//! [`RcStateProviderMapExt`] uses the existing RcState-listener TLS helpers.
//! It has no dependency on a recomposer, scope, or lifecycle implementation.

#![forbid(unsafe_code)]

mod extensions;

pub use extensions::RcStateProviderMapExt;
