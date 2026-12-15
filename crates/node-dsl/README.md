# okinawa-node-dsl

Adds reactive output nodes and ordered child emission to an Okinawa dialect. Each `node` publishes through a stable handle and uses a recomposable boundary from `okinawa-scope-dsl`.

- Use `emit node { ... }` to add a nested node to the enclosing node. Use `emit call(Slots) component(...)` or `emit { handle }` to add a handle from an expression.
- An `if`, `match`, or keyed loop emits children in execution order. Wrap a branch in its own `node` to recompose it independently.
- `node_value { ... }` creates a leaf from `Option<T>`. `None` clears the leaf's value while keeping its handle.

| Block | Body result | DSL result |
| --- | --- | --- |
| `node { ... }` | `()`, with children added through `emit` | `ScopedNode<T, K>` |
| `node_with_result { ... }` | `R`, with children added through `emit` | `(ScopedNode<T, K>, R)` |
| `node_value { ... }` | `Option<T>` | `ScopedNode<T, K>` |
| `node_value_with_result { ... }` | `(Option<T>, R)` | `(ScopedNode<T, K>, R)` |

`emit` returns `()` for a node handle and returns the second element for a `(node, result)` pair. In both cases it adds the node to the enclosing block.

```rust
node {
    let count = emit node_with_result {
        let rows = rows.get();
        let count = rows.len();
        for (id, label) in rows {
            key(id) {
                emit node_value { Some(label) };
            }
        }
        count
    };

    if count == 0 {
        emit node_value { Some("Empty") };
    }
}
```

The same rule applies to `emit call(Slots) component(...)` and `emit { expression }` when the expression returns a node handle with a result. In `node_value_with_result`, the result is available even when the leaf value is `None`.

Enable `compiler` and call `compiler::install` to register the syntax. Register the `Slots` context key for the dialect and enable `support` to expose the node helpers. The installer takes a path for those helpers and a path for the shared emitter from `okinawa-scope-dsl`.

[Node values](../node-tls/README.md) · [Scope boundaries](../scope-dsl/README.md) · [Working examples](../dsl/tests/declarative.rs)
