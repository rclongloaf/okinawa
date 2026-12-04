//! Typed, domain-independent invalidation graph.
//!
//! The graph distinguishes executable scopes from terminal leaf occurrences.
//! Only scopes own children, dependencies, cache state, and a recomposition
//! driver. Leaves only participate in structural ordering, identity claims,
//! and removal.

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
