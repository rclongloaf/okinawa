# okinawa-arc-state-provider

Adds observable bindings backed by `ArcState` through `ArcStateProviderMapExt`. Define a `ProviderKey` whose value type is `ScopedArcState<T, Channel>` and install the channel's listener on the accessing thread.

- `with_arc_state_binding` remembers the state handle at a slot, updates it and returns a child snapshot.
- `provide_arc_state` gives that snapshot to a callback.
- `read_arc_state` observes the current value through the channel.

A shared state handle can be distributed to workers. The provider snapshot and slot session stay on the thread that created them.

[Provider tests](tests/provider.rs) · [Provider snapshots](../provider/README.md) · [Shared state listeners](../arc-state-tls/README.md)
