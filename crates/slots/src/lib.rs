//! Independent listener-free slot storage and typed keyed/match controllers.

#![deny(unsafe_code)]

#[allow(
    unsafe_code,
    reason = "the raw positional slot allocation is isolated behind a safe private facade"
)]
mod buffer;

mod keyed_group;
mod match_group;
mod remember_captured;
mod slot_group;

#[cfg(test)]
mod tests;

pub use keyed_group::{
    KeyedGroup,
    KeyedGroupSession,
};
pub use match_group::{
    MatchGroup,
    MatchGroupSession,
};
pub use slot_group::{
    SlotGroup,
    SlotGroupSession,
};
