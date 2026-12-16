# okinawa-dsl

The ready-to-use Okinawa dialect. Import `compose!`, the standard context keys, and slot types from this crate. For Rust context macros such as `#[context]`, `call!`, and `with_context!`, add `otaru = { version = "0.6", default-features = false, features = ["support"] }` to your dependencies and import them from `otaru::prelude::context`.

## Functions and blocks

- Import `Composable` from `okinawa_dsl` to use the standard `Providers + Slots` set. `#[context(Composable)]` adds both context arguments to the function’s signature. List keys and sets joined by `+` to form other schemas. Use `#[context()]` for an empty schema.
- Inside `compose! { ... }`, import `Providers` and `Slots` to read them as `#Providers` or `#Slots`. To call a function, give `call` the function’s schema in the same order as in `#[context]`, for example `call(Composable) function(...)`. In ordinary Rust, write `call!(Composable, function(...))`. `with_context { Key: value } { ... }` changes bindings for the inner block.
- Use ordinary Rust blocks inside `compose!` for branches and loops. A nested `compose!` expands independently and can read the active context and visible locals at its call site.
- Declare the callback type with `ctx_args!(Providers, impl FnOnce(u32))`. Pass a closure as `ctx(Providers) |value| { ... }` or append it with `with ctx(Providers) |value| { ... }`. Inside the receiving function, `call(Providers) body(value)` supplies the provider map that is active at that point.

In a function with `#[context]`, `compose!` sees the parameters and preceding `let` bindings that are visible at the call site. `remember all`, `restartable`, and `cached` use the bindings their blocks capture. In ordinary Rust, use `compose!(locals [offset], { ... })` to list captures while inheriting active context from `with_context!`.

To open a context and supply locals in one call, write `context { ... }` followed by an optional list of names.

```rust
use okinawa_dsl::{SlotGroup, Slots, compose};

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
- `restartable { ... }` gives a calculation its own recomposition boundary. `cached { ... }` keeps a result and its slots between calls and relies on the nearest enclosing restartable scope to schedule recomposition.
- `node` groups child nodes, and `node_value` publishes an optional leaf value.
- `key(item.id) { ... }` inside a loop gives that key its own slot group. Slot-dependent `if` and `match` get branch-local slot groups.
- `lifecycle` remembers an observer and reports its occurrence on each pass that reaches it.

The optional `profiling` feature adds `tracing` spans around DSL scope execution. Set up a subscriber in the application to collect them. To profile a contextual function, pass a guard factory with `#[context(profile = path, Composable)]` from Otaru.

[Recomposition example](../rc-recomposer/README.md) · [Slot operations](../slots-dsl/README.md) · [Compile-time contracts](src/contracts.md)
