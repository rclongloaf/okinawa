//! Shared state backed by `Arc<RwLock<T>>` with explicit listener injection.
//!
//! Handles, keys, and events are `Send + Sync`; listeners may stay local to each
//! worker. The caller delivers changes to every observing graph and keeps shared
//! inputs stable during overlapping composition passes. Locks protect individual
//! accesses, not a snapshot of an entire pass. A poisoned lock causes a panic.

#![forbid(unsafe_code)]

mod key;
mod listener;
mod state;

pub use key::ArcStateKey;
pub use listener::{
    ArcStateEvent,
    ArcStateListener,
};
pub use state::ArcState;
