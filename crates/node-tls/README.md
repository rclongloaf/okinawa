# okinawa-node-tls

Binds output nodes to the RcState observation channel in their type. `ScopedNode<T, K>` uses the listener installed under `K` when publishing and reading values. Child links in `ScopedNodeValue<T, K>` all use the same channel.

Set a producer's output with `set_empty`, `set_value`, or `set_children`. `iter()` yields leaf values in child order. Use `node.iter().collect::<Vec<_>>()` to gather them into a vector. The channel listener observes each node when the iterator visits it. The standard DSL's `node` operation returns a handle of this type.

For a raw `Node`, import `okinawa_node_tls::NodeExt` and call `node.iter::<MyChannel>()` to choose the TLS channel at the call site. Use the same channel for writes to that tree.

[Node and channel examples](src/lib.rs) · [Explicit-listener nodes](../node/README.md) · [DSL node producers](../node-dsl/README.md) · [Channel setup](../rc-state-tls/README.md)
