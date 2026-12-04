# okinawa-dsl

The ready-to-use Okinawa dialect. Import `#[composable]` and `compose!` from this crate along with `ProviderMap`, `SlotGroup`, or `SlotGroupSession` when you need them.

## Functions and blocks

- `#[composable]` adds the context parameters in the function's schema. The standard default is `Composition`, with `Providers` followed by `Slots`. Other standard schemas are `ProvidersOnly`, `SlotsOnly`, and `Empty`.
- Inside `compose! { ... }`, read a context key with `#Providers` or `#Slots` and call another marked function with `call function(...)`. `with_context { Key: value } { ... }` changes bindings for the inner block.
- Use ordinary Rust blocks inside `compose!`. Each branch, loop, and nested block can already use the DSL.
- A callback parameter marked `#[composable]` inherits the enclosing function's schema unless it specifies `context(Schema)`. Pass a closure as an ordinary argument or append it with `with`.

A standalone block takes its initial context explicitly. The optional list after `context { ... }` names locals that capture analysis can see.

```rust
use okinawa_dsl::{SlotGroup, compose};

let group = SlotGroup::new();
let offset = 7_u32;

let result = group.enter(|slots| {
    compose!(context { Slots: slots }, [offset], {
        remember all { offset * 2 }
    })
});

assert_eq!(result, 14);
```

## Composition operations

- `remember []`, `remember [keys]`, and `remember all` store a value between passes. `reset(key)` replaces a group when its key changes.
- `provide { Key: value, ... } { ... }` memoizes a child provider map and passes it to nested calls.
- `scope { ... }` gives a calculation its own recomposition boundary. `node` groups child nodes, and `node_value` publishes an optional leaf value.
- `key(item.id) { ... }` inside a loop gives that key its own slot group. Slot-dependent `if` and `match` get branch-local slot groups.
- `lifecycle` remembers an observer and reports its occurrence on each pass that reaches it.

The optional `profiling` feature adds `tracing` spans around function and scope execution. Set up a subscriber in the application to collect them.

[Recomposition example](../rc-recomposer/README.md) · [Slot operations](../slots-dsl/README.md) · [Compile-time contracts](src/contracts.md)
