# okinawa-scope-tls

Scopes a `ScopeListener` to a synchronous Rust callback. Under `with_scope_listener`, use `RestartableScopeExt::call(input)` for a retained calculation or `CachedScopeExt::call(input, calculation)` to supply a fresh closure. Both methods delegate to `call_with_listener`.

Calling the extension outside an installed listener panics. A recomposer assembly typically manages the listener while it evaluates retained scopes.

[Listener setup](src/common/mod.rs) · [Explicit scopes](../scope/README.md) · [Recomposer example](../rc-recomposer/README.md)
