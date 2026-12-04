//! Reference-counted local state family.

#![forbid(unsafe_code)]

mod key;
mod late_state;
mod listener;
mod state;

pub use key::RcStateKey;
pub use late_state::LateRcState;
pub use listener::{
    RcStateEvent,
    RcStateListener,
};
pub use state::RcState;
