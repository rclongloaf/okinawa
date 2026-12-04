# okinawa-provider-dsl

Registers the standard `Providers` context key as a shared reference to `ProviderMap`. The `provide` block derives a map with one or more bindings for nested calls.

```rust
provide {
    Locale: "en",
    TextSize: 16,
} {
    call toolbar()
}
```

Each expression is evaluated once per execution, in order, against the surrounding context. The block reuses its child map while the parent map and the supplied values compare equal. Pass an existing state handle as a value to let readers react to its updates.

- Enable `compiler` and call `compiler::register_key` before registering schemas that include `Providers`.
- Call `compiler::install` to register `provide`. It uses both `Providers` and `Slots`.
- Enable `support` to expose the map type and the lookup and snapshot helpers used by the generated code.
- Inside a block with this key, `#Providers.binding::<K>()` reads a binding. Use `with_context { Providers: &child } { ... }` when you already have a map to pass to nested calls.

[Provider map semantics](../provider/README.md) · [Registration](src/compiler.rs) · [Passing context](https://github.com/rclongloaf/otaru/blob/v0.2.0/crates/context/README.md#context-and-calls)
