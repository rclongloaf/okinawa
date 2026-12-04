//! Scoped output nodes and ordered child emission.
#![forbid(unsafe_code)]

#[cfg(feature = "compiler")]
pub mod compiler;
#[cfg(feature = "support")]
mod support;
#[cfg(feature = "support")]
pub use support::*;
