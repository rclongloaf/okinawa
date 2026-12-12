//! Typed, domain-independent invalidation graph.
//!
//! Scopes own children, dependencies, and cache state. Restartable scopes
//! also provide a recomposition driver. Terminal leaves participate in
//! structural ordering, identity claims, and removal.

#![forbid(unsafe_code)]

mod cache_status;
mod graph;
mod key;
mod occurrence;

pub use cache_status::CacheStatus;
pub use graph::InvalidationGraph;
pub use key::GraphKey;
pub use occurrence::{
    Occurrence,
    OccurrenceKey,
};
