# Okinawa

Okinawa is a general-purpose declarative Rust library. Describe how to produce a value or perform work, then recompose the parts affected by state changes. Use it for interfaces, scene trees, asynchronous work, or data processing.

```toml
[dependencies]
okinawa = { git = "https://github.com/rclongloaf/okinawa" }
otaru = { version = "0.6", default-features = false, features = ["support"] }
```

Okinawa provides `Composable`, the context set with `Providers` and `Slots`. Otaru provides the `#[context]` attribute that adds those keys to a function.

```rust
use okinawa::prelude::*;
use otaru::prelude::context::context;

#[context(Composable)]
fn doubled(count: ScopedRcState<u32, DefaultChannel>) -> u32 {
    compose! { restartable { count.get() * 2 } }
}

let count = ScopedRcState::<_, DefaultChannel>::new(20);
let input = count.clone();
let providers = ProviderMap::new();
let slots = TrackedSlotGroup::new();

ResultRecomposer::<DefaultChannel, _>::start_with_observation(
    move || slots.enter(|session| doubled(input.clone(), &providers, session)),
    |recomposer| {
        assert_eq!(recomposer.recompose(), 40);
        count.set(21);
        assert_eq!(recomposer.recompose(), 42);
    },
);
```

The prelude brings in `compose!`, states and channels, recomposers, event relays, provider keys, node handles, slots, and lifecycle observers. Use an event relay to manage multiple recomposers with independent lifetimes. Enable the `profiling` feature for tracing spans around DSL scope execution. To profile a contextual function, pass a guard factory through Otaru’s `#[context(profile = path, Composable)]`.

`ReactiveTreeNodeExt` in the prelude adds `map_leaves` and `compose_leaves` to `ScopedNode` and other `ReactiveTreeNode` implementations. Both use `Slots` to run a separate composition for each leaf. [Tree traversal example](https://github.com/rclongloaf/okinawa#mapping-and-composing-tree-leaves)

Requires Rust 1.95 or newer.

[Full guide and examples](https://github.com/rclongloaf/okinawa#readme) · [API documentation](https://docs.rs/okinawa)
