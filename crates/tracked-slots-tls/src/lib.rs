//! Optional TLS extensions for lifecycle-tracked slot groups.
//!
//! [`TrackedSlotGroupExt::occur`] reports ownership through the listener installed
//! by `okinawa-lifecycle-tls` and returns the raw slot group without entering it.
//! [`TrackedSlotGroupExt::enter`] combines occurrence and entry. Both methods panic
//! without an installed listener; this crate introduces no additional TLS slot.
//! For explicit listeners, use `okinawa-tracked-slots` directly.

#![forbid(unsafe_code)]

mod extensions;

pub use extensions::TrackedSlotGroupExt;
