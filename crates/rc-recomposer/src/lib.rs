//! RcState-specific assembly on top of `okinawa-recomposer`.
//!
//! [`RcRecomposer`] owns a running composition. [`SubscribedRcRecomposer`] also
//! owns its RcState relay subscription.
//! [`RcStateRecomposerListener`] can also be reused by integrations combining
//! RcState with other state families. Typed dynamic-provider helpers are
//! independently available from `okinawa-rc-state-provider`.

#![forbid(unsafe_code)]

mod observation_chain;
mod recomposer;
mod result_recomposer;
mod result_state;
mod state_listener;

pub use observation_chain::{
    Observation,
    ObservationChain,
    ObservationPair,
    observe,
    observe_with_result,
};
pub use recomposer::{
    RcRecomposer,
    SubscribedRcRecomposer,
};
pub use result_recomposer::ResultRecomposer;
pub use result_state::with_result_state;
pub use state_listener::RcStateRecomposerListener;
