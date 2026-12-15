# okinawa-node

Observable output nodes with stable identity. A node contains `Empty`, a leaf `Value(T)`, one `Child`, or ordered `Children`. The `children(...)` constructor picks the representation by the number of links. Producers can link a child before its first value is available.

```rust
use okinawa_node::{Node, NodeValue};
use okinawa_rc_state::RcStateEvent;

let listener = |_: RcStateEvent| {};
let child = Node::new_uninitialized();
let root = Node::new(NodeValue::children([child.clone()]));

child.set_with_listener(NodeValue::Value(7), &listener);
assert_eq!(root.iter_with_listener(&listener).collect::<Vec<_>>(), [7]);
```

Consume the iterator after the reachable producers have filled their nodes or validated cached output. It reads each visited node through the listener and follows links in order. Repeated links repeat the output, and ancestor cycles panic.

[Node API](src/lib.rs) · [Channel-typed nodes](../node-tls/README.md) · [DSL node producers](../node-dsl/README.md)
