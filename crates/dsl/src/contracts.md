Automatic keys reject external captures absent from the macro's lexical context:

```compile_fail,E0308
use okinawa_dsl::{ProviderMap, SlotGroupSession, compose};
fn omitted(value: u32, providers: &ProviderMap, slots: &mut SlotGroupSession) -> std::rc::Rc<dyn Fn() -> u32> {
    compose!(context { Providers: providers, Slots: slots }, {
        remember all { std::rc::Rc::new(move || value) }
    })
}
```

The key policy must be explicit:

```compile_fail
use okinawa_dsl::composable;
#[composable]
fn unspecified(value: u32) -> std::rc::Rc<u32> {
    compose! { remember { std::rc::Rc::new(value) } }
}
```

Explicit scope inputs also reject hidden captures:

```compile_fail,E0308
use okinawa_dsl::composable;
#[composable]
fn omitted(value: u32) -> u32 {
    compose! { scope () { value } }
}
```

A borrowed value cannot escape into the retained scope input:

```compile_fail,E0521
use okinawa_dsl::composable;
#[composable]
fn borrowed(value: &str) -> usize {
    compose! { scope { value.len() } }
}
```

Unknown macros require an explicit capture/input form:

```compile_fail
use okinawa_dsl::composable;
#[composable]
fn opaque(value: u32) -> String {
    compose! { scope { format!("{value}") } }
}
```

A `compose!` block can use the DSL in its branches. An inner `compose!` is a compile error.

```compile_fail
use okinawa_dsl::composable;
#[composable(context(SlotsOnly))]
fn nested(enabled: bool) -> u32 {
    compose! {
        if enabled {
            compose! { remember [] { 1_u32 } }
        } else {
            compose! { remember [] { 2_u32 } }
        }
    }
}
```

A standalone DSL block follows the same rule.

```compile_fail
use okinawa_dsl::compose;
let _ = compose!(context {}, { ::okinawa_dsl::compose! { 42 } });
```

Automatic inputs cannot silently redirect mutations to cloned locals:

```compile_fail
use okinawa_dsl::composable;
#[composable]
fn mutation(mut value: u32) {
    compose! { scope { value += 1; } }
}
```

Unkeyed composition loops are rejected:

```compile_fail
use okinawa_dsl::composable;
#[composable]
fn unkeyed(values: Vec<u32>) {
    compose! {
        for value in values {
            let _ = remember [] { std::rc::Rc::new(value) };
        }
    }
}
```

Control transfers across generated callbacks are rejected:

```compile_fail
use okinawa_dsl::composable;
#[composable]
fn early() -> u32 {
    compose! { scope { return 1; } }
}
```

A recomposition boundary requires the Slots context key:

```compile_fail
use okinawa_dsl::compose;
fn missing_slots() {
    compose!(context {}, { scope { 1 } });
}
```

Lazy constructors cannot allocate positional composition slots:

```compile_fail
use okinawa_dsl::{SlotGroupSession, compose};
fn nested_slot(slots: &mut SlotGroupSession) {
    compose!(context { Slots: slots }, {
        lifecycle [] { #Slots.remember(|| ()) };
    });
}
```

Discarding a node handle triggers `unused_must_use`:

```compile_fail
#![deny(unused_must_use)]
use okinawa_dsl::composable;
use okinawa_node_tls::ScopedNode;
use okinawa_rc_state_tls::RcStateChannel;

#[composable]
fn leaf<K: RcStateChannel>() -> ScopedNode<u32, K> {
    compose! { node_value { Some(1) } }
}

#[composable]
fn discarded<K: RcStateChannel>() {
    compose! {
        call leaf::<K>();
    }
}
```

An ordinary loop needs a key when its body calls a composable using the
current slot session:

```compile_fail
use okinawa_dsl::composable;

#[composable(context(SlotsOnly))]
fn item() {
    compose! {
        remember [] {};
    }
}

#[composable(context(SlotsOnly))]
fn missing_loop_key() {
    compose! {
        for _ in [()] {
            call item();
        }
    }
}
```
