# okinawa-rc-state

Observable state for single-threaded code. `RcState<T>` shares a value between cloned handles and reports reads and writes through an explicit `RcStateListener`.

```rust
use okinawa_rc_state::{RcState, RcStateEvent};

let value = RcState::new(1_u32);
let listener = |event: RcStateEvent| println!("{event:?}");

assert_eq!(value.get_with_listener(&listener), 1);
value.set_with_listener(2, &listener);
assert_eq!(value.get_with_listener(&listener), 2);
```

A write emits `Write` before comparison. A changed value also emits `Changed`. Handles compare by allocation identity. `LateRcState` provides a stable handle that can be assigned later and panics if read before its first assignment.

[TLS access](../rc-state-tls/README.md) · [Recomposer integration](../rc-recomposer/README.md)
