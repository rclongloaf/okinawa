# okinawa-lifecycle

Defines lifecycle observers and explicit occurrence reporting. Keep the same `LifecycleObserverHolder` across passes to identify one observer.

- Implement `LifecycleObserver` with the callbacks your resource needs. `on_activated` starts it, `on_deactivated` stops it, and `on_activation_cancelled` handles a pending activation retired before dispatch.
- Report a holder through `occur_with_listener` each time the owner reaches it. An occurrence listener records the holder for the lifecycle coordinator.
- The coordinator calls the corresponding `dispatch_*` functions after reconciliation. A holder can remain allocated across several activations.

[Observer contract](src/lib.rs) · [TLS helpers](../lifecycle-tls/README.md) · [Coordinator integration](../recomposer/README.md)
