//! Scope construction and remembered calls with lifecycle-tracked slots.

#![forbid(unsafe_code)]

mod cached;
mod restartable;

pub use cached::CachedScopeSlotGroupExt;
pub use restartable::{
    RestartableScopeSlotGroupExt,
    RestartableScopeSlotsExt,
};
