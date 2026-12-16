# Okinawa

[English](#user-content-readme-en) · [Русский](#user-content-readme-ru)

<details name="okinawa-readme-language" lang="en" open>
<summary>English</summary>

<a id="readme-en"></a>

Okinawa is a general-purpose library for declarative programming in Rust. You describe how to get the result you want, and Okinawa works out what to update when the data changes. Use it to build user interfaces, compose 3D scenes, manage async tasks, or put together data processing pipelines.

Add Okinawa for composition and Otaru for the Rust context attribute. Okinawa requires Rust 1.95 or newer.

```toml
[dependencies]
okinawa = { git = "https://github.com/rclongloaf/okinawa" }
otaru = { version = "0.7", default-features = false, features = ["support"] }
```

The Okinawa prelude includes `compose!`, state and recomposition types, and `Composable`, the context set with `Providers` and `Slots`.

```rust
use okinawa::prelude::*;
use otaru::prelude::context::context;

#[context(Composable)]
fn sum_lists(a: ScopedRcState<Vec<u32>, DefaultChannel>, b: ScopedRcState<Vec<u32>, DefaultChannel>) -> u32 {
    compose! {
        let sum_a = restartable { a.get().into_iter().sum::<u32>() };
        let sum_b = restartable { b.get().into_iter().sum::<u32>() };
        sum_a + sum_b
    }
}
```

Each `restartable` caches its list's sum and recalculates it when that list changes. The enclosing scope reruns only when one of the sums changes. If you change a number in `a`, the enclosing scope adds the new sum of `a` to the cached sum of `b`. Reordering the elements of `a` gives the same sum, so the enclosing scope doesn't rerun.

## Starting the recomposer

`#[context(Composable)]` appends a `&ProviderMap` and a `&mut SlotGroupSession` to the function’s parameters.

```rust
#[context(Composable)]
fn root_composition(count: &ScopedRcState<u32, DefaultChannel>) -> u32 {
    compose! { count.get() * 2 }
}
```

`ResultRecomposer` runs the composition at startup. Call `recompose()` to process pending changes and get the current result.

### With an event relay

Use a relay when several recomposers on the same channel need independent lifetimes. One relay per channel is enough for the lifetime of the application on that thread. Install it around the application loop with `with_installed`. Each `start_subscribed` subscribes its own recomposer, and dropping that recomposer removes its subscription. Drop all subscribers before the relay's block ends.

```rust
let relay = RcStateEventRelay::<DefaultChannel>::new();
relay.with_installed(|| {
    let count = ScopedRcState::<_, DefaultChannel>::new(20);
    let input = count.clone();
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();

    let (recomposer, result) =
        ResultRecomposer::<DefaultChannel, _>::start_subscribed(move || {
            root_slots.enter(|slots: &mut SlotGroupSession| {
                root_composition(&input, &providers, slots)
            })
        });
    assert_eq!(result, 40);

    count.set(21);
    assert_eq!(recomposer.recompose(), 42);
});
```

### Direct TLS observation

Use `start_with_observation` when the composition's lifetime fits inside one block. It installs a TLS listener for the channel without using a relay. Change the state and call `recompose()` inside the observation block. The composition ends when the block returns.

```rust
let count = ScopedRcState::<_, DefaultChannel>::new(20);
let input = count.clone();
let providers = ProviderMap::new();
let root_slots = TrackedSlotGroup::new();

ResultRecomposer::<DefaultChannel, _>::start_with_observation(
    move || {
        root_slots.enter(|slots: &mut SlotGroupSession| {
            root_composition(&input, &providers, slots)
        })
    },
    |recomposer| {
        assert_eq!(recomposer.recompose(), 40);

        count.set(21);
        assert_eq!(recomposer.recompose(), 42);
    },
);
```

Slots memoize values across recompositions. Providers let you inject dependencies into nested compositions. Both are covered in more detail below.

```sh
cargo run -p okinawa-examples
```

[Event relay](crates/rc-state-tls-relay-slotmap/README.md) · [RcRecomposer setup](crates/rc-recomposer/README.md) · [Runnable overview](crates/examples/src/bin/overview.rs)

## Caching with `remember`

`remember` computes a value and stores it in a slot. Later recompositions reuse the value as long as that part of the composition is present and its keys stay the same.

```rust
#[context(Composable)]
fn counter_button() -> Button {
    compose! {
        let count = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_u32) };
        Button::new(count.get().to_string(), move || {
            count.set(count.get() + 1);
        })
    }
}
```

`Button::new` here takes a label and a click handler. `remember []` creates the counter on the first run. The handler increments that same counter, and each recomposition reads it to update the label from `0` to `1`, then to `2`.

Keys tell `remember` which changes require it to run the block again.

- `remember []` keeps one value for as long as that part of the composition exists. This keeps the counter state alive across clicks.
- `remember [width, height]` recomputes when either dimension changes. Use this for a value that depends on both dimensions.
- `remember all` picks keys from the variables the block captures and the context values it reads.

In a function with `#[context]`, capture analysis sees parameters and preceding `let` bindings that are visible where you call `compose!`. You can also supply these names explicitly from ordinary Rust. [Standalone blocks and local names](crates/dsl/README.md#functions-and-blocks)

## State and observation channels

`ScopedRcState<T, K>` holds a value that can change over time. Cloning the handle gives you access to the same value. In the button above, the composition reads the counter and the click handler updates it.

`K` is the channel type. It tells `get()` and `set()` which listener to use from thread-local storage (TLS). Use the same channel for the state and the recomposer that observes it, and for the relay if you install one. `DefaultChannel` is ready to use. Separate channels let you route events to different listeners on the same thread.

Consider separate channels for input, internal, and result state, especially when different recomposers observe them. From a composition's point of view, each group has a role.

- **Input state** is read-only. The composition reads values supplied from outside.
- **Internal state** is read and written by the composition.
- **Result state** is write-only for the composition that produces it. Other compositions or application code read the result.

For example, a data-processing composition can write its result to a state on the UI channel. When the result changes, the UI recomposer queues the scopes that read it.

- `get()` returns a clone of the value and sends `Read`. If a scope is running, the recomposer records that the scope depends on this state.
- `set(value)` sends `Write` before comparing values. This lets the recomposer reject a write that conflicts with a read in the current recomposition pass.
- When the new value differs, `set(value)` stores it and sends `Changed`. The recomposer queues the scopes that depend on this state. Setting an equal value emits only `Write` and queues no work. Call `recompose()` to process the queue.

Reads and writes deliver events synchronously to the listener installed for their channel. An installed relay forwards events to its subscribers. `start_with_observation` installs a listener directly for the duration of its block. During a pass the recomposer installs a temporary listener that handles events and forwards them to the previous listener on the same channel.

[State events](crates/rc-state/README.md) · [Custom channels](crates/rc-state-tls/README.md)

## Branch-local slots in `if` and `match`

`remember` uses positional memoization. It finds a saved value by the call's position within a slot group. Its keys determine when to recompute the value at that position.

Branches and loops that use slots need nested groups. A branching expression with slots and a keyed loop each take one slot in the enclosing group, so switching branches or changing a list's length keeps later calls in the same positions. Okinawa creates a nested group for the selected branch of an `if` or `match` automatically.

```rust
enum LabelCase {
    Uppercase,
    Lowercase,
}

#[context(Composable)]
fn panel_label(visible: bool, name: String, case: LabelCase) -> Option<Rc<String>> {
    compose! {
        if visible {
            let label = match case {
                LabelCase::Uppercase => remember [name] { Rc::new(name.to_uppercase()) },
                LabelCase::Lowercase => remember [name] { Rc::new(name.to_lowercase()) },
            };
            Some(label)
        } else {
            None
        }
    }
}
```

With the same name `Tea`, switching from `Uppercase` to `Lowercase` computes `tea` in a fresh slot group. Switching back computes `TEA` again, since leaving a branch discards its slots.

## Keyed slots for list items

Put slot operations inside a `key(item.id) { ... }` block in the loop. Each key gets its own slots, and keys must be unique across the entire pass of that loop. Within the block, `remember [name]` caches the label until the name changes.

```rust
#[context(Composable)]
fn row_label(name: String) -> Rc<String> {
    compose! {
        remember [name] { Rc::new(name.to_uppercase()) }
    }
}

#[context(Composable)]
fn rows(items: &[Item]) -> Vec<Rc<String>> {
    compose! {
        let mut result = Vec::new();
        for item in items {
            key(item.id) {
                result.push(call(Composable) row_label(item.name.clone()));
            }
        }
        result
    }
}
```

Swap two items and both keep their labels. Rename one and only that row gets a new label.

Inside `compose!`, `call` forwards the context a `#[context]` function requires. Here, `row_label` receives the current providers and the slots for that row.

## Resetting a slot group with `reset`

`reset(key) { ... }` gives a block its own slot group. The block reuses that group while the key stays the same. When the key changes, the block gets a fresh group and initializes its remembered values again.

```rust
#[context(Composable)]
fn document_editor(document_id: u32, text: String) -> Editor {
    compose! {
        let show_line_numbers = remember [] { ScopedRcState::<_, DefaultChannel>::new(true) };
        reset(document_id) {
            let draft = remember [] { ScopedRcState::<_, DefaultChannel>::new(text) };
            let cursor = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_usize) };
            Editor::new(draft, cursor, show_line_numbers)
        }
    }
}
```

Editing the same document keeps its draft and cursor. Opening another document initializes both from scratch. Returning to the first document also starts with a fresh draft and cursor. The line-number setting lives outside the block and survives document switches.

## Isolating recomposition with `restartable`

A call to a `#[context]` function runs in the current scope by default. Wrap the call in `restartable { ... }` to let it recompose independently.

A scope remembers its inputs and the result of its last run. If its inputs stay the same and no dependency change requires recomposition, the scope returns its last result.

```rust
#[context(Composable)]
fn counter_pair() -> (Button, Button) {
    compose! {
        let left = restartable { call(Composable) counter_button() };
        let right = restartable { call(Composable) counter_button() };
        (left, right)
    }
}
```

The two buttons have separate counters. Clicking the left button schedules its scope. On `recompose()`, the enclosing scope gets the updated left button and reuses the cached right button.

The recomposer looks for pending work from the root and visits sibling branches in call order.

- If only a child scope needs to run, it runs first. A changed result schedules its parent. An equal result ends propagation there.
- If both the parent and child need to run, the parent starts first. It recalculates the child when it calls it and gets the result in that same run.

If both buttons are clicked before `recompose()`, the left scope runs first. Its new result schedules the enclosing scope, which recalculates the right scope when it reaches that call.

### Reusing a calculation with `cached`

A `cached` block can run only when its enclosing scope calls it. A `restartable` block can recompose independently. When its inputs and dependencies are unchanged, `cached` reuses its previous result and slots. When a state read inside `cached` changes, the recomposer schedules the nearest enclosing `restartable` scope. Each call to `cached` supplies a fresh `FnOnce` to run when the result needs to be recalculated.

```rust
use std::{cell::RefCell, rc::Rc};

#[context(Composable)]
fn affordable_count(budget: ScopedRcState<u32, DefaultChannel>) -> usize {
    compose! {
        let prices = cached {
            let prices = remember [] { Rc::new(RefCell::new(Vec::new())) };
            let budget = budget.get();
            {
                let mut entries = prices.borrow_mut();
                entries.clear();
                entries.extend([100, 200, 300].into_iter().filter(|&price| price <= budget));
            }
            prices
        };
        prices.borrow().len()
    }
}
```

`remember []` creates the list once. Each run uses `Vec::clear()` to keep the allocated capacity, refills the list, and returns an `Rc` to it. Raising the budget from `200` to `300` schedules the enclosing scope, which reads the new length, `3`.

If you replace `cached` with `restartable` here, the inner block updates the list independently. Its previous and current results both point to the same list, so they compare equal. Recomposition therefore stops at the inner block, and the enclosing scope's result comes from the previous pass's cache. The count is still `2`.

A changed result from a nested `restartable` invalidates the `cached` block and schedules the nearest enclosing `restartable`. Its recomposition reruns `cached` even if the block's inputs are unchanged. If the enclosing scope is already running, the recomposer checks pending nested scopes before returning the cached result. A changed result reruns `cached` during that same pass.

## Composing a node tree

`node` lets you build a tree as the result of a composition. In a UI tree, some nodes describe individual elements and others group child nodes. Each part of the tree can update independently as its data changes.

```rust
#[context(Composable)]
fn doubled(count: ScopedRcState<u32, DefaultChannel>) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node_value { Some(count.get() * 2) }
    }
}
```

`node_value` remembers a child scope in the current slots and keeps the node in that scope's slots. Each run stores the block's result in the same node. `Some(value)` supplies a value and `None` makes the node empty.

`iter()` reads the state of each visited node and yields leaf values in child order. Use `iter().collect::<Vec<_>>()` to gather those values. Changes to the states read during iteration schedule the observing scope for recomposition.

```rust
#[context(Composable)]
fn collect_doubled(count: ScopedRcState<u32, DefaultChannel>) -> Vec<u32> {
    compose! {
        let output = call(Composable) doubled(count);
        restartable { output.iter().collect::<Vec<_>>() }
    }
}
```

Start `collect_doubled` as the root composition with `ResultRecomposer` and `count = 0`. Changing `count` updates the node and causes the scope that reads it to recompose.

```rust
assert_eq!(initial, [0]);

count.set(1);
assert_eq!(recomposer.recompose(), [2]);
```

Use `node` to group children and `emit` to add them. The iterator follows the child links in the order they were added.

```rust
#[context(Composable)]
fn counter_list(
    left: ScopedRcState<u32, DefaultChannel>,
    right: ScopedRcState<u32, DefaultChannel>,
) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node {
            emit node_value { Some(left.get()) };
            emit node_value { Some(right.get()) };
        }
    }
}
```

With counters at `1` and `10`, the collected values are `[1, 10]`. After recomposition with the second counter at `11`, they are `[1, 11]`.

Use `emit` when a separate function returns the child node. An `if` or `match` adds children from the branch that runs. A loop adds them in iteration order, and `key(id)` keeps each node associated with its item when the list is reordered.

```rust
#[context(Composable)]
fn item_node(label: &'static str) -> ScopedNode<&'static str, DefaultChannel> {
    compose! { node_value { Some(label) } }
}

#[context(Composable)]
fn item_nodes(
    items: ScopedRcState<Vec<(u32, &'static str)>, DefaultChannel>,
) -> ScopedNode<&'static str, DefaultChannel> {
    compose! {
        node {
            for (id, label) in items.get() {
                key(id) {
                    emit call(Composable) item_node(label);
                }
            }
        }
    }
}
```

For `[(1, "Tea"), (2, "Coffee")]`, the collected values are `["Tea", "Coffee"]`. After recomposition with `[(2, "Coffee"), (1, "Tea"), (3, "Water")]`, they are `["Coffee", "Tea", "Water"]`.

Wrap an entire branch or loop in a nested `node` when its list of children should recompose independently.

### Returning a result alongside a node

`node_with_result` groups children added through `emit` and returns the block's result alongside the group. The call `call(Composable) number_pair(3, 7)` returns a node that collects to `[3, 7]` and the maximum `7`.

```rust
#[context(Composable)]
fn number_pair(left: u32, right: u32) -> (ScopedNode<u32, DefaultChannel>, u32) {
    compose! {
        node_with_result {
            emit node_value { Some(left) };
            emit node_value { Some(right) };
            left.max(right)
        }
    }
}
```

`node_value_with_result` takes `(Option<T>, R)` from its block. Here `emit` adds the leaf and returns whether parsing succeeded. The group collects to `[42]` for `"42"` and to `[0]` for `"abc"`.

```rust
#[context(Composable)]
fn number_or_zero(text: &'static str) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node {
            let parsed = emit node_value_with_result {
                let value = text.parse::<u32>().ok();
                (value, value.is_some())
            };
            if !parsed {
                emit node_value { Some(0) };
            }
        }
    }
}
```

### Mapping and composing tree leaves

Use `ReactiveTreeNodeExt` from the prelude to run a composition for each leaf of an existing tree. `map_leaves` publishes the mapped values in a new tree. `compose_leaves` runs a closure for each leaf and returns `()`.

Call either method with `call(Slots)`. The method takes its slots from the surrounding composition. A closure declared with `ctx(Slots)` receives the leaf’s own slots, so a `remember` inside it belongs to that leaf.

```rust
use okinawa::prelude::*;
use otaru::prelude::context::context;

type NumberNode = ScopedNode<u32, DefaultChannel>;

#[context(Slots)]
fn scaled_total(source: &NumberNode, factor: u32) -> u32 {
    compose! {
        let mapped: NumberNode = call(Slots) source.map_leaves(
            factor,
            ctx(Slots) |value, factor| { value * factor },
        );
        restartable { mapped.iter().sum::<u32>() }
    }
}
```

The separate `restartable` scope reads the output states as `sum()` consumes `iter()`. Each leaf value goes directly into the sum, and changes to those states schedule the scope to run again. With source values `[7, 7]` and a factor of `2`, the total is `28`. Changing the first leaf to `8` gives `30`. Emptying that leaf gives `14`. Pass changing values such as `factor` through `input`, since each call site keeps its first closure while the root key stays the same.

In ordinary Rust, import `call!` and `ctx!` from `otaru::prelude::context` and write `call!(Slots, source.map_leaves(...))` and `ctx!(Slots, …)`. To use another tree format, implement `ReactiveTreeNode` for its input handles and `ReactiveTreeOutput` for its output handles. [Recomposition example](crates/okinawa/tests/tree.rs) · [Custom backend example](crates/tree-compose/tests/backend.rs)

## Resource lifecycles with `lifecycle`

`lifecycle` lets you react when a scope opens and closes. The recomposer calls lifecycle callbacks after a successful composition or recomposition. It calls `on_activated` in the order of the `lifecycle` calls and `on_deactivated` in reverse order.

Changing the key creates a new lifecycle instance. The recomposer deactivates the previous instance before activating the new one.

### Side effects after an update

```rust
struct PageVisit(String);

impl LifecycleObserver for PageVisit {
    fn on_activated(&mut self) {
        println!("{}", self.0);
    }
}

#[context(Composable)]
fn page_visit(page: ScopedRcState<String, DefaultChannel>) {
    compose! {
        let page = page.get();
        lifecycle [page] {
            let message = "Opened ".to_owned() + &page;
            PageVisit(message)
        };
    }
}
```

`lifecycle [page]` records a visit when the page first appears and creates a new visit when the page changes. Switching from `Home` to `Settings` prints `Opened Home` and `Opened Settings`.

### Subscriptions scoped to a branch

Suppose a panel listens to a live feed while it's open. The `if` expresses that condition, and `lifecycle []` keeps one subscription while the branch exists.

```rust
#[context(Composable)]
fn subscription(enabled: ScopedRcState<bool, DefaultChannel>, feed: Feed) -> Option<u32> {
    compose! {
        let count = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_u32) };
        if enabled.get() {
            lifecycle [] {
                Subscription::new(feed.clone(), count.clone())
            };
            Some(count.get())
        } else {
            None
        }
    }
}

struct Subscription {
    feed: Feed,
    count: ScopedRcState<u32, DefaultChannel>,
    guard: Option<FeedSubscription>,
}

impl Subscription {
    fn new(feed: Feed, count: ScopedRcState<u32, DefaultChannel>) -> Self {
        Self {
            feed,
            count,
            guard: None,
        }
    }
}

impl LifecycleObserver for Subscription {
    fn on_activated(&mut self) {
        let count = self.count.clone();
        self.guard = Some(self.feed.subscribe(move |_| {
            count.set(count.get() + 1);
        }));
    }

    fn on_deactivated(&mut self) {
        drop(self.guard.take());
    }
}
```

The panel reads and displays the count while it is open. Each event increments the counter and makes the composition update the displayed count. Closing the panel drops the subscription in `on_deactivated`. The counter lives in `remember []` before the branch, so the panel shows its previous count when reopened.

### Scoped async tasks

`lifecycle` starts loading a preview when an item is selected.

```rust
#[context(Composable)]
fn preview(selected: ScopedRcState<u32, DefaultChannel>) -> Option<String> {
    compose! {
        let id = selected.get();
        let loaded = remember [id] { ScopedRcState::<_, DefaultChannel>::new(None) };
        match loaded.get() {
            Some(preview) => Some(preview),
            None => {
                lifecycle [id] {
                    PreviewTask::new(id, loaded.clone())
                };
                None
            }
        }
    }
}
```

`remember [id]` creates a fresh, empty state when the selection changes. While the state is `None`, the loading branch runs the task through `lifecycle [id]`. After `await`, the task writes `Some(preview)`, and the next recomposition switches to the display branch.

If the selection changes during loading, `on_deactivated` cancels the previous task and the new lifecycle starts loading the selected item. The application calls `LocalSet::enter()` before running the composition. `spawn_local` finds the current task set and runs tasks that capture `Rc` on the same thread.

```rust
struct PreviewTask {
    id: u32,
    loaded: ScopedRcState<Option<String>, DefaultChannel>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl PreviewTask {
    fn new(id: u32, loaded: ScopedRcState<Option<String>, DefaultChannel>) -> Self {
        Self {
            id,
            loaded,
            task: None,
        }
    }
}

impl LifecycleObserver for PreviewTask {
    fn on_activated(&mut self) {
        let id = self.id;
        let loaded = self.loaded.clone();
        self.task = Some(tokio::task::spawn_local(async move {
            let preview = load_preview(id).await;
            loaded.set(Some(preview));
        }));
    }

    fn on_deactivated(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}
```

The runnable program keeps the relay installed while Tokio runs the tasks. It displays `Preview 2` after loading, switches to item `3`, then returns to item `2` before item `3` finishes loading.

## Appending arguments with `with`

In `compose!`, put `with` and an expression after a call to append its value as the last argument. A block after `with` is evaluated before the call. Use `with || { ... }` to pass a closure.

```rust
fn show_when(visible: bool, content: impl FnOnce() -> String) -> Option<String> {
    visible.then(content)
}

#[context(Composable)]
fn status_label(online: bool) -> Option<String> {
    compose! {
        show_when(online) with || { "Online".to_owned() }
    }
}
```

This call is equivalent to `show_when(online, || "Online".to_owned())`. Use `with |value| { ... }` to give the closure a parameter. Successive `with` clauses append arguments in source order.

## Sharing values through providers

Use providers to pass your own values as context to nested compositions.

### Providing a value

```rust
use okinawa::Providers;

struct ToolbarTitle;

impl ProviderKey for ToolbarTitle {
    type Value = &'static str;
}

struct TextSize;

impl ProviderKey for TextSize {
    type Value = u32;
}

#[context(Composable)]
fn toolbar() -> (&'static str, u32) {
    compose! {
        let title = #Providers.binding::<ToolbarTitle>();
        let size = #Providers.binding::<TextSize>();
        (title, size)
    }
}
```

`binding` returns a clone of the value stored under the requested key.

```rust
#[context(Composable)]
fn settings_toolbar(text_size: u32) -> (&'static str, u32) {
    compose! {
        provide {
            ToolbarTitle: "Settings",
            TextSize: text_size,
        } {
            call(Composable) toolbar()
        }
    }
}
```

`provide` applies both bindings in one child map and passes it to `toolbar` and its nested calls. It reuses that map while the parent map and both values stay the same.

When building the child map, `provide` compares the supplied values with the bindings in the parent map. If all the values match, it passes a clone of the parent map with the same root. A new key or a different value produces a new map.

The map is a context argument and is compared by identity among each scope's inputs. Every nested scope that receives the new provider map recomposes.

### State instead of a plain value

Wrap the provider value in a state and update it with `set()` to schedule recomposition only for scopes that read it.

```rust
use okinawa::Providers;

struct LiveTextSize;

impl ProviderKey for LiveTextSize {
    type Value = ScopedRcState<u32, DefaultChannel>;
}

#[context(Composable)]
fn text_size_label() -> String {
    compose! {
        let text_size = #Providers.binding::<LiveTextSize>();
        format!("Text size: {}", text_size.get())
    }
}

#[context(Composable)]
fn live_settings_toolbar() -> (ScopedNode<String, DefaultChannel>, Button) {
    compose! {
        let text_size = remember [] { ScopedRcState::<_, DefaultChannel>::new(16_u32) };
        let label = remember [] { ScopedNode::new_uninitialized() };
        provide { LiveTextSize: text_size.clone() } {
            restartable { label.set_value(call(Composable) text_size_label()) }
        };
        let button = Button::new("A+".to_owned(), move || {
            text_size.set(text_size.get() + 1);
        });
        (label, button)
    }
}
```

`remember []` creates the state inside the toolbar. The `A+` button updates it, and `text_size_label` reads it through the provider inside the child scope. Only that scope recomposes on a click. It publishes the new string to the same node and returns `()`, so recomposition stops there. After the first click, `label.iter().collect::<Vec<_>>()` gives `["Text size: 17"]`.

## Typed context for nested calls

List the keys the function receives in `#[context]`. Use `Slots` for operations such as `restartable` and `remember`, and `Providers` for the provider map. Here `greeting` reads the locale through `#Providers`. The `Locale` key defines the Rust type of its value, and `call(Providers) greeting()` forwards the caller's provider map.

```rust
use okinawa::Providers;

struct Locale;

impl ProviderKey for Locale {
    type Value = &'static str;
}

#[context(Providers)]
fn greeting() -> &'static str {
    compose! {
        match #Providers.binding::<Locale>() {
            "ru" => "Привет",
            _ => "Hello",
        }
    }
}
```

To use a different locale in one part of the program, derive a child map and apply it with `with_context`. `ctx_args!` adds `Providers` to the closure’s parameter type. The caller gives the closure the same schema with `ctx(Providers)`, and `call(Providers) body()` supplies the map active at that point.

```rust
use otaru::prelude::context::ctx_args;

#[context(Providers)]
fn with_locale(
    locale: &'static str,
    body: ctx_args!(Providers, impl FnOnce() -> &'static str),
) -> &'static str {
    compose! {
        let child = #Providers.with_binding::<Locale>(locale);
        with_context { Providers: &child } { call(Providers) body() }
    }
}

#[context(Providers)]
fn greetings() -> (&'static str, &'static str) {
    compose! {
        let inherited = call(Providers) greeting();
        let localized = call(Providers) with_locale("ru") with ctx(Providers) || { call(Providers) greeting() };
        (inherited, localized)
    }
}
```

With an English parent locale, the two greetings are `Hello` and `Привет`. The callback is the only place that runs with the new locale.

## Choosing between context and providers

- **A separate context argument** lets the engine or a plugin work independently of other DSL features, including providers. For example, `remember` uses `Slots` to memoize values.
- **Providers** fit application data and services that nested functions need, such as the interface language, a theme, or an API client.

A scope compares its saved context arguments individually. The provider map takes one identity check in constant time, regardless of how many values it holds.

## Syntax extensions with plugins

For a library built on Okinawa, choose the syntax and context that fit its domain. Extend the standard configuration with your own operations and typed context keys, or replace an operation's implementation. A procedural macro crate exports the resulting macros under names you choose. The standard dialect includes `#Key`, `with_context`, `call`, `ctx`, and `with`. Here `PlusOne` adds `plus_one { ... }` to `custom_dsl!`.

Enable Otaru’s `compiler` feature in the procedural macro crate.

```rust
use otaru::prelude::{Engine, context_dsl};

fn engine() -> syn::Result<Engine> {
    let mut engine = okinawa_dsl_standard::standard_for_caller()?;
    engine.register_prefix(PlusOne)?;
    Ok(engine)
}

context_dsl::declare_context_block_macro!(engine, custom_dsl);
```

```rust
fn next(value: u32) -> u32 {
    extension_macros::custom_dsl!(context {}, { plus_one { value } })
}
```

Calling `next(10)` returns `11`. [Plugin registration](crates/dsl/tests/fixtures/extensions/macros/src/lib.rs) · [Integration fixture](crates/dsl/tests/fixtures/extensions/src/lib.rs) · [Compiler API](https://github.com/rclongloaf/otaru/tree/main/crates/engine)

## Use individual components directly

With the ready-to-use recomposer, your application can process pending work after an event, once per frame, or after a batch of changes. For a deeper integration, use the dependency graph, observable state, and slots directly from Rust. You can also connect your own sources of reads and writes to the recomposer. [Standard DSL](crates/dsl/README.md) · [Ready-to-use recomposer](crates/rc-recomposer/README.md) · [Recomposer integration](crates/recomposer/README.md)

| Area | Crates |
| --- | --- |
| Application entry point | [okinawa](crates/okinawa/README.md) |
| Standard DSL | [dsl](crates/dsl/README.md), [dsl-standard](crates/dsl-standard/README.md), [dsl-macros](crates/dsl/macros/README.md) |
| DSL compiler and plugins | [otaru-engine](https://github.com/rclongloaf/otaru/tree/main/crates/engine), [otaru-protocol](https://github.com/rclongloaf/otaru/tree/main/crates/protocol), [otaru-closure](https://github.com/rclongloaf/otaru/tree/main/crates/closure), [otaru-context](https://github.com/rclongloaf/otaru/tree/main/crates/context), [provider-dsl](crates/provider-dsl/README.md), [scope-dsl](crates/scope-dsl/README.md), [node-dsl](crates/node-dsl/README.md), [slots-dsl](crates/slots-dsl/README.md) |
| Reactivity | [graph](crates/graph/README.md), [scope](crates/scope/README.md), [scope-tls](crates/scope-tls/README.md), [scope-slots-tls](crates/scope-slots-tls/README.md), [recomposer](crates/recomposer/README.md), [rc-recomposer](crates/rc-recomposer/README.md) |
| State | [rc-state](crates/rc-state/README.md), [rc-state-tls](crates/rc-state-tls/README.md), [rc-state-tls-default](crates/rc-state-tls-default/README.md), [rc-state-tls-relay](crates/rc-state-tls-relay/README.md), [rc-state-tls-relay-slotmap](crates/rc-state-tls-relay-slotmap/README.md), [arc-state](crates/arc-state/README.md), [arc-state-tls](crates/arc-state-tls/README.md) |
| Providers | [provider](crates/provider/README.md), [rc-state-provider](crates/rc-state-provider/README.md), [arc-state-provider](crates/arc-state-provider/README.md) |
| Slots and lifecycle | [slots](crates/slots/README.md), [lifecycle](crates/lifecycle/README.md), [lifecycle-tls](crates/lifecycle-tls/README.md), [tracked-slots](crates/tracked-slots/README.md), [tracked-slots-tls](crates/tracked-slots-tls/README.md) |
| Output | [node](crates/node/README.md), [node-tls](crates/node-tls/README.md) |
| Reactive tree traversal | [tree](crates/tree/src/lib.rs), [tree-compose](crates/tree-compose/src/lib.rs) |
| Runnable programs | [examples](crates/examples/README.md) |

</details>

<details name="okinawa-readme-language" lang="ru">
<summary>Русский</summary>

<a id="readme-ru"></a>

Okinawa — универсальная библиотека для декларативного программирования на Rust. Вы описываете, как получить нужный результат, а Okinawa определяет, что обновить при изменении данных. С её помощью можно строить пользовательские интерфейсы и 3D-сцены, управлять асинхронными задачами и выстраивать цепочки обработки данных.

Подключите Okinawa для композиции и Otaru для атрибута контекста в Rust. Okinawa требует Rust 1.95 или новее.

```toml
[dependencies]
okinawa = { git = "https://github.com/rclongloaf/okinawa" }
otaru = { version = "0.7", default-features = false, features = ["support"] }
```

В прелюдии Okinawa доступны `compose!`, типы для стейтов и рекомпозиции и `Composable`, набор контекста из ключей `Providers` и `Slots`.

```rust
use okinawa::prelude::*;
use otaru::prelude::context::context;

#[context(Composable)]
fn sum_lists(a: ScopedRcState<Vec<u32>, DefaultChannel>, b: ScopedRcState<Vec<u32>, DefaultChannel>) -> u32 {
    compose! {
        let sum_a = restartable { a.get().into_iter().sum::<u32>() };
        let sum_b = restartable { b.get().into_iter().sum::<u32>() };
        sum_a + sum_b
    }
}
```

Каждый `restartable` кэширует сумму своего списка и пересчитывает её при изменении этого списка. Внешний `restartable` выполняется повторно только при изменении хотя бы одной из сумм. Если поменять одно число в `a`, внешний `restartable` сложит новую сумму `a` с сохранённой суммой `b`. Перестановка элементов `a` даёт ту же сумму, поэтому внешний `restartable` не пересчитывается.

## Запуск рекомпозера

`#[context(Composable)]` добавляет в конец списка параметров функции `&ProviderMap` и `&mut SlotGroupSession`.

```rust
#[context(Composable)]
fn root_composition(count: &ScopedRcState<u32, DefaultChannel>) -> u32 {
    compose! { count.get() * 2 }
}
```

`ResultRecomposer` выполняет композицию сразу при запуске. Вызов `recompose()` обрабатывает накопившиеся изменения и возвращает текущее значение.

### Запуск с ретранслятором событий

Ретранслятор позволяет запускать и завершать несколько рекомпозеров на одном канале независимо друг от друга. Достаточно создать по одному ретранслятору на канал и установить его через `with_installed` на всё время работы приложения на этом потоке. Каждый вызов `start_subscribed` подписывает свой рекомпозер на ретранслятор. При завершении рекомпозера подписка снимается. Все подписанные рекомпозеры должны завершиться до выхода из блока `with_installed`.

```rust
let relay = RcStateEventRelay::<DefaultChannel>::new();
relay.with_installed(|| {
    let count = ScopedRcState::<_, DefaultChannel>::new(20);
    let input = count.clone();
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();

    let (recomposer, result) =
        ResultRecomposer::<DefaultChannel, _>::start_subscribed(move || {
            root_slots.enter(|slots: &mut SlotGroupSession| {
                root_composition(&input, &providers, slots)
            })
        });
    assert_eq!(result, 40);

    count.set(21);
    assert_eq!(recomposer.recompose(), 42);
});
```

### Наблюдение напрямую через TLS

Выберите `start_with_observation`, если композиция живёт в пределах одного блока. Метод напрямую устанавливает TLS-слушатель для канала, поэтому ретранслятор не нужен. Меняйте стейт и вызывайте `recompose()` внутри блока наблюдения. При выходе из блока композиция завершается.

```rust
let count = ScopedRcState::<_, DefaultChannel>::new(20);
let input = count.clone();
let providers = ProviderMap::new();
let root_slots = TrackedSlotGroup::new();

ResultRecomposer::<DefaultChannel, _>::start_with_observation(
    move || {
        root_slots.enter(|slots: &mut SlotGroupSession| {
            root_composition(&input, &providers, slots)
        })
    },
    |recomposer| {
        assert_eq!(recomposer.recompose(), 40);

        count.set(21);
        assert_eq!(recomposer.recompose(), 42);
    },
);
```

Слоты нужны для мемоизации значений между рекомпозициями. Провайдеры позволяют внедрять зависимости во вложенные композиции. Ниже разберём оба механизма подробнее.

```sh
cargo run -p okinawa-examples
```

[Ретранслятор событий](crates/rc-state-tls-relay-slotmap/README.md) · [Настройка RcRecomposer](crates/rc-recomposer/README.md) · [Исходник запускаемого обзора](crates/examples/src/bin/overview.rs)

## Кэширование с `remember`

`remember` вычисляет значение и сохраняет его в слоте. При рекомпозициях используется сохранённое значение, пока эта часть композиции существует и её ключи не меняются.

```rust
#[context(Composable)]
fn counter_button() -> Button {
    compose! {
        let count = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_u32) };
        Button::new(count.get().to_string(), move || {
            count.set(count.get() + 1);
        })
    }
}
```

`Button::new` здесь принимает текст и обработчик нажатия. При первом запуске `remember []` создаёт счётчик. Обработчик увеличивает этот же счётчик, а при рекомпозиции его новое значение становится текстом кнопки. Так после первых двух кликов `0` меняется на `1`, затем на `2`.

Ключи указывают, при каких изменениях нужно выполнить блок заново.

- `remember []` хранит одно значение всё время, пока существует эта часть композиции. Поэтому между кликами сохраняется тот же стейт счётчика.
- `remember [width, height]` заново вычисляет значение при изменении ширины или высоты. Так можно кэшировать вычисление, зависящее от обоих размеров.
- `remember all` сам подбирает ключи из переменных, которые захватывает блок, и значений контекста, которые он читает.

В функции с `#[context]` анализ захватов видит параметры и предыдущие привязки `let`, доступные в месте вызова `compose!`. В обычном Rust видимые имена можно указать явно. [Самостоятельные блоки и локальные переменные](crates/dsl/README.md#functions-and-blocks)

## Стейты и каналы наблюдения

`ScopedRcState<T, K>` хранит значение, которое может меняться со временем. Копия стейта, полученная через `clone()`, работает с тем же значением. В примере с кнопкой композиция читает счётчик, а обработчик клика обновляет его.

`K` — тип канала. По нему `get()` и `set()` находят слушателя в локальном хранилище потока (TLS). У стейта, наблюдающего за ним рекомпозера и ретранслятора, если он установлен, должен быть один и тот же канал. `DefaultChannel` уже готов к использованию. Отдельные каналы позволяют направлять события разным слушателям на одном потоке.

Используйте разные каналы для входных, внутренних и результирующих стейтов, особенно если за ними следят разные рекомпозеры. Для каждой композиции роли стейтов такие.

- **Входные** — только для чтения. Композиция получает из них данные, которые задаются снаружи.
- **Внутренние** — для чтения и записи. Композиция сама читает и обновляет их.
- **Результирующие** — только для записи со стороны композиции, которая вычисляет результат. Читают его другие композиции или код приложения.

Например, композиция обработки данных может записывать результат в стейт на канале интерфейса. Когда результат меняется, рекомпозер интерфейса ставит в очередь скоупы, которые его читают.

- `get()` возвращает клон значения и отправляет событие `Read`. Если в этот момент выполняется скоуп, рекомпозер запоминает, что скоуп зависит от этого стейта.
- `set(value)` отправляет событие `Write` до сравнения значений. Это позволяет рекомпозеру отклонить запись, если она конфликтует с чтением в текущем проходе рекомпозиции.
- Если новое значение отличается, `set(value)` сохраняет его и отправляет событие `Changed`. Рекомпозер ставит в очередь скоупы, которые зависят от этого стейта. Запись равного значения отправляет только `Write` и не ставит скоупы в очередь. Вызов `recompose()` обрабатывает очередь.

Чтение и запись доставляют события синхронно слушателю, установленному в канале. Если установлен ретранслятор, он передаёт события своим подписчикам. При запуске через `start_with_observation` слушатель устанавливается напрямую на время блока. Во время прохода рекомпозер использует временного слушателя, который обрабатывает события и передаёт их предыдущему слушателю того же канала.

[События стейта](crates/rc-state/README.md) · [Собственные каналы](crates/rc-state-tls/README.md)

## Слоты в ветках `if` и `match`

`remember` использует позиционную мемоизацию. Он находит сохранённое значение по позиции вызова в группе слотов. По ключам `remember` определяет, когда вычислить значение на этой позиции заново.

Веткам и циклам со слотами нужны вложенные группы. Ветвление со слотами и цикл с ключами занимают по одному слоту во внешней группе. Поэтому при смене ветки или длины списка позиции следующих вызовов сохраняются. Для `if` и `match` Okinawa автоматически создаёт вложенную группу выбранной ветки.

```rust
enum LabelCase {
    Uppercase,
    Lowercase,
}

#[context(Composable)]
fn panel_label(visible: bool, name: String, case: LabelCase) -> Option<Rc<String>> {
    compose! {
        if visible {
            let label = match case {
                LabelCase::Uppercase => remember [name] { Rc::new(name.to_uppercase()) },
                LabelCase::Lowercase => remember [name] { Rc::new(name.to_lowercase()) },
            };
            Some(label)
        } else {
            None
        }
    }
}
```

Для одного и того же имени `Tea` при переходе из `Uppercase` в `Lowercase` подпись `tea` вычисляется в новой группе слотов. При переключении обратно `TEA` вычислится заново, поскольку слоты освобождаются при выходе из ветки.

## Слоты элементов списка по ключам

В цикле помещайте операции со слотами в блок `key(item.id) { ... }`. У каждого ключа свои слоты, а ключи должны быть уникальны за весь проход цикла. Внутри блока `remember [name]` кэширует подпись до изменения имени.

```rust
#[context(Composable)]
fn row_label(name: String) -> Rc<String> {
    compose! {
        remember [name] { Rc::new(name.to_uppercase()) }
    }
}

#[context(Composable)]
fn rows(items: &[Item]) -> Vec<Rc<String>> {
    compose! {
        let mut result = Vec::new();
        for item in items {
            key(item.id) {
                result.push(call(Composable) row_label(item.name.clone()));
            }
        }
        result
    }
}
```

Поменяйте две строки местами, и каждая сохранит свою подпись. Переименуйте одну, и только для неё подпись вычислится заново.

Внутри `compose!` через `call` вызывается функция с `#[context]` и автоматически получает нужный ей контекст. Здесь `row_label` получает текущих провайдеров и слоты своей строки.

## Сброс группы слотов через `reset`

`reset(key) { ... }` выделяет блоку собственную группу слотов. Пока ключ тот же, блок использует прежнюю группу. При смене ключа блок получает новую группу и заново инициализирует сохранённые значения.

```rust
#[context(Composable)]
fn document_editor(document_id: u32, text: String) -> Editor {
    compose! {
        let show_line_numbers = remember [] { ScopedRcState::<_, DefaultChannel>::new(true) };
        reset(document_id) {
            let draft = remember [] { ScopedRcState::<_, DefaultChannel>::new(text) };
            let cursor = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_usize) };
            Editor::new(draft, cursor, show_line_numbers)
        }
    }
}
```

При редактировании одного документа черновик и позиция курсора сохраняются. При открытии другого документа оба значения создаются заново. Возврат к первому документу тоже создаёт свежий черновик и сбрасывает курсор. Настройка показа номеров строк хранится за пределами блока и сохраняется при переключении документов.

## Изоляция рекомпозиции с `restartable`

Вызов функции с `#[context]` по умолчанию выполняется в текущем скоупе. Чтобы функция могла пересчитываться отдельно, оберните её вызов в `restartable { ... }`.

Скоуп запоминает входные значения и результат последнего вычисления. Если входные значения не изменились и скоуп не требует рекомпозиции из-за изменения зависимости, он возвращает свой последний результат.

```rust
#[context(Composable)]
fn counter_pair() -> (Button, Button) {
    compose! {
        let left = restartable { call(Composable) counter_button() };
        let right = restartable { call(Composable) counter_button() };
        (left, right)
    }
}
```

У каждой кнопки отдельный счётчик. Клик по левой ставит её скоуп в очередь. При вызове `recompose()` внешний скоуп получает обновлённую левую кнопку и берёт правую из кэша.

Рекомпозер ищет работу от корня и обходит соседние ветки в порядке их вызова.

- Если пересчёта ждёт только дочерний скоуп, он выполняется первым. Изменившийся результат ставит родителя в очередь. Если результат прежний, пересчёт заканчивается на дочернем скоупе.
- Если пересчёта ждут и родитель, и ребёнок, первым запускается родитель. Он пересчитывает дочерний скоуп в момент вызова и сразу получает его результат.

Если нажать обе кнопки до `recompose()`, первым пересчитается левый скоуп. Его новый результат поставит в очередь внешний скоуп, который пересчитает правый, когда дойдёт до его вызова.

### Повторное использование результата с `cached`

В отличие от `restartable`, блок `cached` не пересчитывается самостоятельно. Пока входные данные и зависимости остаются прежними, `cached` переиспользует результат и слоты. Если меняется стейт, прочитанный внутри `cached`, рекомпозер ставит в очередь ближайший внешний `restartable`. Каждый вызов `cached` передаёт новое замыкание `FnOnce` для пересчёта результата.

```rust
use std::{cell::RefCell, rc::Rc};

#[context(Composable)]
fn affordable_count(budget: ScopedRcState<u32, DefaultChannel>) -> usize {
    compose! {
        let prices = cached {
            let prices = remember [] { Rc::new(RefCell::new(Vec::new())) };
            let budget = budget.get();
            {
                let mut entries = prices.borrow_mut();
                entries.clear();
                entries.extend([100, 200, 300].into_iter().filter(|&price| price <= budget));
            }
            prices
        };
        prices.borrow().len()
    }
}
```

`remember []` создаёт список один раз. При каждом пересчёте блок очищает его через `Vec::clear()`, чтобы сохранить выделенную ёмкость, затем заполняет список заново и возвращает `Rc` на него. Если увеличить бюджет с `200` до `300`, рекомпозер запустит внешний скоуп, и он прочитает новую длину списка, `3`.

Если здесь поставить `restartable`, внутренний блок обновит список самостоятельно. Старый и новый результаты указывают на один и тот же список и при сравнении оказываются равны. Поэтому рекомпозиция заканчивается на внутреннем блоке, а результат внешнего скоупа берётся из кэша прошлого прохода. В нём по-прежнему `2`.

Изменение результата вложенного `restartable` делает кэш блока `cached` неактуальным и ставит в очередь ближайший внешний `restartable`. При его рекомпозиции блок `cached` выполняется заново даже при тех же входных данных. Если внешний скоуп уже выполняется, рекомпозер проверяет вложенные скоупы, ожидающие пересчёта, перед возвратом результата из кэша. Если один из результатов изменился, `cached` пересчитывается в этом же проходе.

## Композиция дерева нод

`node` позволяет собрать результат композиции в дерево. Например, в дереве интерфейса одни ноды описывают отдельные элементы, а другие объединяют дочерние ноды. Каждая часть дерева может обновляться отдельно при изменении своих данных.

```rust
#[context(Composable)]
fn doubled(count: ScopedRcState<u32, DefaultChannel>) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node_value { Some(count.get() * 2) }
    }
}
```

`node_value` запоминает дочерний скоуп в текущих слотах, а нода хранится в слотах дочернего скоупа. При каждом выполнении блок обновляет ту же ноду. `Some(value)` задаёт её значение, а `None` делает ноду пустой.

`iter()` читает стейт каждой посещённой ноды и выдаёт значения листьев в порядке добавления детей. Чтобы собрать их в список, используйте `iter().collect::<Vec<_>>()`. Изменение прочитанного стейта ставит скоуп, выполнивший обход, в очередь на рекомпозицию.

```rust
#[context(Composable)]
fn collect_doubled(count: ScopedRcState<u32, DefaultChannel>) -> Vec<u32> {
    compose! {
        let output = call(Composable) doubled(count);
        restartable { output.iter().collect::<Vec<_>>() }
    }
}
```

Запустим `collect_doubled` как корневую композицию через `ResultRecomposer` при `count = 0`. Изменение `count` обновит значение ноды и вызовет рекомпозицию скоупа, который её читает.

```rust
assert_eq!(initial, [0]);

count.set(1);
assert_eq!(recomposer.recompose(), [2]);
```

`node` объединяет дочерние ноды, а `emit` добавляет их в список. Итератор обходит дочерние ноды в порядке добавления.

```rust
#[context(Composable)]
fn counter_list(
    left: ScopedRcState<u32, DefaultChannel>,
    right: ScopedRcState<u32, DefaultChannel>,
) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node {
            emit node_value { Some(left.get()) };
            emit node_value { Some(right.get()) };
        }
    }
}
```

При значениях счётчиков `1` и `10` получится список `[1, 10]`. После пересчёта со вторым счётчиком на `11` получится `[1, 11]`.

Если дочернюю ноду возвращает отдельная функция, добавьте её через `emit`. В `if` и `match` ноды добавляются из выбранной ветки. Цикл добавляет ноды в порядке обхода, а `key(id)` сохраняет связь ноды с элементом при перестановке.

```rust
#[context(Composable)]
fn item_node(label: &'static str) -> ScopedNode<&'static str, DefaultChannel> {
    compose! { node_value { Some(label) } }
}

#[context(Composable)]
fn item_nodes(
    items: ScopedRcState<Vec<(u32, &'static str)>, DefaultChannel>,
) -> ScopedNode<&'static str, DefaultChannel> {
    compose! {
        node {
            for (id, label) in items.get() {
                key(id) {
                    emit call(Composable) item_node(label);
                }
            }
        }
    }
}
```

Для `[(1, "Tea"), (2, "Coffee")]` получится список `["Tea", "Coffee"]`. После пересчёта со списком `[(2, "Coffee"), (1, "Tea"), (3, "Water")]` получится `["Coffee", "Tea", "Water"]`.

Оберните ветку или цикл во вложенный `node`, если список его дочерних нод должен рекомпозироваться отдельно.

### Дополнительный результат ноды

`node_with_result` собирает детей через `emit` и возвращает результат блока вместе с нодой. Вызов `call(Composable) number_pair(3, 7)` возвращает ноду с листьями `[3, 7]` и максимальное число `7`.

```rust
#[context(Composable)]
fn number_pair(left: u32, right: u32) -> (ScopedNode<u32, DefaultChannel>, u32) {
    compose! {
        node_with_result {
            emit node_value { Some(left) };
            emit node_value { Some(right) };
            left.max(right)
        }
    }
}
```

Блок `node_value_with_result` возвращает пару `(Option<T>, R)`. Здесь `emit` добавляет лист и возвращает, удалось ли прочитать число. Собранные значения листьев дают `[42]` для `"42"` и `[0]` для `"abc"`.

```rust
#[context(Composable)]
fn number_or_zero(text: &'static str) -> ScopedNode<u32, DefaultChannel> {
    compose! {
        node {
            let parsed = emit node_value_with_result {
                let value = text.parse::<u32>().ok();
                (value, value.is_some())
            };
            if !parsed {
                emit node_value { Some(0) };
            }
        }
    }
}
```

### Преобразование и композиция листьев дерева

Трейт `ReactiveTreeNodeExt` из прелюдии позволяет запускать композицию для каждого листа существующего дерева. `map_leaves` публикует преобразованные значения в новом дереве. `compose_leaves` запускает лямбду для каждого листа и возвращает `()`.

Оба метода вызываются через `call(Slots)` и получают слоты окружающей композиции. Лямбда, объявленная через `ctx(Slots)`, получает слоты своего листа, поэтому `remember` внутри неё относится к этому листу.

```rust
use okinawa::prelude::*;
use otaru::prelude::context::context;

type NumberNode = ScopedNode<u32, DefaultChannel>;

#[context(Slots)]
fn scaled_total(source: &NumberNode, factor: u32) -> u32 {
    compose! {
        let mapped: NumberNode = call(Slots) source.map_leaves(
            factor,
            ctx(Slots) |value, factor| { value * factor },
        );
        restartable { mapped.iter().sum::<u32>() }
    }
}
```

Отдельный скоуп `restartable` читает стейты выходных нод, пока `sum()` обходит их через `iter()`. Значения листьев сразу поступают в сумму, а изменения прочитанных стейтов запускают пересчёт скоупа. Со значениями `[7, 7]` и множителем `2` сумма равна `28`. Если первый лист изменится на `8`, получится `30`. Если первый лист станет пустым, сумма уменьшится до `14`. Изменяемые данные, как `factor`, передавайте через `input`. Позиция вызова сохраняет первую лямбду, пока ключ корня остаётся прежним.

В обычном Rust импортируйте `call!` и `ctx!` из `otaru::prelude::context` и пишите `call!(Slots, source.map_leaves(...))` и `ctx!(Slots, …)`. Для своего формата дерева реализуйте `ReactiveTreeNode` для входных нод и `ReactiveTreeOutput` для выходных. [Пример рекомпозиции](crates/okinawa/tests/tree.rs) · [Пример своего дерева](crates/tree-compose/tests/backend.rs)

## Жизненный цикл ресурсов с `lifecycle`

`lifecycle` позволяет реагировать на открытие и закрытие скоупа. Рекомпозер вызывает колбэки после успешного завершения композиции или рекомпозиции. `on_activated` вызывается в порядке вызовов `lifecycle`, а `on_deactivated` — в обратном порядке.

При смене ключа `lifecycle` создаёт новый экземпляр. Рекомпозер сначала деактивирует прежний экземпляр, затем активирует новый.

### Побочные эффекты после обновления

```rust
struct PageVisit(String);

impl LifecycleObserver for PageVisit {
    fn on_activated(&mut self) {
        println!("{}", self.0);
    }
}

#[context(Composable)]
fn page_visit(page: ScopedRcState<String, DefaultChannel>) {
    compose! {
        let page = page.get();
        lifecycle [page] {
            let message = "Opened ".to_owned() + &page;
            PageVisit(message)
        };
    }
}
```

`lifecycle [page]` фиксирует первый визит и создаёт новый при смене страницы. При переходе с `Home` на `Settings` программа выведет `Opened Home` и `Opened Settings`.

### Подписки на время жизни ветки

Пока панель открыта, она получает данные из ленты. Это условие выражает обычный `if`, а `lifecycle []` хранит подписку, пока существует ветка.

```rust
#[context(Composable)]
fn subscription(enabled: ScopedRcState<bool, DefaultChannel>, feed: Feed) -> Option<u32> {
    compose! {
        let count = remember [] { ScopedRcState::<_, DefaultChannel>::new(0_u32) };
        if enabled.get() {
            lifecycle [] {
                Subscription::new(feed.clone(), count.clone())
            };
            Some(count.get())
        } else {
            None
        }
    }
}

struct Subscription {
    feed: Feed,
    count: ScopedRcState<u32, DefaultChannel>,
    guard: Option<FeedSubscription>,
}

impl Subscription {
    fn new(feed: Feed, count: ScopedRcState<u32, DefaultChannel>) -> Self {
        Self {
            feed,
            count,
            guard: None,
        }
    }
}

impl LifecycleObserver for Subscription {
    fn on_activated(&mut self) {
        let count = self.count.clone();
        self.guard = Some(self.feed.subscribe(move |_| {
            count.set(count.get() + 1);
        }));
    }

    fn on_deactivated(&mut self) {
        drop(self.guard.take());
    }
}
```

Открытая панель читает и показывает значение счётчика. Каждое событие увеличивает счётчик, и композиция обновляет показанное значение. При закрытии панели `on_deactivated` освобождает подписку. Счётчик хранится в `remember []` до ветки, поэтому при повторном открытии панель покажет прежнее значение.

### Асинхронные задачи и отмена

`lifecycle` запускает загрузку превью при выборе элемента.

```rust
#[context(Composable)]
fn preview(selected: ScopedRcState<u32, DefaultChannel>) -> Option<String> {
    compose! {
        let id = selected.get();
        let loaded = remember [id] { ScopedRcState::<_, DefaultChannel>::new(None) };
        match loaded.get() {
            Some(preview) => Some(preview),
            None => {
                lifecycle [id] {
                    PreviewTask::new(id, loaded.clone())
                };
                None
            }
        }
    }
}
```

При смене `id` операция `remember [id]` создаёт новый пустой стейт. Пока в нём `None`, ветка загрузки запускает задачу через `lifecycle [id]`. После `await` задача записывает `Some(preview)`, и при следующей рекомпозиции открывается ветка показа.

Если выбор меняется во время загрузки, `on_deactivated` отменяет предыдущую задачу, а новый жизненный цикл запускает загрузку выбранного элемента. Перед запуском композиции приложение вызывает `LocalSet::enter()`. Функция `spawn_local` находит текущий набор задач и запускает задачи с `Rc` на том же потоке.

```rust
struct PreviewTask {
    id: u32,
    loaded: ScopedRcState<Option<String>, DefaultChannel>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl PreviewTask {
    fn new(id: u32, loaded: ScopedRcState<Option<String>, DefaultChannel>) -> Self {
        Self {
            id,
            loaded,
            task: None,
        }
    }
}

impl LifecycleObserver for PreviewTask {
    fn on_activated(&mut self) {
        let id = self.id;
        let loaded = self.loaded.clone();
        self.task = Some(tokio::task::spawn_local(async move {
            let preview = load_preview(id).await;
            loaded.set(Some(preview));
        }));
    }

    fn on_deactivated(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}
```

В запускаемом примере релей установлен, пока Tokio выполняет задачи. Программа показывает `Preview 2` после загрузки, переключается на элемент `3`, затем возвращается к элементу `2` до завершения загрузки.

## Передача аргументов через `with`

Внутри `compose!` суффикс `with` добавляет значение выражения последним аргументом. Блок после `with` выполняется до вызова. Чтобы передать лямбду, используйте `with || { ... }`.

```rust
fn show_when(visible: bool, content: impl FnOnce() -> String) -> Option<String> {
    visible.then(content)
}

#[context(Composable)]
fn status_label(online: bool) -> Option<String> {
    compose! {
        show_when(online) with || { "Online".to_owned() }
    }
}
```

Этот вызов эквивалентен `show_when(online, || "Online".to_owned())`. Если у замыкания есть параметр, укажите его через `with |value| { ... }`. Несколько суффиксов `with` добавляют аргументы в порядке записи.

## Передача значений через провайдеры

Через провайдеры можно передавать свои значения как контекст вглубь композиции.

### Обычное значение

```rust
use okinawa::Providers;

struct ToolbarTitle;

impl ProviderKey for ToolbarTitle {
    type Value = &'static str;
}

struct TextSize;

impl ProviderKey for TextSize {
    type Value = u32;
}

#[context(Composable)]
fn toolbar() -> (&'static str, u32) {
    compose! {
        let title = #Providers.binding::<ToolbarTitle>();
        let size = #Providers.binding::<TextSize>();
        (title, size)
    }
}
```

`binding` возвращает копию значения, сохранённого по ключу.

```rust
#[context(Composable)]
fn settings_toolbar(text_size: u32) -> (&'static str, u32) {
    compose! {
        provide {
            ToolbarTitle: "Settings",
            TextSize: text_size,
        } {
            call(Composable) toolbar()
        }
    }
}
```

`provide` добавляет оба провайдера для `toolbar` и всех вложенных вызовов. Блок переиспользует этот набор провайдеров, пока родительский набор и оба значения остаются прежними.

При сборке дочерней мапы `provide` сравнивает переданные значения со значениями по тем же ключам у родителя. Если все значения совпадают, блок передаёт клон родительской мапы с тем же корнем. Новый ключ или отличающееся значение создают новую мапу.

Скоуп получает мапу провайдеров как аргумент контекста и сравнивает её по идентичности при проверке входных значений. Все вложенные скоупы, в которые передаётся новая мапа провайдеров, рекомпозируются.

### Стейт вместо значения

Чтобы изменение значения ставило в очередь на рекомпозицию только скоупы, которые его прочитали, оберните значение в стейт и обновляйте его через `set()`.

```rust
use okinawa::Providers;

struct LiveTextSize;

impl ProviderKey for LiveTextSize {
    type Value = ScopedRcState<u32, DefaultChannel>;
}

#[context(Composable)]
fn text_size_label() -> String {
    compose! {
        let text_size = #Providers.binding::<LiveTextSize>();
        format!("Text size: {}", text_size.get())
    }
}

#[context(Composable)]
fn live_settings_toolbar() -> (ScopedNode<String, DefaultChannel>, Button) {
    compose! {
        let text_size = remember [] { ScopedRcState::<_, DefaultChannel>::new(16_u32) };
        let label = remember [] { ScopedNode::new_uninitialized() };
        provide { LiveTextSize: text_size.clone() } {
            restartable { label.set_value(call(Composable) text_size_label()) }
        };
        let button = Button::new("A+".to_owned(), move || {
            text_size.set(text_size.get() + 1);
        });
        (label, button)
    }
}
```

`remember []` создаёт стейт внутри панели. Кнопка `A+` обновляет его, а `text_size_label` читает его через провайдер внутри дочернего скоупа. По клику рекомпозируется только этот скоуп. Он записывает новую строку в тот же узел и возвращает `()`, поэтому пересчёт заканчивается на нём. После первого клика `label.iter().collect::<Vec<_>>()` даёт `["Text size: 17"]`.

## Типизированный контекст для вложенных вызовов

Перечислите в `#[context]` ключи, которые получает функция. Для операций `restartable` и `remember` нужны `Slots`, а для карты провайдеров — `Providers`. Здесь `greeting` читает локаль через `#Providers`. Ключ `Locale` задаёт Rust-тип значения. При вызове `call(Providers) greeting()` функция получает провайдеры из вызывающей композиции.

```rust
use okinawa::Providers;

struct Locale;

impl ProviderKey for Locale {
    type Value = &'static str;
}

#[context(Providers)]
fn greeting() -> &'static str {
    compose! {
        match #Providers.binding::<Locale>() {
            "ru" => "Привет",
            _ => "Hello",
        }
    }
}
```

Для локальной смены языка можно переопределить провайдеры внутри блока через `with_context`. Макрос `ctx_args!` добавляет `Providers` к типу параметра-лямбды. Вызывающий код задаёт лямбде ту же схему через `ctx(Providers)`, а `call(Providers) body()` передаёт карту, которая действует в точке вызова.

```rust
use otaru::prelude::context::ctx_args;

#[context(Providers)]
fn with_locale(
    locale: &'static str,
    body: ctx_args!(Providers, impl FnOnce() -> &'static str),
) -> &'static str {
    compose! {
        let child = #Providers.with_binding::<Locale>(locale);
        with_context { Providers: &child } { call(Providers) body() }
    }
}

#[context(Providers)]
fn greetings() -> (&'static str, &'static str) {
    compose! {
        let inherited = call(Providers) greeting();
        let localized = call(Providers) with_locale("ru") with ctx(Providers) || { call(Providers) greeting() };
        (inherited, localized)
    }
}
```

При английской локали на входе получится `Hello` и `Привет`. Новая локаль действует только внутри замыкания.

## Контекст или провайдеры

- **Отдельный аргумент контекста** подходит, когда движок или плагин должен работать независимо от других частей DSL, в том числе от провайдеров. Например, `remember` запоминает значения через `Slots`.
- **Провайдеры** подходят для данных и сервисов, которые нужны вложенным функциям. Например, для языка интерфейса, темы оформления или клиента API.

Скоуп сравнивает сохранённые аргументы контекста по отдельности. Мапа провайдеров сравнивается по идентичности за постоянное время независимо от числа значений в ней.

## Расширение синтаксиса плагинами

Если вы строите свою библиотеку поверх Okinawa, можно подобрать синтаксис и контекст под её задачи. Дополните стандартную конфигурацию своими операциями и типизированными ключами контекста или замените реализацию операции. Крейт процедурных макросов экспортирует получившиеся макросы под выбранными вами именами. В стандартную конфигурацию входят `#Key`, `with_context`, `call`, `ctx` и `with`. Здесь плагин `PlusOne` добавляет `plus_one { ... }` в `custom_dsl!`.

В крейте процедурных макросов включите фичу `compiler` у Otaru.

```rust
use otaru::prelude::{Engine, context_dsl};

fn engine() -> syn::Result<Engine> {
    let mut engine = okinawa_dsl_standard::standard_for_caller()?;
    engine.register_prefix(PlusOne)?;
    Ok(engine)
}

context_dsl::declare_context_block_macro!(engine, custom_dsl);
```

```rust
fn next(value: u32) -> u32 {
    extension_macros::custom_dsl!(context {}, { plus_one { value } })
}
```

Вызов `next(10)` возвращает `11`. [Регистрация плагина](crates/dsl/tests/fixtures/extensions/macros/src/lib.rs) · [Интеграционный тест](crates/dsl/tests/fixtures/extensions/src/lib.rs) · [API компилятора](https://github.com/rclongloaf/otaru/tree/main/crates/engine)

## Подключение отдельных компонентов

С готовым рекомпозером приложение само задаёт момент пересчёта. Это можно делать после события, раз за кадр или после серии изменений. Для своей интеграции можно использовать граф зависимостей, наблюдаемое состояние и слоты напрямую из Rust, а также подключить к рекомпозеру собственные источники чтений и записей. [Стандартный DSL](crates/dsl/README.md) · [Готовый рекомпозер](crates/rc-recomposer/README.md) · [Интеграция с рекомпозером](crates/recomposer/README.md)

| Область | Крейты |
| --- | --- |
| Подключение в приложении | [okinawa](crates/okinawa/README.md) |
| Стандартный DSL | [dsl](crates/dsl/README.md), [dsl-standard](crates/dsl-standard/README.md), [dsl-macros](crates/dsl/macros/README.md) |
| Компилятор и плагины | [otaru-engine](https://github.com/rclongloaf/otaru/tree/main/crates/engine), [otaru-protocol](https://github.com/rclongloaf/otaru/tree/main/crates/protocol), [otaru-closure](https://github.com/rclongloaf/otaru/tree/main/crates/closure), [otaru-context](https://github.com/rclongloaf/otaru/tree/main/crates/context), [provider-dsl](crates/provider-dsl/README.md), [scope-dsl](crates/scope-dsl/README.md), [node-dsl](crates/node-dsl/README.md), [slots-dsl](crates/slots-dsl/README.md) |
| Реактивность | [graph](crates/graph/README.md), [scope](crates/scope/README.md), [scope-tls](crates/scope-tls/README.md), [scope-slots-tls](crates/scope-slots-tls/README.md), [recomposer](crates/recomposer/README.md), [rc-recomposer](crates/rc-recomposer/README.md) |
| Состояние | [rc-state](crates/rc-state/README.md), [rc-state-tls](crates/rc-state-tls/README.md), [rc-state-tls-default](crates/rc-state-tls-default/README.md), [rc-state-tls-relay](crates/rc-state-tls-relay/README.md), [rc-state-tls-relay-slotmap](crates/rc-state-tls-relay-slotmap/README.md), [arc-state](crates/arc-state/README.md), [arc-state-tls](crates/arc-state-tls/README.md) |
| Провайдеры | [provider](crates/provider/README.md), [rc-state-provider](crates/rc-state-provider/README.md), [arc-state-provider](crates/arc-state-provider/README.md) |
| Слоты и жизненный цикл | [slots](crates/slots/README.md), [lifecycle](crates/lifecycle/README.md), [lifecycle-tls](crates/lifecycle-tls/README.md), [tracked-slots](crates/tracked-slots/README.md), [tracked-slots-tls](crates/tracked-slots-tls/README.md) |
| Результаты | [node](crates/node/README.md), [node-tls](crates/node-tls/README.md) |
| Обход реактивных деревьев | [tree](crates/tree/src/lib.rs), [tree-compose](crates/tree-compose/src/lib.rs) |
| Запускаемые программы | [examples](crates/examples/README.md) |

</details>
