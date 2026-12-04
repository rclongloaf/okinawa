# okinawa-dsl-macros

Procedural macro entry points for the standard dialect. The declarations choose the public names `#[composable]` and `compose!`, resolve the facade in the calling crate, and invoke the compiler with the standard plugin set.

The `profiling` feature configures the function and scope instrumentation hook. The facade enables it alongside the corresponding `tracing` implementation.

Applications import the macros through `okinawa-dsl`, which also exports the types and helpers used by expanded code. To declare a different pair of macro names, call `otaru_context::declare_macros!` in your own procedural macro crate.

[Macro declarations](src/lib.rs) · [Standard facade](../README.md) · [Custom dialect setup](../tests/fixtures/extensions/macros/src/lib.rs)
