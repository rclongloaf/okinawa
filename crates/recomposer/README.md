# okinawa-recomposer

A recomposer that connects scope and lifecycle listeners to the invalidation graph. `Recomposer<D>` accepts integration-defined dependency keys via `DependencyEvent::{Read, Write, Changed}`. An application-specific adapter decides how to produce and deliver these events.

- `run_initial` opens the first pass. Its callback must call one root restartable scope. Later passes require the root's output to compare equal to the initial value. A root that publishes results through a separate channel can return `()`.
- `recompose` runs queued restartable scopes and dispatches lifecycle events after a successful pass. Each cached scope runs when its enclosing calculation calls it and its cache needs to be refreshed.
- `dispose` retires the graph and dispatches final lifecycle callbacks.

Writes made by a lifecycle callback stay pending for the next drain. A panic during a calculation or lifecycle callback poisons the recomposer. The optional `profiling` feature emits `tracing` spans for pending work and lifecycle dispatch.

[Recomposer implementation](src/recomposer.rs) · [Graph](../graph/README.md) · [Ready-to-use RcState adapter](../rc-recomposer/README.md)
