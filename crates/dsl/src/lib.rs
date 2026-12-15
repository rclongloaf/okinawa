//! Declarative composition syntax and scope adapters for recomposition.
//!
//! `#[context(Composable)]` declares the standard context set `Providers + Slots`.
//! Import `Providers` or `Slots` when reading or binding those keys.
//! Use `#Key` to read a binding and `call(Composable) function(...)` to invoke a
//! composable that takes this set. Use `ctx_args!(Providers, impl FnOnce())` to
//! add context arguments to a callback type.
//!
//! `with_context { Key: value } { ... }` replaces context for the block.
//! `provide { Key: value } { ... }` memoizes a child provider map for the block.
//! `with` appends an argument to a call. Use `ctx(Providers) || { ... }` to declare
//! a closure’s context. `restartable` creates a recomposition boundary. `cached`
//! keeps a result and its slots between calls. `node` groups children, and
//! `node_value` publishes an optional leaf value.
//! Inside a `node` block, `emit` adds children in order.
//! Given a `(node, result)` pair, `emit` adds the node and returns the result.
//!
//! Put DSL inside `compose! { ... }` in a composable function. Standalone
//! blocks use `compose!(context { Slots: slots }, [visible_locals], { ... })`.
//! A proc-macro crate can register additional syntax through `otaru-engine`.
//! Declare reusable context schemas with Otaru’s `context_set!`.
//! The `profiling` feature adds tracing spans to function and scope execution.
//!
//! ```
//! use okinawa_dsl::{Composable, ProviderMap, SlotGroup, compose, context};
//! use std::rc::Rc;
//!
//! #[context(Composable)]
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

pub use okinawa_dsl_keys::{
    Providers,
    Slots,
};
#[doc(hidden)]
pub use okinawa_dsl_macros::__okinawa_context_host as __otaru_context_host;
pub use okinawa_dsl_macros::{
    Providers,
    Slots,
    compose,
    context,
};

otaru_context::context_set!(pub Composable = Providers + Slots);

pub use okinawa_provider_dsl::ProviderMap;
pub use okinawa_slots_dsl::{
    SlotGroup,
    SlotGroupSession,
};
pub use otaru_context::{
    call,
    ctx,
    ctx_args,
    ctx_trait,
    val,
    with_context,
    with_current_context,
};

#[doc(hidden)]
pub use otaru_context as __context_support;

#[doc(hidden)]
pub use otaru_protocol as __protocol;

#[doc(hidden)]
pub use okinawa_node_dsl as __node_dsl;
#[doc(hidden)]
pub use okinawa_provider_dsl as __provider_dsl;
#[doc(hidden)]
pub use okinawa_scope_dsl as __scope_dsl;
#[doc(hidden)]
pub use okinawa_slots_dsl as __slots_dsl;
#[doc(hidden)]
pub use otaru_context_dsl as __context_dsl;

#[cfg(feature = "profiling")]
#[doc(hidden)]
pub fn __okinawa_profile(name: &'static str) -> tracing::span::EnteredSpan {
    tracing::info_span!("okinawa", name).entered()
}

#[doc = include_str!("contracts.md")]
mod contracts {}
