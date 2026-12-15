# okinawa-provider-dsl

Registers the standard `Providers` context key as a shared reference to `ProviderMap`. The `provide` block derives a map with one or more bindings for nested calls.

```rust
provide {
    Locale: "en",
    TextSize: 16,
} {
    call(Composable) toolbar()
}
```

Each expression is evaluated once per execution, in order, against the surrounding context. The block reuses its child map while the parent map and the supplied values compare equal. Pass an existing state handle as a value to let readers react to its updates.

- Enable `compiler` and register `provide` with `compiler::install(&mut engine, facade, runtime)`. The facade exports the `Providers` and `Slots` companions.
- Enable `support` for the generated code. Pass the path to the support crate as `runtime`, for example `::okinawa_dsl::__provider_dsl`.
- Import `Providers` from the dialect facade. Inside a block with this key, `#Providers.binding::<K>()` reads a binding. Use `with_context { Providers: &child } { ... }` when you already have a map to pass to nested calls.

[Provider map semantics](../provider/README.md) · [Registration](src/compiler.rs) · [Passing context](https://github.com/rclongloaf/otaru/blob/main/crates/context-dsl/README.md#context-and-calls)
