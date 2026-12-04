# okinawa-dsl-standard

Assembles the standard compiler configuration. Use `standard(facade_path)` to build it against your own facade, or `standard_for_caller()` to find the calling crate's dependency on `okinawa-dsl` or `okinawa`, including a Cargo alias.

The standard dialect registers `Providers` and `Slots`, the `Composition`, `ProvidersOnly`, `SlotsOnly`, and `Empty` schemas, and the argument, context, provider, scope, node, and slot plugins. `Composition` is the default schema.

A custom dialect can register more plugins, replace an existing operation, or choose a different default schema after calling `standard`.

[Standard setup](src/lib.rs) · [Custom dialect example](../dsl/tests/fixtures/extensions/macros/src/lib.rs) · [Otaru plugin API](https://docs.rs/otaru-engine/0.2.0/otaru_engine/trait.Plugin.html)
