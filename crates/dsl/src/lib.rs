//! Declarative composition syntax and scope adapters for recomposition.
//!
//! `#[composable]` supplies the context declared by the function's schema.
//! Use `#Key` to read a binding and `call function(...)` to invoke a composable.
//! A parameter marked `#[composable]` accepts a callback with context. It
//! inherits the function's schema unless it declares `context(Schema)`.
//!
//! `with_context { Key: value } { ... }` replaces context for the block.
//! `provide { Key: value } { ... }` memoizes a child provider map for the block.
//! `with` appends a closure to a call. `scope` creates a recomposition
//! boundary. `node` groups children, and `node_value` publishes an optional leaf value.
//! Inside a `node` block, `emit` adds children in order.
//! Given a `(node, result)` pair, `emit` adds the node and returns the result.
//!
//! Put DSL inside `compose! { ... }` in a composable function. Standalone
//! blocks use `compose!(context { Slots: slots }, [visible_locals], { ... })`.
//! A proc-macro crate can register additional syntax and context schemas
//! through `otaru-engine`.
//! The `profiling` feature adds tracing spans to function and scope execution.
//!
//! ```
//! use okinawa_dsl::{ProviderMap, SlotGroup, composable};
//! use std::rc::Rc;
//!
//! #[composable]
//! fn callback(label: String) -> Rc<dyn Fn() -> String> {
//!     compose! {
//!         remember all { Rc::new(move || label.clone()) }
//!     }
//! }
//!
//! let group = SlotGroup::new();
//! let providers = ProviderMap::new();
//! let first = group.enter(|slots| callback("hello".into(), &providers, slots));
//! let same = group.enter(|slots| callback("hello".into(), &providers, slots));
//! let changed = group.enter(|slots| callback("world".into(), &providers, slots));
//! assert!(Rc::ptr_eq(&first, &same));
//! assert!(!Rc::ptr_eq(&first, &changed));
//! assert_eq!(changed(), "world");
//! ```

#![forbid(unsafe_code)]

pub use okinawa_dsl_macros::{
    composable,
    compose,
};
pub use okinawa_provider_dsl::ProviderMap;
pub use okinawa_slots_dsl::{
    SlotGroup,
    SlotGroupSession,
};
pub use otaru_context::declare_context_key;

#[doc(hidden)]
pub use otaru_protocol as __protocol;

#[doc(hidden)]
pub use otaru_context::{
    __otaru_borrow_saved,
    __otaru_callback_argument,
    __otaru_context_probe,
    __otaru_invoke,
    __otaru_local_call,
    __otaru_mut,
    __otaru_no_snapshot,
    __otaru_overlay,
    __otaru_read,
    __otaru_shared,
    __otaru_value_argument,
};

#[doc(hidden)]
pub use okinawa_provider_dsl::{
    __okinawa_provide_plugin,
    __okinawa_providers,
    __okinawa_save_providers,
};

#[doc(hidden)]
pub use okinawa_node_dsl::{
    __okinawa_emit_child,
    __okinawa_node_body,
    node,
    node_with_result,
};

#[doc(hidden)]
pub use okinawa_scope_dsl::{
    __okinawa_scope_plugin,
    scope,
};

#[doc(hidden)]
pub use okinawa_slots_dsl::{
    __LifecycleObserverHolder,
    __LifecycleOccurrence,
    __okinawa_check_loop,
    __okinawa_key_entry,
    __okinawa_mask_slots,
    __okinawa_match_group,
    __okinawa_open_keyed,
    __okinawa_remember_plugin,
    __okinawa_reset_plugin,
    __okinawa_slots,
};

#[cfg(feature = "profiling")]
#[doc(hidden)]
pub fn __okinawa_profile(name: &'static str) -> tracing::span::EnteredSpan {
    tracing::info_span!("okinawa", name).entered()
}

#[doc = include_str!("contracts.md")]
mod contracts {}
