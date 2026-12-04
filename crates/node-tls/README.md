# okinawa-node-tls

Binds output nodes to the RcState observation channel in their type. `ScopedNode<T, K>` uses the listener installed under `K` when publishing and collecting values. Child links in `ScopedNodeValue<T, K>` all use the same channel.

Set a producer's output with `set_empty`, `set_value`, or `set_children`. A consumer calls `collect()` while the channel's listener is installed. The standard DSL's `node` operation returns a handle of this type.

[Node and channel examples](src/lib.rs) · [Explicit-listener nodes](../node/README.md) · [DSL node producers](../node-dsl/README.md) · [Channel setup](../rc-state-tls/README.md)
