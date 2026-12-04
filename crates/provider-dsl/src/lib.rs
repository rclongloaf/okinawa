//! The Providers context key and the memoized `provide` block.
#![forbid(unsafe_code)]

#[cfg(feature = "compiler")]
pub mod compiler;
#[cfg(feature = "support")]
mod support;
#[cfg(feature = "support")]
pub use support::*;
