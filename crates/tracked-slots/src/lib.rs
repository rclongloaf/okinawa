//! Slot storage cleanup driven by an explicitly reported lifecycle occurrence.
//!
//! [`TrackedSlotGroup::occur_with_listener`] records ownership and returns the raw
//! group. Optional TLS extensions live in `okinawa-tracked-slots-tls`.
//! This crate depends on neither TLS nor a recomposer or graph.

#![forbid(unsafe_code)]

mod group;

pub use group::TrackedSlotGroup;
