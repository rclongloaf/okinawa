# okinawa-scope

Memoized computations with stable identity. Both scope types clone their inputs and outputs, compare inputs for equality, and report each call to a `ScopeListener`. The listener can request a fresh calculation even when the input is unchanged.

- `RestartableScopeHolder<I, O>` stores an `FnMut(I) -> O`. Use `call_with_listener(listener, input)` to evaluate it. A scheduler can use its erased holder to recompose with the last input. The output must support equality comparison.
- `CachedScopeHolder<I, O>` takes a fresh `FnOnce(I) -> O` in `call_with_listener(listener, input, calculation)`. The holder keeps the latest input and result, and the closure may borrow from the call site.

[Restartable scope](src/restartable/holder.rs) · [Cached scope](src/cached/holder.rs) · [Listener contract](src/common/listener.rs) · [TLS calls](../scope-tls/README.md) · [Scope-owned slots](../scope-slots-tls/README.md)
