# okinawa-dsl-macros

Procedural macro entry points for the standard dialect. `compose!` resolves the facade in the calling crate and invokes the compiler with the standard plugin set. The facade exports `context` with the same dependency lookup. For a custom dialect, pass `support = path::to::facade` to select its host compiler.

The `profiling` feature configures the function and scope instrumentation hook. The facade enables it alongside the corresponding `tracing` implementation.

Applications import the macros through `okinawa-dsl`, which also exports the types and helpers used by expanded code. Use `otaru_context_dsl::declare_context_block_macro!` in your own procedural macro crate to expose a different block macro.

[Macro declarations](src/lib.rs) · [Standard facade](../README.md) · [Custom dialect setup](../tests/fixtures/extensions/macros/src/lib.rs)
