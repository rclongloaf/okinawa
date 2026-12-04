//! Example recomposer assembly for the independent `okinawa-*` features.
//!
//! [`Recomposer`] adapts okinawa-scope and lifecycle occurrences to one
//! domain-independent graph from `okinawa-graph`. Slot storage cleanup is an
//! independent integration in `okinawa-tracked-slots`. State-family adapters
//! live in separate assemblies such as `okinawa-rc-recomposer`.

#![forbid(unsafe_code)]

mod lifecycle_batch;
mod recomposer;

pub use lifecycle_batch::LifecycleBatch;
pub use recomposer::{
    DependencyEvent,
    ExternalDependency,
    Recomposer,
};
