# okinawa-scope-dsl

Adds recomposition boundaries to an Okinawa dialect. The generated code remembers a child scope in the current `Slots` and runs its body with that scope's slot session.

- `restartable { ... }` caches a result and can run independently during recomposition. Its result supports equality comparison so the recomposer can detect changes.
- `cached { ... }` caches a result and receives a fresh closure on every call. An invalidation schedules the nearest enclosing restartable scope. A cache hit preserves the block’s slots and child occurrences.

Both forms use visible captures as inputs. Supply explicit inputs as in `cached (value = expression) { ... }` or `restartable (value = expression) { ... }` to choose the inputs or use opaque Rust macros in the body. Other active context keys cross either boundary through their configured save and restore handlers.

Enable `compiler` and call `compiler::install` to register the syntax. Enable `support` on the facade side and run these operations under a recomposer that supplies the scope and lifecycle listeners. A custom dialect can supply an instrumentation hook through `Engine::set_profile_hook`.

Plugins that introduce recomposable boundaries can reuse `compiler::parse_boundary` and `compiler::lower_boundary` and provide their own body lowering.

[Scope adapter](../scope-slots-tls/README.md) · [Working examples](../dsl/tests/declarative.rs)
