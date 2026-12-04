# okinawa-arc-state-tls

Provides TLS-based access to `ArcState`. An `ArcStateChannel` identifies the key where each worker installs its own listener.

- `ArcStateExt` adds `state.get::<Channel>()` and `state.set::<Channel>(value)` to raw handles.
- `ScopedArcState<T, Channel>` fixes the channel in the type while letting the handle cross threads.

Install the listener separately on every accessing thread. Listener delivery between workers is up to the integration.

[Worker-local listener tests](tests/state_access.rs) · [Shared state semantics](../arc-state/README.md)
