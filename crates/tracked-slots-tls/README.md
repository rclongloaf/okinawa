# okinawa-tracked-slots-tls

Adds `TrackedSlotGroupExt` for code that already runs under a lifecycle occurrence listener.

- `group.occur()` reports the owning occurrence and returns the raw group.
- `group.enter(|slots| ...)` reports the occurrence and opens a slot session in one call.

Both methods use the listener installed by `okinawa-lifecycle-tls` and panic outside that listener's scope. For a listener passed as an ordinary argument, use `TrackedSlotGroup::occur_with_listener`.

[Extension API](src/extensions.rs) · [Lifecycle-tracked slots](../tracked-slots/README.md)
