# okinawa-dsl-macros

Procedural macro entry points for the standard dialect. `compose!` resolves the facade in the calling crate and compiles its block with the standard plugin set. Import `#[context]` from Otaru to open the typed context and publish visible Rust locals.

The `profiling` feature configures the DSL scope instrumentation hook. The facade enables it alongside the corresponding `tracing` implementation.

Applications import the macros through `okinawa-dsl`, which also exports the types and helpers used by expanded code. Use `otaru_context_dsl::declare_context_block_macro!` in your own procedural macro crate to expose a different block macro.

[Macro declarations](src/lib.rs) · [Standard facade](../README.md) · [Custom dialect setup](../tests/fixtures/extensions/macros/src/lib.rs)
