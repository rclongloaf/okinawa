# okinawa-scope-tls

Scopes a `RecomposeScopeListener` to a synchronous Rust callback. Under `with_recompose_scope_listener`, `RecomposeScopeExt::call(input)` delegates to `call_with_listener` using the current listener.

Calling the extension outside an installed listener panics. A recomposer assembly typically manages the listener while it evaluates retained scopes.

[Listener setup](src/listener_context.rs) · [Explicit scopes](../scope/README.md) · [Recomposer example](../rc-recomposer/README.md)
