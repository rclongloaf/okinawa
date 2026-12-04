# okinawa-rc-state-tls-relay-slotmap

`RcStateEventRelay<K>` installs a TLS listener for channel `K` around a synchronous block. It stores subscriptions in a `DenseSlotMap` and forwards each event to its subscribers in unspecified order, then to the previous TLS listener. Dropping a subscription guard removes its listener.

Register listeners through the channel's relay key, which selects the innermost installed relay for that channel. `TlsKey::with` panics if the key is empty. `TlsKey::try_with` lets you handle a missing relay. Drop all subscriptions before returning from `with_installed`.

Adding or dropping a subscription during that relay's dispatch panics before changing the registry. If a caller catches the panic from dropping a guard, its subscription stays registered until the registry is dropped.

If a subscriber triggers another event through the same relay, the relay panics before starting the nested dispatch.

## Define a relay key for a channel

Implement `RcStateRelayChannel` to select the channel's relay key. The key borrows the channel's `RcStateSubscriptions` interface for the duration of a lookup.

```rust
use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls_relay::{RcStateRelayChannel, RcStateSubscriptions};
use okinawa_rc_state_tls::RcStateChannel;
use typed_tls::typed_tls;

typed_tls!(UiChannel: dyn RcStateListener);
typed_tls!(UiRelayKey: dyn RcStateSubscriptions<UiChannel>);

impl RcStateChannel for UiChannel {}
impl RcStateRelayChannel for UiChannel {
    type RelayKey = UiRelayKey;
}
```

With `TlsKey` in scope, use `UiRelayKey::with(|relay| relay.subscribe(listener))` to obtain a subscription guard.

[DefaultChannel](../rc-state-tls-default/README.md) already supplies both keys.

## Install several relays

Import `RelayChain` and append relays with `then`. Calling `run` installs the relays from left to right around one block.

```rust
use okinawa_rc_state_tls_relay::RelayChain;

ui_relay
    .then(&data_relay)
    .then(&log_relay)
    .run(run_app);
```

The installations unwind in reverse order. Events for a shared channel reach the inner relay first and then continue to the previous listener.

[Relay API](../rc-state-tls-relay/README.md) · [Recomposer setup](../rc-recomposer/README.md)
