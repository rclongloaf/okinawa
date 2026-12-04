# okinawa-tracked-slots

Ties the contents of a `SlotGroup` to an explicit lifecycle occurrence. `TrackedSlotGroup::occur_with_listener` reports the owning occurrence and returns a raw `SlotGroup`. The owner can pass this handle to code that needs a slot session.

```rust
group.occur_with_listener(listener).enter(|slots| {
    slots.remember(|| String::from("retained"))
})
```

Report the occurrence at the owner on each pass. Entering the returned group uses its slots. When a coordinator dispatches deactivation or cancelled activation, the contents are cleared even if callers still hold copies of the group handle.

[Lifecycle and slot tests](tests/group.rs) · [TLS helper](../tracked-slots-tls/README.md) · [Slots](../slots/README.md)
