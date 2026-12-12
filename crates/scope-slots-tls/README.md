# okinawa-scope-slots-tls

Connects recomposition scopes to lifecycle-tracked slot groups. Use `RestartableScopeSlotsExt::new_with_slots(|input, slots| ...)` to construct a scope with its own group. The group is entered when the calculation executes and cleared when the lifecycle coordinator retires it.

`RestartableScopeSlotGroupExt::remember_called_restartable_scope` stores a child scope at a position in a parent session and calls it. Pass changing values through the scope input. The keyed variant recreates the child scope when its recreation keys change.

`CachedScopeSlotGroupExt::remember_called_cached_scope` stores the cached scope and its child slots. Supply a fresh `FnOnce(I, &mut SlotGroupSession) -> O` each time. The child slots are entered when the body runs. A cache hit reports one occurrence for the scope and preserves its subtree.

Calling a remembered scope uses the current scope and lifecycle listeners.

[Restartable adapter](src/restartable/occurrence.rs) · [Cached adapter](src/cached/occurrence.rs) · [DSL boundaries](../scope-dsl/README.md)
