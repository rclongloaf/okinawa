# okinawa-scope

A memoized computation with stable identity. `RecomposeScopeHolder<I, O>` stores a calculation, the latest input, and its cached output. Both input and output support cloning and equality comparison.

Call `call_with_listener(listener, input)` with a `RecomposeScopeListener`. The call reports the scope's occurrence. It runs the calculation when the input changes or the listener rejects the cached result. A scheduler can use the erased holder to recompute with the last input and observe whether the output changed.

[Scope API](src/scope.rs) · [Listener contract](src/listener.rs) · [TLS calls](../scope-tls/README.md) · [Scope-owned slots](../scope-slots-tls/README.md)
