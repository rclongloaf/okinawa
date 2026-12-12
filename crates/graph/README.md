# okinawa-graph

Maintains the structure and dependency state for incremental recomputation. `InvalidationGraph<S, L, D, V>` uses caller-defined scope keys, leaf keys, dependency keys and scope drivers.

During a pass, record scopes and leaves in structural order. Use `record_restartable_occurrence` for scopes with a retained driver and `record_cached_occurrence` for scopes evaluated by their callers. Opening a scope associates reads with it. Invalidating a cached scope marks the enclosing cached scopes and the nearest restartable scope dirty. The graph exposes the next pending restartable scope and its driver.

`cache_status` distinguishes a valid cache, an invalid cache and a dirty restartable descendant. Run that descendant and query the status again before reusing the enclosing result. Use `finalize_pending_removals` to retire occurrences after reconciliation.

[Graph API](src/graph.rs) · [Concrete adapter](../recomposer/README.md)
