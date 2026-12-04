# okinawa-rc-recomposer

`RcRecomposer<K>` runs a composition using the RcState channel `K`. Its `recompose()` drains pending work. Calling `recompose()` recursively on the same recomposer panics. Dropping the recomposer retires the composition and runs its final lifecycle callbacks.

During a composition pass, a temporary TLS listener processes events and forwards them through the current listener stack. The recomposer's standing listener skips those events while the pass is active.

## Start with an event relay

Install a relay once around the block where you run and update your compositions. `SubscribedRcRecomposer::start_subscribed` returns the wrapper and the first composition result. The wrapper owns the relay subscription and releases it before the composition runs its final lifecycle callbacks. Drop the wrapper before the relay's block returns.

Start, recompose, and drop a subscribed recomposer outside the relay's subscriber callbacks. Its subscription stays registered throughout recomposition.

```rust
use okinawa_rc_recomposer::SubscribedRcRecomposer;
use okinawa_rc_state_tls_relay_slotmap::RcStateEventRelay;
use okinawa_rc_state_tls::ScopedRcState;
use okinawa_rc_state_tls_default::DefaultChannel;

let source = ScopedRcState::<_, DefaultChannel>::new(20);
let relay = RcStateEventRelay::<DefaultChannel>::new();

relay.with_installed(|| {
    let input = source.clone();
    let (recomposer, result) = SubscribedRcRecomposer::<DefaultChannel>::start_subscribed(
        move || input.get() * 2,
    );

    assert_eq!(result, 40);
    source.set(21);
    recomposer.recompose();
});
```

## Start with a scoped observation block

Pass the composition and the block that observes state changes to `start_with_observation`. The block receives a reference to the running recomposer and owns the initial output. Its subscription-free observation ends on exit.

```rust
use okinawa_rc_recomposer::RcRecomposer;

let input = source.clone();
RcRecomposer::<DefaultChannel>::start_with_observation(
    move || input.get() * 2,
    |recomposer, result| {
        assert_eq!(result, 42);
        source.set(22);
        recomposer.recompose();
    },
);
```

Both startup methods accept a `FnMut() -> T`. To use lifecycle-tracked slots, capture a `TrackedSlotGroup` and call `group.enter(|slots| ...)` inside the closure with `TrackedSlotGroupExt` in scope. The composition can return `()` when its work is expressed through lifecycle callbacks. Changes made by those callbacks are processed on the next call to `recompose()`.

## Read the latest composition result

`ResultRecomposer` tracks the latest value returned by the root composition. Its `recompose()` returns the current value after processing any queued work.

```rust
use okinawa_rc_recomposer::ResultRecomposer;
use okinawa_rc_state_tls::ScopedRcState;
use okinawa_rc_state_tls_default::DefaultChannel;

let source = ScopedRcState::<_, DefaultChannel>::new(20);
let input = source.clone();
ResultRecomposer::<DefaultChannel, _>::start_with_observation(
    move || input.get() * 2,
    |recomposer| {
        assert_eq!(recomposer.recompose(), 40);
        source.set(21);
        assert_eq!(recomposer.recompose(), 42);
    },
);
```

For relay startup, `start_subscribed` returns the wrapper and the first composition result. Create and use the wrapper inside the installed relay's block.

```rust
relay.with_installed(|| {
    let input = source.clone();
    let (recomposer, result) = ResultRecomposer::<DefaultChannel, _>::start_subscribed(
        move || input.get() * 2,
    );
    assert_eq!(result, 42);
    source.set(22);
    assert_eq!(recomposer.recompose(), 44);
});
```

Use `with_result_state` when you need the `ScopedRcState` handle directly.

## Observe several compositions in one block

Use `then` to append compositions to a chain and `run` to start them in order. Each composition can use a different channel and return a different type. A step created with `observe` supplies a `(recomposer, result)` pair. A step created with `observe_with_result` supplies a `ResultRecomposer`.

```rust
use okinawa_rc_recomposer::{ObservationChain, observe, observe_with_result};

observe_with_result::<DefaultChannel, _>(run_ui)
    .then(observe_with_result::<DataChannel, _>(run_data))
    .then(observe::<LogChannel, _>(run_log))
    .run(|((ui, data), (log, _))| {
        let view = ui.recompose();
        let data = data.recompose();
        log.recompose();
    });
```

Observations for the same channel forward events from the inner listener to the outer listener. The scopes end in reverse order, including during unwinding.

[Runnable overview](../examples/src/bin/overview.rs) · [Event relay](../rc-state-tls-relay-slotmap/README.md)
