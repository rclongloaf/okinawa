# okinawa-rc-state-tls-relay

Defines the TLS key contract for RcState event relays. A channel implements `RcStateRelayChannel` and selects a key that borrows `dyn RcStateSubscriptions<Channel>`. Callers subscribe through that key and keep the returned `Box<dyn Subscription>` guard.

Each relay implementation supplies a guard that implements `Subscription` and releases the registration when dropped.

`RelayChain` composes scoped installations through `then` and `run`.

[API and examples](src/lib.rs) · [SlotMap relay implementation](../rc-state-tls-relay-slotmap/README.md) · [Default channel](../rc-state-tls-default/README.md)
