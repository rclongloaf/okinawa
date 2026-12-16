# Changelog

## Unreleased

- Upgrade to Otaru 0.7.0.
- Remove the built-in `profiling` feature and its `tracing` dependency from the DSL and recomposer.

## 0.3.0

- Upgrade to Otaru 0.6.0. Expand each `compose!` call independently and infer captures from the Rust locals visible at the call site.
- Import `#[context]` and other Rust context macros directly from Otaru. The Okinawa profiling feature instruments DSL scopes. To instrument a contextual function, pass a guard factory through Otaru’s `profile` option.

## 0.2.0

- Upgrade to Otaru 0.5.0. Declare function context with `#[context]`, use explicit schemas at call sites, and describe contextual closures with `ctx!`, `ctx_args!`, and `ctx_trait!`.
- Rename `scope` to `restartable` and add `cached` for reusing a result within its enclosing restartable scope.
- Add `ProviderMap::try_binding` for optional provider lookup.
- Add the `okinawa-tree` and `okinawa-tree-compose` crates. Use `map_leaves` and `compose_leaves` with any `ReactiveTreeNode` to recompose affected leaves independently.
- Add lazy, observed traversal through `ScopedNode::iter()` and a TLS adapter for raw `Node`. Gather results with the standard iterator `collect()`.

## 0.1.0

- Declarative Rust compositions with typed context, memoization, keyed slots, and isolated recomposition.
- Observable state with typed channels, direct observation blocks, and event relays.
- Lifecycle-managed resources, reactive output nodes, and typed providers for nested compositions.
- A standard dialect built on Otaru 0.2.0. The `okinawa` crate provides the standard APIs through its prelude.
