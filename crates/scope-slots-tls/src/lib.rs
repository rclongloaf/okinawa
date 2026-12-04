//! Optional scope construction and remembered calls with lifecycle-tracked slots.
//!
//! The scope and slot primitives stay independent. This adapter adds no graph,
//! listener storage or TLS key of its own.

#![forbid(unsafe_code)]

mod extensions;
mod occurrence;

pub use extensions::RecomposeScopeSlotsExt;
pub use occurrence::RecomposeScopeSlotGroupExt;
