#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

pub use okinawa_dsl::*;
#[doc(hidden)]
pub use okinawa_dsl_macros::__library_context_host as __otaru_context_host;
pub use okinawa_dsl_macros::{
    __library_compose as compose,
    __library_context as context,
};
pub use prelude::*;

/// Standard composition macros, state, recomposers, and the traits used by their APIs.
pub mod prelude {
    pub use crate::{
        call,
        compose,
        context,
        ctx,
        ctx_args,
        ctx_trait,
        val,
    };
    pub use okinawa_arc_state::{
        ArcState,
        ArcStateEvent,
        ArcStateListener,
    };
    pub use okinawa_arc_state_provider::ArcStateProviderMapExt;
    pub use okinawa_arc_state_tls::{
        ArcStateChannel,
        ArcStateExt,
        ScopedArcState,
    };
    pub use okinawa_dsl::{
        Composable,
        ProviderMap,
        Providers,
        SlotGroup,
        SlotGroupSession,
        Slots,
    };
    pub use okinawa_lifecycle::LifecycleObserver;
    pub use okinawa_node_tls::{
        ScopedNode,
        ScopedNodeValue,
    };
    pub use okinawa_provider::ProviderKey;
    pub use okinawa_rc_recomposer::{
        ObservationChain,
        RcRecomposer,
        ResultRecomposer,
        SubscribedRcRecomposer,
        observe,
        observe_with_result,
        with_result_state,
    };
    pub use okinawa_rc_state::{
        LateRcState,
        RcState,
        RcStateEvent,
        RcStateListener,
    };
    pub use okinawa_rc_state_provider::RcStateProviderMapExt;
    pub use okinawa_rc_state_tls::{
        RcStateChannel,
        RcStateExt,
        ScopedRcState,
    };
    pub use okinawa_rc_state_tls_default::{
        DefaultChannel,
        DefaultRelayKey,
    };
    pub use okinawa_rc_state_tls_relay::{
        RcStateRelayChannel,
        RcStateSubscriptions,
        RelayChain,
    };
    pub use okinawa_rc_state_tls_relay_slotmap::RcStateEventRelay;
    pub use okinawa_tracked_slots::TrackedSlotGroup;
    pub use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
    pub use okinawa_tree::{
        NodeContent,
        ReactiveTreeNode,
        ReactiveTreeOutput,
    };
    pub use okinawa_tree_compose::ReactiveTreeNodeExt;
    pub use typed_tls::{
        TlsKey,
        typed_tls,
    };
}
