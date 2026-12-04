# okinawa-provider

A persistent map from typed provider keys to values. Define a `ProviderKey` with the Rust type of its value. Derive a snapshot for a child computation with `with_binding` or run a callback with that snapshot using `provide`.

```rust
use okinawa_provider::{ProviderKey, ProviderMap};

struct Locale;
impl ProviderKey for Locale {
    type Value = &'static str;
}

let parent = ProviderMap::new().with_binding::<Locale>("en");
let child = parent.with_binding::<Locale>("fr");

assert_eq!(parent.binding::<Locale>(), "en");
assert_eq!(child.binding::<Locale>(), "fr");
```

`binding` returns a clone of the value and panics if the key is missing. Snapshot equality compares shared root identity. Keep that identity by cloning and updating an existing map. Applying an equivalent binding to a snapshot preserves its identity.

[Provider API](src/map.rs) · [DSL context key](../provider-dsl/README.md) · [Local observable bindings](../rc-state-provider/README.md) · [Shared observable bindings](../arc-state-provider/README.md)
