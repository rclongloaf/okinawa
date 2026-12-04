# okinawa-graph

Maintains the structure and dependency state for incremental recomputation. `InvalidationGraph<S, L, D, V>` uses caller-defined scope keys, leaf keys, dependency keys and scope drivers.

During a pass, record each retained scope or leaf in structural order. Opening a scope allows the integration to associate reads with it. Invalidating a dependency queues affected scopes. The graph exposes the next pending scope and its driver so the integration can run it.

`cache_status` distinguishes a valid cache, an invalid cache and a dirty descendant. Use `finalize_pending_removals` to retire occurrences after reconciliation. Leaf occurrences participate in structure and ordering, while scopes own children and dependencies.

[Graph API](src/graph.rs) · [Concrete adapter](../recomposer/README.md)
