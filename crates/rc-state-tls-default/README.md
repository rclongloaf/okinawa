# okinawa-rc-state-tls-default

Exports `DefaultChannel`, a ready-to-use TLS observation channel for RcState. Use the same channel in `ScopedRcState<T, DefaultChannel>`, your event relay and your recomposer. `DefaultRelayKey` exposes subscriptions through `RcStateSubscriptions<DefaultChannel>`.

[Relay API](../rc-state-tls-relay/README.md) · [Recomposer setup](../rc-recomposer/README.md)
