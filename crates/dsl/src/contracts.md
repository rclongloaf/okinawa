Automatic keys reject external captures absent from the macro's lexical context:

```compile_fail,E0308
use okinawa_dsl::{ProviderMap, Providers, SlotGroupSession, Slots, compose};
fn omitted(value: u32, providers: &ProviderMap, slots: &mut SlotGroupSession) -> std::rc::Rc<dyn Fn() -> u32> {
    compose!(context { Providers: providers, Slots: slots }, {
        remember all { std::rc::Rc::new(move || value) }
    })
}
```

The key policy must be explicit:

```compile_fail
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
fn unspecified(value: u32) -> std::rc::Rc<u32> {
    compose! { remember { std::rc::Rc::new(value) } }
}
```

Explicit scope inputs also reject hidden captures:

```compile_fail,E0308
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
fn omitted(value: u32) -> u32 {
    compose! { restartable () { value } }
}
```

A borrowed value cannot escape into the retained scope input:

```compile_fail,E0521
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
fn borrowed(value: &str) -> usize {
    compose! { restartable { value.len() } }
}
```

Unknown macros require an explicit capture/input form:

```compile_fail
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
fn opaque(value: u32) -> String {
    compose! { restartable { format!("{value}") } }
}
```

A nested `compose!` block expands on its own and inherits the context and visible Rust locals at its call site.

```
use okinawa_dsl::{SlotGroup, Slots, compose};
use otaru::prelude::context::context;
#[context(Slots)]
fn nested(value: u32) -> u32 {
    compose! {
        let next = value + 1;
        compose! { remember all { next } }
    }
}

let group = SlotGroup::new();
assert_eq!(group.enter(|slots| nested(1, slots)), 2);
assert_eq!(group.enter(|slots| nested(2, slots)), 3);
assert_eq!(compose!(context {}, { ::okinawa_dsl::compose! { 42 } }), 42);
```

Automatic inputs cannot silently redirect mutations to cloned locals:

```compile_fail
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
fn mutation(mut value: u32) {
    compose! { restartable { value += 1; } }
}
```

Unkeyed composition loops are rejected:

```compile_fail
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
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
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
#[context(Composable)]
fn early() -> u32 {
    compose! { restartable { return 1; } }
}
```

A recomposition boundary requires the Slots context key:

```compile_fail
use okinawa_dsl::compose;
fn missing_slots() {
    compose!(context {}, { restartable { 1 } });
}
```

Lazy constructors cannot allocate positional composition slots:

```compile_fail
use okinawa_dsl::{SlotGroupSession, Slots, compose};
fn nested_slot(slots: &mut SlotGroupSession) {
    compose!(context { Slots: slots }, {
        lifecycle [] { #Slots.remember(|| ()) };
    });
}
```

Discarding a node handle triggers `unused_must_use`:

```compile_fail
#![deny(unused_must_use)]
use okinawa_dsl::{Composable, compose};
use otaru::prelude::context::context;
use okinawa_node_tls::ScopedNode;
use okinawa_rc_state_tls::RcStateChannel;

#[context(Composable)]
fn leaf<K: RcStateChannel>() -> ScopedNode<u32, K> {
    compose! { node_value { Some(1) } }
}

#[context(Composable)]
fn discarded<K: RcStateChannel>() {
    compose! {
        call(Composable) leaf::<K>();
    }
}
```

An ordinary loop needs a key when its body calls a composable using the
current slot session:

```compile_fail
use okinawa_dsl::{Slots, compose};
use otaru::prelude::context::context;

#[context(Slots)]
fn item() {
    compose! {
        remember [] {};
    }
}

#[context(Slots)]
fn missing_loop_key() {
    compose! {
        for _ in [()] {
            call(Slots) item();
        }
    }
}
```
