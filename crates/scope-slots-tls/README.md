# okinawa-scope-slots-tls

Connects recomposition scopes to lifecycle-tracked slot groups. Use `RecomposeScopeSlotsExt::new_with_slots(|input, slots| ...)` to construct a scope with its own group. The group is entered when the calculation executes and cleared when the lifecycle coordinator retires it.

`RecomposeScopeSlotGroupExt::remember_called_recompose_scope` stores a child scope at a position in a parent session and calls it. Pass changing values through the scope input. The keyed variant recreates the child scope when its recreation keys change.

Calling a remembered scope uses the current scope and lifecycle listeners. The adapters use the listener contexts provided by the separate crates.

[Scope adapter](src/extensions.rs) · [Remembered calls](src/occurrence.rs) · [DSL boundaries](../scope-dsl/README.md)
