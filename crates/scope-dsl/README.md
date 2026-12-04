# okinawa-scope-dsl

Adds recomposition boundaries to an Okinawa dialect. The generated code remembers a child scope in the current `Slots` and runs its body with that scope's slot session.

- `scope { ... }` uses visible captures as inputs. `scope (value = expression) { ... }` supplies explicit inputs when the caller wants to choose them or needs to use opaque Rust macros in the body.
- Other active context keys cross the boundary using their configured save and restore handlers.

Enable `compiler` and call `compiler::install` to register the syntax. Enable `support` on the facade side and run these operations under a recomposer that supplies the scope and lifecycle listeners. A custom dialect can supply an instrumentation hook through `Engine::set_profile_hook`.

Plugins that introduce recomposable boundaries can reuse `compiler::parse_boundary` and `compiler::lower_boundary` and provide their own body lowering.

[Scope adapter](../scope-slots-tls/README.md) · [Working examples](../dsl/tests/declarative.rs)
