# okinawa-slots-dsl

Adds slot operations to an Okinawa dialect. It registers `Slots` as a mutable `SlotGroupSession` and supplies a Rust control-flow transform.

| Operation | Effect on slots |
| --- | --- |
| `remember [] { ... }` | Reuses the value at the current position. |
| `remember [keys] { ... }` | Recreates the value when the listed keys change. |
| `remember all { ... }` | Derives keys from lexical captures and context reads in the constructor. |
| `reset(key) { ... }` | Starts a new child slot group when the key changes. |
| `lifecycle [] { ... }` | Stores an observer and reports its occurrence through the active lifecycle listener. Also accepts explicit keys or `all`. |
| `key(item.id) { ... }` inside a loop | Opens the slots for a key. The entry keeps its slots across reordering. |

When a branch in `if` or `match` uses the current `Slots` binding, the selected branch receives its own slot session. The transform resolves the context schemas of `call` expressions that affect this decision. A loop opens one keyed group if its body uses `key`. Several blocks can run in one iteration, and their keys must be unique across the whole pass. Slot operations in the repeating part of the loop belong inside a `key` that supplies their slot session. A `remember all` constructor snapshots the contexts its body uses, including those required by its calls.

A custom dialect enables `compiler`, installs context support and calls `compiler::install(&mut engine, facade, runtime)`. The facade exports the `Slots` companion. Enable `support` for the generated code and pass the path to the support crate as `runtime`, for example `::okinawa_dsl::__slots_dsl`. To use another key, call `compiler::install_control_flow` with that key and the same runtime path.

[Slots](../slots/README.md) · [Compiler tests](../dsl-standard/tests/compiler.rs) · [Standard DSL examples](../dsl/tests/declarative.rs)
