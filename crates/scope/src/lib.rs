//! Cached and independently restartable computation scopes.

#![forbid(unsafe_code)]

mod cached;
mod common;
mod restartable;

pub use cached::CachedScopeHolder;
pub use common::{
    CacheValidity,
    ScopeEvent,
    ScopeKey,
    ScopeListener,
    ScopeOccurrence,
};
pub use restartable::{
    ErasedRestartableScopeHolder,
    RestartableScopeHolder,
};
