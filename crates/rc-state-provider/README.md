# okinawa-rc-state-provider

Adds local observable provider bindings through `RcStateProviderMapExt`. Define a `ProviderKey` whose value type is `ScopedRcState<T, Channel>` and run the operations with that channel's listener installed.

- `with_state_binding` remembers the state handle at a slot, updates its value and returns a child provider snapshot.
- `provide_state` runs a callback with that child snapshot.
- `read_state` reads the state's current value through the channel so the active calculation can observe it.

The map contains the state handle. Updates at the same slot preserve that handle while observed readers can react to value changes.

[Provider tests](tests/provider.rs) · [Snapshot semantics](../provider/README.md) · [Listener setup](../rc-recomposer/README.md)
