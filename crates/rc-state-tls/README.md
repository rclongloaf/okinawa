# okinawa-rc-state-tls

Provides TLS-based access to `RcState`. Declare a channel with `typed_tls!(Channel: dyn RcStateListener)` and implement `RcStateChannel` for it. Install a listener for the duration of a callback.

- `RcStateExt` adds `state.get::<Channel>()` and `state.set::<Channel>(value)` to raw handles.
- `ScopedRcState<T, Channel>` fixes the channel in the handle's type and offers `get()` and `set(value)`.
- `with_forwarding_listener::<Channel, _>` temporarily installs a listener and forwards each event to the previous listener for that channel.

Reads and writes require a listener in the selected channel. Use the same channel consistently for a state allocation so its observations and writes reach the intended coordinator.

[Channel and recomposer example](../rc-recomposer/README.md) · [State access tests](tests/state_access.rs)
