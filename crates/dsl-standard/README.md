# okinawa-dsl-standard

Assembles the standard compiler configuration. Use `standard(facade_path)` to build it against your own facade, or `standard_for_caller()` to find the calling crate's dependency on `okinawa-dsl` or `okinawa`, including a Cargo alias.

The standard dialect installs the argument, context, provider, scope, node, and slot plugins. Use the shared `#[context]` to declare the typed context for functions and closure parameters. Use `ctx(Providers) |value| { … }` to give an inline closure an explicit schema.

Plugin emitters receive the operation payload. They read context with `with_current_context!` or `val!` and scope replacement bindings around the child plan with `with_context!`.

A custom dialect can register more plugins or replace an existing operation after calling `standard`. Its attribute can choose its own default schema.

The facade supplies keys such as `Providers` and `Slots`. It also re-exports the support crates under `__context_dsl`, `__node_dsl`, `__provider_dsl`, `__scope_dsl` and `__slots_dsl`. An emitter builds its calls from the runtime path it receives at registration. A facade that re-exports `okinawa-dsl` also gets these paths.

[Standard setup](src/lib.rs) · [Custom dialect example](../dsl/tests/fixtures/extensions/macros/src/lib.rs) · [Otaru plugin API](https://github.com/rclongloaf/otaru/blob/main/crates/engine/src/compiler.rs)
