# okinawa-lifecycle-tls

Scopes a lifecycle occurrence listener to a synchronous callback on the current thread. Install it with `with_lifecycle_occurrence_listener` and call `LifecycleOccurrenceExt::occur` on a holder to report it.

`LifecycleObserverSlotGroupExt` remembers and reports an observer in a `SlotGroupSession`. The keyed variant recreates the holder when its keys change. A retained holder reports its occurrence on each pass that reaches it.

Helpers that report an occurrence require an installed listener. Lifecycle dispatch remains the coordinator's responsibility.

[Slot helpers](src/occurrence.rs) · [Tests](tests/occurrence.rs) · [Lifecycle primitives](../lifecycle/README.md)
