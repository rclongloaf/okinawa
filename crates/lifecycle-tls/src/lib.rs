//! Optional thread-local syntax for lifecycle-occurrence listeners.

#![forbid(unsafe_code)]

mod extensions;
mod listener_context;
mod occurrence;

pub use extensions::LifecycleOccurrenceExt;
pub use listener_context::{
    with_current_lifecycle_occurrence_listener,
    with_lifecycle_occurrence_listener,
};
pub use occurrence::LifecycleObserverSlotGroupExt;
