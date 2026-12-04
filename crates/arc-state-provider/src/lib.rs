//! Typed ProviderMap extensions for remembered ArcState bindings.
//!
//! [`ArcStateProviderMapExt`] uses the existing ArcState-listener TLS helpers.
//! It has no dependency on a recomposer, scope, or lifecycle implementation.

#![forbid(unsafe_code)]

mod extensions;

pub use extensions::ArcStateProviderMapExt;
