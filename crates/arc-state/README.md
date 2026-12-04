# okinawa-arc-state

Observable shared state backed by `Arc<RwLock<T>>`. `ArcState` handles, keys and access events can cross threads. Each access takes an explicit `ArcStateListener` and reports its events synchronously on the accessing thread.

```rust
use okinawa_arc_state::{ArcState, ArcStateEvent};

let value = ArcState::new(1_u32);
let listener = |event: ArcStateEvent| println!("{event:?}");

value.set_with_listener(2, &listener);
assert_eq!(value.get_with_listener(&listener), 2);
```

The lock protects each individual read or write. For now, the caller is responsible for coordinating recomposition across threads. Finish writes and deliver change notifications to each observing graph before its pass starts. Keep shared inputs unchanged until all concurrent passes that read them finish.

A poisoned value lock panics on access.

[Cross-thread tests](tests/state.rs) · [Worker-local listeners](../arc-state-tls/README.md) · [Observable provider bindings](../arc-state-provider/README.md)
