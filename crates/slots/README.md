# okinawa-slots

Slots keep values by position across repeated passes. Each `SlotGroup::enter` starts at the first slot and supplies a `SlotGroupSession`. A successful pass drops slots it no longer visits.

```rust
use okinawa_slots::SlotGroup;

let group = SlotGroup::new();

let calculate = |input| group.enter(|slots| {
    slots.remember_keyed(input, || input * 2)
});

assert_eq!(calculate(21), 42);
assert_eq!(calculate(21), 42);
assert_eq!(calculate(6), 12);
```

`remember` retains a value by position, while `remember_keyed` recreates it when the key changes. Use a stable call order for positional slots.

`KeyedGroup` retains distinct child groups by key across reordering. Omitted keys are removed after a successful pass, and a duplicate key in a pass is an error. `MatchGroup` retains the active case until selection changes or the pass selects no case.

[Slot API](src/slot_group.rs) · [Keyed and branch syntax](../slots-dsl/README.md) · [Lifecycle-tracked slots](../tracked-slots/README.md)
