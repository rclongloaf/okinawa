//! Memoized recompose scopes with explicit listener injection.

#![forbid(unsafe_code)]

mod erased;
mod key;
mod listener;
mod scope;

pub use erased::ErasedRecomposeScopeHolder;
pub use key::RecomposeScopeKey;
pub use listener::{
    CacheValidity,
    RecomposeScopeEvent,
    RecomposeScopeListener,
};
pub use scope::RecomposeScopeHolder;
