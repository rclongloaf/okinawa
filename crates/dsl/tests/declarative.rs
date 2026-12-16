use okinawa_dsl::{
    Composable,
    Providers,
    SlotGroup,
    Slots,
    compose,
};
use okinawa_lifecycle::LifecycleObserver;
use okinawa_node_tls::ScopedNode;
use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};
use okinawa_rc_recomposer::RcRecomposer;
use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
use otaru::prelude::context::{
    context,
    ctx_args,
};
use std::{
    cell::{
        Cell,
        RefCell,
    },
    rc::Rc,
};
use typed_tls::typed_tls;

typed_tls!(Events: dyn RcStateListener);
impl RcStateChannel for Events {}
type State = ScopedRcState<u32, Events>;
type Node = ScopedNode<u32, Events>;

#[derive(Clone)]
struct Counter(Rc<Cell<u32>>);
impl Counter {
    fn new() -> Self {
        Self(Rc::new(Cell::new(0)))
    }

    fn increment(&self) {
        self.0.set(self.get() + 1);
    }

    fn get(&self) -> u32 {
        self.0.get()
    }
}

impl PartialEq for Counter {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

struct Label(String);

#[context(Providers + Slots)]
fn inline_label(label: Label, value: &State, created: &Counter) -> (String, u32) {
    compose! {
        remember [] { created.increment() };

        (label.0, value.get())
    }
}

#[context(Providers + Slots)]
fn inline_label_content(shown: &State, value: &State, created: &Counter) -> Option<(String, u32)> {
    compose! {
        if shown.get() != 0 {
            Some(call(Composable) inline_label(Label(String::from("label")), value, created))
        } else {
            None
        }
    }
}

#[test]
fn call_shares_parent_invalidation_and_keeps_branch_slots() {
    let shown = State::new(1);
    let value = State::new(3);
    let created = Counter::new();
    let parent_calls = Counter::new();
    let output = Rc::new(RefCell::new(None));
    let providers = ProviderMap::new();
    let composition = {
        let shown = shown.clone();
        let value = value.clone();
        let created = created.clone();
        let parent_calls = parent_calls.clone();
        let output = output.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                parent_calls.increment();
                *output.borrow_mut() =
                    inline_label_content(&shown, &value, &created, &providers, slots);
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(output.borrow().as_ref().unwrap().1, 3);
        assert_eq!(created.get(), 1);

        value.set(7);
        recomposer.recompose();
        assert_eq!(output.borrow().as_ref().unwrap().1, 7);
        assert_eq!(parent_calls.get(), 2);
        assert_eq!(created.get(), 1);

        shown.set(0);
        recomposer.recompose();
        assert!(output.borrow().is_none());

        shown.set(1);
        recomposer.recompose();
        assert_eq!(*output.borrow(), Some((String::from("label"), 7)));
        assert_eq!(created.get(), 2);
    });
}

#[context(Providers + Slots)]
fn leaf(value: State, calls: Counter) -> Option<u32> {
    calls.increment();
    Some(value.get())
}

#[context(Providers + Slots)]
fn branch(value: State, leaf_calls: Counter, calls: Counter) -> Node {
    compose! {
        node {
            calls.increment();
            emit node_value { call(Composable) leaf(value, leaf_calls) };
        }
    }
}

#[test]
fn scope_owned_nodes_update_the_collector_without_reexecuting_ancestors() {
    let value = State::new(1);
    let root_calls = Counter::new();
    let branch_calls = Counter::new();
    let leaf_calls = Counter::new();
    let collector_calls = Counter::new();
    let latest = Rc::new(RefCell::new(Vec::new()));
    let output = Rc::new(RefCell::new(None::<Node>));
    let composition = {
        let value = value.clone();
        let root_calls = root_calls.clone();
        let branch_calls = branch_calls.clone();
        let leaf_calls = leaf_calls.clone();
        let collector_calls = collector_calls.clone();
        let latest = latest.clone();
        let output = output.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                root_calls.increment();
                let providers = slots.remember(ProviderMap::new);
                compose!(context { Providers: &providers, Slots: slots },
                    [value, leaf_calls, branch_calls, latest, collector_calls], {
                    let node = call(Composable) branch(value.clone(), leaf_calls.clone(), branch_calls.clone());
                    *output.borrow_mut() = Some(node.clone());
                    restartable {
                        collector_calls.increment();
                        *latest.borrow_mut() = node.iter().collect::<Vec<_>>();
                    }
                });
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        let first = output.borrow().clone().unwrap();
        assert_eq!(&*latest.borrow(), &[1]);
        value.set(9);

        recomposer.recompose();
        assert_eq!(&*latest.borrow(), &[9]);
        assert_eq!(
            (
                root_calls.get(),
                branch_calls.get(),
                leaf_calls.get(),
                collector_calls.get()
            ),
            (1, 1, 2, 2)
        );
        assert_eq!(first, output.borrow().clone().unwrap());
    });
}

#[context(Providers + Slots)]
fn conditional_tree(selection: State, value: State, root_calls: Counter) -> Node {
    compose! {
        node {
            root_calls.increment();
            emit node {
                let multiple = emit node_with_result {
                    let selected = selection.get();
                    if selected != 0 {
                        emit node_value {
                            let value = value.get();
                            (value != 0).then_some(value)
                        };
                    }
                    if selected == 2 {
                        emit node_value { Some(12) };
                    }
                    selected == 2
                };
                if multiple {
                    emit node_value { Some(13) };
                }
            };
        }
    }
}

#[test]
fn collector_tracks_optional_leaves_and_changes_to_intermediate_children() {
    let selection = State::new(1);
    let value = State::new(7);
    let root_calls = Counter::new();
    let latest = Rc::new(RefCell::new(Vec::new()));
    let composition = {
        let selection = selection.clone();
        let value = value.clone();
        let root_calls = root_calls.clone();
        let latest = latest.clone();
        let root_slots = TrackedSlotGroup::new();
        let providers = ProviderMap::new();
        move || {
            root_slots.enter(|slots| {
                compose!(context { Providers: &providers, Slots: slots },
                    [selection, value, root_calls, latest], {
                    let root = call(Composable) conditional_tree(selection.clone(), value.clone(), root_calls.clone());
                    restartable {
                        *latest.borrow_mut() = root.iter().collect::<Vec<_>>();
                    }
                });
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(&*latest.borrow(), &[7]);

        value.set(0);
        recomposer.recompose();
        assert!(latest.borrow().is_empty());

        value.set(9);
        recomposer.recompose();
        assert_eq!(&*latest.borrow(), &[9]);

        selection.set(0);
        recomposer.recompose();
        assert!(latest.borrow().is_empty());

        selection.set(2);
        recomposer.recompose();
        assert_eq!(&*latest.borrow(), &[9, 12, 13]);
        assert_eq!(root_calls.get(), 1);
    });
}

#[context(Providers + Slots)]
fn output_item(value: u32) -> Node {
    compose! { node_value { Some(value) } }
}

#[context(Providers + Slots)]
fn output_item_with_next(value: u32) -> (Node, u32) {
    compose! { (call(Composable) output_item(value), value + 1) }
}

#[context(Providers + Slots)]
fn map_output_item(value: u32, transform: impl FnOnce(u32) -> u32) -> Node {
    let value = transform(value);
    compose! { call(Composable) output_item(value) }
}

#[context(Providers + Slots)]
fn ordered_children(
    show_toolbar: State,
    mode: State,
    items: ScopedRcState<Vec<u32>, Events>,
    show_footer: State,
    runs: (Counter, Counter),
) -> Node {
    let (parent_runs, row_runs) = runs;
    compose! {
        node {
            parent_runs.increment();
            let _: Node = node_value { Some(99) };
            emit node_value { Some(10) };
            if show_toolbar.get() != 0 {
                emit call(Composable) output_item(20);
            }
            match mode.get() {
                0 => emit call(Composable) output_item(30),
                _ => emit call(Composable) output_item(31),
            }
            for id in items.get() {
                key(id) {
                    emit node_value {
                        row_runs.increment();
                        Some(id)
                    };
                }
            }
            emit node {
                if show_footer.get() != 0 {
                    emit call(Composable) map_output_item(40) with |value| { value + 1 };
                }
            };
            let label = emit call(Composable) output_item_with_next(49);
            let last = call(Composable) output_item(label);
            let label = emit { (last, label + 1) };
            emit restartable { call(Composable) output_item(label) };
        }
    }
}

#[test]
fn node_collects_in_call_order_and_nested_nodes_recompose_independently() {
    let show_toolbar = State::new(1);
    let mode = State::new(0);
    let items = ScopedRcState::<_, Events>::new(vec![1, 2]);
    let show_footer = State::new(0);
    let parent_runs = Counter::new();
    let row_runs = Counter::new();
    let composition = {
        let show_toolbar = show_toolbar.clone();
        let mode = mode.clone();
        let items = items.clone();
        let show_footer = show_footer.clone();
        let parent_runs = parent_runs.clone();
        let row_runs = row_runs.clone();
        let providers = ProviderMap::new();
        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                ordered_children(
                    show_toolbar.clone(),
                    mode.clone(),
                    items.clone(),
                    show_footer.clone(),
                    (parent_runs.clone(), row_runs.clone()),
                    &providers,
                    slots,
                )
            })
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, root| {
        assert_eq!(
            root.iter().collect::<Vec<_>>(),
            [10, 20, 30, 1, 2, 49, 50, 51]
        );

        show_footer.set(1);
        recomposer.recompose();
        assert_eq!(
            root.iter().collect::<Vec<_>>(),
            [10, 20, 30, 1, 2, 41, 49, 50, 51]
        );
        assert_eq!(parent_runs.get(), 1);
        assert_eq!(row_runs.get(), 2);

        mode.set(1);
        show_toolbar.set(0);
        items.set(vec![2, 1]);
        recomposer.recompose();
        assert_eq!(
            root.iter().collect::<Vec<_>>(),
            [10, 31, 2, 1, 41, 49, 50, 51]
        );
        assert_eq!(parent_runs.get(), 2);
        assert_eq!(row_runs.get(), 2);

        show_footer.set(0);
        recomposer.recompose();
        assert_eq!(root.iter().collect::<Vec<_>>(), [10, 31, 2, 1, 49, 50, 51]);
        assert_eq!(parent_runs.get(), 2);
    });
}

#[derive(Clone)]
struct Callback(Rc<dyn Fn(u32) -> u32>);
impl Callback {
    fn new(callback: impl Fn(u32) -> u32 + 'static) -> Self {
        Self(Rc::new(callback))
    }

    fn call(&self, value: u32) -> u32 {
        self.0(value)
    }
}

impl PartialEq for Callback {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[context(Providers + Slots)]
fn block_sum(first: u32, second: u32, calls: Counter) -> u32 {
    compose! {
        let on_value = remember all { Callback::new(move |value| value + first) };

        let shadowed = remember all {
            let second = 5;

            Rc::new(second)
        };

        restartable {
            calls.increment();
            let first = on_value.call(second);

            first + *shadowed
        }
    }
}

#[context(Providers + Slots)]
fn explicit_scope(value: u32) -> String {
    compose! {
        restartable (current = value) { format!("{current}") }
    }
}

#[test]
fn automatic_and_explicit_inputs_use_current_values_and_preserve_callback_identity() {
    let input = State::new(1);
    let calls = Counter::new();
    let latest = Rc::new(Cell::new(0));
    let composition = {
        let input = input.clone();
        let calls = calls.clone();
        let latest = latest.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                let providers = slots.remember(ProviderMap::new);
                latest.set(block_sum(input.get(), 2, calls.clone(), &providers, slots));
                let text = compose!(context { Providers: &providers, Slots: slots }, {
                    restartable (value = input.get()) { call(Composable) explicit_scope(value) }
                });
                assert_eq!(text, input.get().to_string());
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(latest.get(), 8);

        input.set(3);

        recomposer.recompose();
        assert_eq!(latest.get(), 10);
        assert_eq!(calls.get(), 2);
    });
}

type GroupedSlots = (Rc<()>, Vec<(u32, Rc<()>)>, Rc<()>, Rc<()>);

#[context(Providers + Slots)]
fn grouped(choice: u32, rows: Vec<u32>, document: u32) -> GroupedSlots {
    compose! {
        let branch = if choice == 0 {
            remember [] { Rc::new(()) }
        } else if choice == 1 {
            remember [] { Rc::new(()) }
        } else {
            remember [] { Rc::new(()) }
        };

        let mut ordered = Vec::new();

        for item in rows {
            key(item) {
                let state = remember [] { Rc::new(()) };
                ordered.push((item, state));
            }
        }

        let editor = reset(document) { remember [] { Rc::new(()) } };

        let footer = remember [] { Rc::new(()) };

        (branch, ordered, editor, footer)
    }
}

#[test]
fn branches_lists_and_reset_have_separate_structural_identity() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new();
    let first = slots.enter(|slots| grouped(0, vec![1, 2], 7, &providers, slots));
    let reordered = slots.enter(|slots| grouped(0, vec![2, 1], 7, &providers, slots));
    assert!(Rc::ptr_eq(&first.0, &reordered.0));
    assert!(Rc::ptr_eq(&first.1[0].1, &reordered.1[1].1));
    assert!(Rc::ptr_eq(&first.1[1].1, &reordered.1[0].1));
    assert!(Rc::ptr_eq(&first.2, &reordered.2));
    assert!(Rc::ptr_eq(&first.3, &reordered.3));
    let switched = slots.enter(|slots| grouped(1, vec![2], 8, &providers, slots));
    assert!(!Rc::ptr_eq(&first.0, &switched.0));
    assert!(!Rc::ptr_eq(&first.2, &switched.2));
    assert!(Rc::ptr_eq(&first.3, &switched.3));
    let returned = slots.enter(|slots| grouped(0, vec![1, 2], 7, &providers, slots));
    assert!(!Rc::ptr_eq(&first.0, &returned.0));
    assert!(!Rc::ptr_eq(&first.2, &returned.2));
    assert!(!Rc::ptr_eq(&first.1[0].1, &returned.1[0].1));
    assert!(Rc::ptr_eq(&first.1[1].1, &returned.1[1].1));
}

struct Number;

impl ProviderKey for Number {
    type Value = u32;
}

struct ProviderLabel;

impl ProviderKey for ProviderLabel {
    type Value = String;
}

#[context(Providers)]
fn provider_snapshot() -> ProviderMap {
    compose! { ProviderMap::clone(#Providers) }
}

#[context(Providers + Slots)]
fn configured_providers(
    number: u32,
    label: String,
    order: &RefCell<Vec<u32>>,
) -> (ProviderMap, ProviderMap) {
    compose! {
        let child = provide {
            self::Number: argument(order, number),
            ProviderLabel: {
                argument(order, 0);
                label
            },
        } {
            call(Providers) provider_snapshot()
        };
        (child, call(Providers) provider_snapshot())
    }
}

#[test]
fn provide_caches_multiple_bindings_against_the_current_parent() {
    let parent = ProviderMap::new().with_binding::<Number>(1);
    let group = SlotGroup::new();
    let order = RefCell::new(Vec::new());
    let enter = |parent, number, label: &str| {
        group.enter(|slots| configured_providers(number, label.into(), &order, parent, slots))
    };

    let (first, outside) = enter(&parent, 7, "first");
    let (same, _) = enter(&parent, 7, "first");
    let (changed, _) = enter(&parent, 7, "second");
    assert_eq!(first.binding::<Number>(), 7);
    assert_eq!(first.binding::<ProviderLabel>(), "first");
    assert_eq!(changed.binding::<ProviderLabel>(), "second");
    assert_eq!(outside, parent);
    assert_eq!(outside.binding::<Number>(), 1);
    assert_eq!(first, same);
    assert_ne!(same, changed);
    assert_eq!(*order.borrow(), [7, 0, 7, 0, 7, 0]);

    let parent = parent.with_binding::<Number>(2);
    let (new_parent, _) = enter(&parent, 7, "second");
    assert_ne!(changed, new_parent);
}

macro_rules! active_provider {
    () => {
        otaru::prelude::context::val!(okinawa_dsl::Providers).binding::<Number>()
    };
}

macro_rules! remember_in_active_slots {
    ($value:expr) => {
        otaru::prelude::context::val!(okinawa_dsl::Slots).remember(|| Rc::new($value))
    };
}

#[context(Providers + Slots)]
fn nested_rust_reads(revision: u32) -> (u32, u32, Rc<u32>, Rc<u32>) {
    compose! {
        let provided = provide { Number: 7 } { active_provider!() };
        let child = reset(revision) { remember_in_active_slots!(revision) };
        let parent = remember_in_active_slots!(0);
        (provided, active_provider!(), child, parent)
    }
}

#[test]
fn nested_rust_macros_read_the_context_installed_by_plugins() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new().with_binding::<Number>(1);
    let (provided, outside, child, parent) =
        slots.enter(|slots| nested_rust_reads(1, &providers, slots));
    let (_, _, next_child, same_parent) =
        slots.enter(|slots| nested_rust_reads(2, &providers, slots));

    assert_eq!((provided, outside), (7, 1));
    assert_eq!((*child, *next_child), (1, 2));
    assert!(Rc::ptr_eq(&parent, &same_parent));
}

#[test]
fn rust_context_reads_reborrow_the_same_slot_session() {
    #[otaru_context::context(Slots)]
    fn read_twice() -> (u32, u32) {
        let first = otaru_context::val!(Slots);
        let a = first.remember(|| 10);
        let second = otaru_context::val!(Slots);
        let b = second.remember(|| 20);
        (a, b)
    }

    assert_eq!(SlotGroup::new().enter(read_twice), (10, 20));
}

struct ProvidedState;

impl ProviderKey for ProvidedState {
    type Value = State;
}

#[context(Providers + Slots)]
fn read_provided_state(state: State, sibling_runs: Counter) -> u32 {
    compose! {
        provide { ProvidedState: state } {
            restartable { sibling_runs.increment() };
            restartable { #Providers.binding::<ProvidedState>().get() }
        }
    }
}

#[test]
fn updating_a_provided_state_preserves_cached_sibling_scopes() {
    let state = State::new(7);
    let trigger = State::new(0);
    let sibling_runs = Counter::new();
    let result = Rc::new(Cell::new(0));
    let composition = {
        let state = state.clone();
        let trigger = trigger.clone();
        let sibling_runs = sibling_runs.clone();
        let result = result.clone();
        let providers = ProviderMap::new();
        let slots = TrackedSlotGroup::new();
        move || {
            trigger.get();
            slots.enter(|slots| {
                result.set(read_provided_state(
                    state.clone(),
                    sibling_runs.clone(),
                    &providers,
                    slots,
                ));
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(result.get(), 7);
        assert_eq!(sibling_runs.get(), 1);

        trigger.set(1);
        state.set(8);
        recomposer.recompose();
        assert_eq!(result.get(), 8);
        assert_eq!(sibling_runs.get(), 1);
    });
}

#[test]
fn rust_calls_to_contextual_arguments_and_fields_reborrow_slots() {
    use Slots as ActiveSlots;
    use okinawa_dsl::SlotGroupSession;
    use otaru::prelude::context::{
        call,
        context_set,
        ctx,
        ctx_trait,
        val,
        with_context,
    };

    context_set!(Full = Providers + Slots);
    context_set!(SlotOnly = ActiveSlots);

    fn run(
        slots: &mut SlotGroupSession,
        providers: &ProviderMap,
        mut body: ctx_args!(Full + SlotOnly, impl FnMut(u32) -> u32),
    ) -> u32 {
        with_context! { new { Slots: slots, Providers: providers } {
            call!(Full + SlotOnly, body(3))
        } }
    }

    ctx_trait!(trait JobBody = Full + SlotOnly, FnMut(u32) -> u32);
    struct Job<F: JobBody> {
        body: F,
    }

    fn remember(value: u32, providers: &ProviderMap, slots: &mut SlotGroupSession) -> u32 {
        value + slots.remember(|| providers.binding::<Number>())
    }

    let group = SlotGroup::new();
    let mut job = Job {
        body: ctx!(Full + SlotOnly, |value| {
            value + val!(Slots).remember(|| val!(Providers).binding::<Number>())
        }),
    };
    let results = |providers| {
        group.enter(|slots| {
            with_context! { new { Slots: slots, Providers: providers } {
                let from_argument = run(val!(Slots), providers, remember);
                let from_field = call!(Full + SlotOnly, (job.body)(4));
                let second_field_call = call!(Full + SlotOnly, (job.body)(5));
                (from_argument, from_field, second_field_call)
            } }
        })
    };

    let map = ProviderMap::new().with_binding::<Number>(7);
    let next = map.with_binding::<Number>(100);
    let mut results = results;
    assert_eq!(results(&map), (10, 11, 12));
    assert_eq!(results(&next), (10, 11, 12));
}

#[context(Providers + Slots)]
fn container<R>(number: u32, body: ctx_args!(Composable, impl FnOnce() -> R)) -> R {
    compose! {
        let child = #Providers.with_binding::<Number>(number);
        with_context { Providers: &child } { call(Composable) body() }
    }
}

#[context(Providers + Slots)]
fn patterns(input: Option<u32>) -> (u32, Rc<()>) {
    compose! {
        let value = call(Composable) container(11) with ctx(Providers + Slots) || {
            if let Some(number) = input {
                match number {
                    current if current > 2 => current + #Providers.binding::<Number>(),
                    _ => 0,
                }
            } else {
                1
            }
        };

        (value, remember [] { Rc::new(()) })
    }
}

#[test]
fn with_forwards_context_and_pattern_bindings_preserve_expression_results() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new();
    let first = slots.enter(|slots| patterns(Some(3), &providers, slots));
    let empty = slots.enter(|slots| patterns(None, &providers, slots));
    let guarded = slots.enter(|slots| patterns(Some(1), &providers, slots));
    assert_eq!((first.0, empty.0, guarded.0), (14, 1, 0));
    assert!(Rc::ptr_eq(&first.1, &empty.1));
    assert!(Rc::ptr_eq(&first.1, &guarded.1));
}

#[context(Providers + Slots)]
fn described_leaf(value: State, calls: Counter) -> (Option<u32>, u32) {
    calls.increment();
    let value = value.get();
    ((value != 0).then_some(value), value % 2)
}

#[context(Providers + Slots)]
fn described_branch(value: State, leaf_calls: Counter, calls: Counter) -> Node {
    compose! {
        node {
            calls.increment();
            let metadata = emit node_value_with_result { call(Composable) described_leaf(value, leaf_calls) };
            if metadata == 0 {
                emit call(Composable) output_item(0);
            }
        }
    }
}

#[test]
fn additional_node_results_invalidate_only_when_the_independent_result_changes() {
    let value = State::new(1);
    let leaf_calls = Counter::new();
    let branch_calls = Counter::new();
    let latest = Rc::new(RefCell::new(Vec::new()));
    let composition = {
        let value = value.clone();
        let leaf_calls = leaf_calls.clone();
        let branch_calls = branch_calls.clone();
        let latest = latest.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                let providers = slots.remember(ProviderMap::new);
                compose!(context { Providers: &providers, Slots: slots },
                    [value, leaf_calls, branch_calls, latest], {
                    let node =
                        call(Composable) described_branch(value.clone(), leaf_calls.clone(), branch_calls.clone());
                    restartable {
                        *latest.borrow_mut() = node.iter().collect::<Vec<_>>();
                    }
                });
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        for (next, expected, expected_branches) in
            [(3, &[3][..], 1), (4, &[4, 0][..], 2), (0, &[0][..], 2)]
        {
            value.set(next);

            recomposer.recompose();
            assert_eq!(&*latest.borrow(), expected);
            assert_eq!(branch_calls.get(), expected_branches);
        }
        assert_eq!(leaf_calls.get(), 4);
    });
}

#[context(Providers + Slots)]
fn collision_names(__okinawa_scrutinee: u32, __okinawa_providers: u32) -> u32 {
    compose! {
        let __okinawa_cases = match __okinawa_scrutinee {
            __okinawa_cases if __okinawa_cases > 0 => __okinawa_cases,
            _ => __okinawa_providers,
        };
        let mut total = __okinawa_cases;
        for __okinawa_entries in [2, 3] {
            key(__okinawa_entries) {
                let __okinawa_key = __okinawa_entries;
                total += __okinawa_key;
            }
        }
        reset(total) { __okinawa_providers + total }
    }
}

#[test]
fn generated_temporaries_do_not_shadow_user_bindings() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new();
    assert_eq!(
        slots.enter(|slots| collision_names(7, 11, &providers, slots)),
        23
    );
}

#[context(Providers + Slots)]
fn callback_value(value: u32) -> Callback {
    compose! {
        remember all { Callback::new(move |argument| argument + value) }
    }
}

#[test]
fn callback_identity_changes_only_when_its_captures_change() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new();
    let first = slots.enter(|slots| callback_value(1, &providers, slots));
    let same = slots.enter(|slots| callback_value(1, &providers, slots));
    let changed = slots.enter(|slots| callback_value(2, &providers, slots));
    assert!(first == same);
    assert!(first != changed);
    assert_eq!((first.call(10), changed.call(10)), (11, 12));
}

#[test]
fn automatic_inputs_reuse_results_when_a_rust_local_is_unchanged() {
    #[context(Slots)]
    fn render(raw: u32) -> [Rc<u32>; 3] {
        let value = raw / 2;
        compose! {
            [
                remember all { Rc::new(value) },
                restartable { Rc::new(value) },
                cached { Rc::new(value) },
            ]
        }
    }

    let input = State::new(2);
    let latest = Rc::new(RefCell::new(None));
    let composition = {
        let input = input.clone();
        let latest = latest.clone();
        let slots = TrackedSlotGroup::new();
        move || {
            let raw = input.get();
            *latest.borrow_mut() = Some(slots.enter(|slots| render(raw, slots)));
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        let first = latest.borrow_mut().take().unwrap();
        assert_eq!(first.each_ref().map(|value| **value), [1; 3]);

        input.set(3);
        recomposer.recompose();
        let same = latest.borrow_mut().take().unwrap();
        assert!(first.iter().zip(&same).all(|(a, b)| Rc::ptr_eq(a, b)));

        input.set(4);
        recomposer.recompose();
        let changed = latest.borrow_mut().take().unwrap();
        assert_eq!(changed.each_ref().map(|value| **value), [2; 3]);
        assert!(first.iter().zip(&changed).all(|(a, b)| !Rc::ptr_eq(a, b)));
    });
}

#[derive(Clone)]
struct Lifetimes(Rc<RefCell<Vec<(bool, u32)>>>);

impl PartialEq for Lifetimes {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

struct Observer(u32, Lifetimes);

#[derive(Clone)]
struct CachedResult(u32);

#[test]
fn cached_scopes_route_invalidations_and_validate_restartable_descendants() {
    let trigger = State::new(0);
    let direct = State::new(10);
    let nested = State::new(2);
    let shown = State::new(1);
    let root_calls = Counter::new();
    let owner_calls = Counter::new();
    let outer_calls = Counter::new();
    let inner_calls = Counter::new();
    let nested_calls = Counter::new();
    let latest = Counter::new();
    let events = Lifetimes(Rc::new(RefCell::new(Vec::new())));
    let composition = {
        let trigger = trigger.clone();
        let direct = direct.clone();
        let nested = nested.clone();
        let shown = shown.clone();
        let root_calls = root_calls.clone();
        let owner_calls = owner_calls.clone();
        let outer_calls = outer_calls.clone();
        let inner_calls = inner_calls.clone();
        let nested_calls = nested_calls.clone();
        let latest = latest.clone();
        let events = events.clone();
        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                root_calls.increment();
                compose!(context { Slots: slots },
                    [trigger, direct, nested, shown, owner_calls, outer_calls, inner_calls,
                        nested_calls, latest, events], {
                    restartable {
                        owner_calls.increment();
                        let _ = trigger.get();
                        if shown.get() != 0 {
                            let result = cached {
                                outer_calls.increment();
                                cached {
                                    inner_calls.increment();
                                    lifecycle [] {
                                        let id = 1;
                                        Observer(id, events)
                                    };
                                    let local = direct.get();
                                    let child = restartable {
                                        nested_calls.increment();
                                        nested.get() / 2
                                    };
                                    CachedResult(local + child)
                                }
                            };
                            latest.0.set(result.0);
                        }
                    }
                });
            });
        }
    };

    let counts = || {
        (
            root_calls.get(),
            owner_calls.get(),
            outer_calls.get(),
            inner_calls.get(),
            nested_calls.get(),
        )
    };
    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(latest.get(), 11);
        assert_eq!(counts(), (1, 1, 1, 1, 1));
        assert_eq!(&*events.0.borrow(), &[(true, 1)]);

        trigger.set(1);
        nested.set(3);
        recomposer.recompose();
        assert_eq!(latest.get(), 11);
        assert_eq!(counts(), (1, 2, 1, 1, 2));
        assert_eq!(&*events.0.borrow(), &[(true, 1)]);

        trigger.set(2);
        nested.set(4);
        recomposer.recompose();
        assert_eq!(latest.get(), 12);
        assert_eq!(counts(), (1, 3, 2, 2, 3));
        assert_eq!(&*events.0.borrow(), &[(true, 1)]);

        direct.set(20);
        recomposer.recompose();
        assert_eq!(latest.get(), 22);
        assert_eq!(counts(), (1, 4, 3, 3, 3));

        nested.set(6);
        recomposer.recompose();
        assert_eq!(latest.get(), 23);
        assert_eq!(counts(), (1, 5, 4, 4, 4));
        assert_eq!(&*events.0.borrow(), &[(true, 1)]);

        shown.set(0);
        recomposer.recompose();
        assert_eq!(&*events.0.borrow(), &[(true, 1), (false, 1)]);
        direct.set(30);
        nested.set(8);
        recomposer.recompose();
        assert_eq!(counts(), (1, 6, 4, 4, 4));

        shown.set(1);
        recomposer.recompose();
        assert_eq!(latest.get(), 34);
        assert_eq!(counts(), (1, 7, 5, 5, 5));
        assert_eq!(&*events.0.borrow(), &[(true, 1), (false, 1), (true, 1)]);
    });
}

#[context(Providers + Slots)]
fn keyed_observers(key: u32, initial: u32, events: Lifetimes, constructors: Counter) {
    compose! {
        lifecycle [] {
            constructors.increment();
            Observer(100 + initial, events.clone())
        };
        lifecycle [key] {
            constructors.increment();
            Observer(200 + initial, events.clone())
        };
        lifecycle all {
            constructors.increment();
            Observer(300 + key + initial, events)
        };
    }
}

#[test]
fn lifecycle_key_policies_control_construction_and_retire_removed_observers() {
    let input = ScopedRcState::<_, Events>::new((true, 1, 10, 0));
    let events = Lifetimes(Rc::new(RefCell::new(Vec::new())));
    let constructors = Counter::new();
    let composition = {
        let input = input.clone();
        let events = events.clone();
        let constructors = constructors.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                let (shown, key, initial, _) = input.get();
                let providers = slots.remember(ProviderMap::new);

                compose!(context { Providers: &providers, Slots: slots }, {
                    if shown {
                        call(Composable) keyed_observers(key, initial, events.clone(), constructors.clone());
                    }
                });
            });
        }
    };
    let active = || {
        let mut active = std::collections::BTreeSet::new();
        for &(activated, id) in events.0.borrow().iter() {
            if activated {
                assert!(active.insert(id));
            } else {
                assert!(active.remove(&id));
            }
        }
        active.into_iter().collect::<Vec<_>>()
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(constructors.get(), 3);
        assert_eq!(active(), [110, 210, 311]);

        for (next, expected_count, expected_active) in [
            ((true, 1, 10, 1), 3, vec![110, 210, 311]),
            ((true, 1, 20, 1), 4, vec![110, 210, 321]),
            ((true, 2, 20, 1), 6, vec![110, 220, 322]),
            ((false, 2, 20, 1), 6, vec![]),
            ((true, 2, 20, 1), 9, vec![120, 220, 322]),
        ] {
            input.set(next);
            recomposer.recompose();
            assert_eq!(constructors.get(), expected_count);
            assert_eq!(active(), expected_active);
        }
    });
    assert!(active().is_empty());
}

impl LifecycleObserver for Observer {
    fn on_activated(&mut self) {
        self.1.0.borrow_mut().push((true, self.0));
    }

    fn on_deactivated(&mut self) {
        self.1.0.borrow_mut().push((false, self.0));
    }
}

#[context(Providers + Slots)]
fn participant(number: u32, events: Lifetimes) {
    compose! {
        lifecycle [] {
            Observer(number, events)
        };
    }
}

#[context(Providers + Slots)]
fn lifetime_tree(visible: bool, key: u32, events: Lifetimes) {
    compose! {
        if visible {
            reset(key) {
                restartable { call(Composable) participant(key, events) };
            }
        }
    }
}

#[test]
fn cached_children_keep_lifecycle_and_reset_and_branch_removal_retire_them() {
    let visible = State::new(1);
    let trigger = State::new(0);
    let key = State::new(1);
    let events = Lifetimes(Rc::new(RefCell::new(Vec::new())));
    let composition = {
        let visible = visible.clone();
        let trigger = trigger.clone();
        let key = key.clone();
        let events = events.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                let _ = trigger.get();
                let providers = slots.remember(ProviderMap::new);

                lifetime_tree(
                    visible.get() != 0,
                    key.get(),
                    events.clone(),
                    &providers,
                    slots,
                );
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(&*events.0.borrow(), &[(true, 1)]);

        trigger.set(1);

        recomposer.recompose();
        assert_eq!(&*events.0.borrow(), &[(true, 1)]);

        for (next, expected) in [
            (2, vec![(true, 1), (false, 1), (true, 2)]),
            (
                1,
                vec![(true, 1), (false, 1), (true, 2), (false, 2), (true, 1)],
            ),
        ] {
            key.set(next);

            recomposer.recompose();
            assert_eq!(*events.0.borrow(), expected);
        }

        visible.set(0);

        recomposer.recompose();
        assert_eq!(events.0.borrow().last(), Some(&(false, 1)));
    });
}

#[context(Providers + Slots)]
fn supplied_context(first: u32, second: u32, calls: Counter) -> u32 {
    compose! {
        calls.increment();
        first + second + #Providers.binding::<Number>()
    }
}

fn argument(log: &RefCell<Vec<u32>>, value: u32) -> u32 {
    log.borrow_mut().push(value);
    value
}

#[test]
fn call_arguments_run_once_in_order_and_provider_changes_are_owned_inputs() {
    let trigger = State::new(0);
    let number = State::new(10);
    let calls = Counter::new();
    let log = Rc::new(RefCell::new(Vec::new()));
    let latest = Rc::new(Cell::new(0));
    let composition = {
        let trigger = trigger.clone();
        let number = number.clone();
        let calls = calls.clone();
        let log = log.clone();
        let latest = latest.clone();

        let root_slots = TrackedSlotGroup::new();
        move || {
            root_slots.enter(|slots| {
                let _ = trigger.get();
                let number = number.get();
                let providers = slots
                    .remember_keyed(number, || ProviderMap::new().with_binding::<Number>(number));

                let value = compose!(context { Providers: &providers, Slots: slots }, {
                    restartable (
                        first = argument(&log, 1),
                        second = argument(&log, 2),
                        calls = calls.clone(),
                    ) { call(Composable) supplied_context(first, second, calls) }
                });
                latest.set(value);
            });
        }
    };

    RcRecomposer::<Events>::start_with_observation(composition, |recomposer, ()| {
        assert_eq!(latest.get(), 13);

        trigger.set(1);

        recomposer.recompose();
        assert_eq!(calls.get(), 1, "same inputs reuse the cached calculation");
        assert_eq!(&*log.borrow(), &[1, 2, 1, 2]);

        number.set(20);

        recomposer.recompose();
        assert_eq!(calls.get(), 2);
        assert_eq!(latest.get(), 23);
        assert_eq!(&*log.borrow(), &[1, 2, 1, 2, 1, 2]);
    });
}

#[context(Providers + Slots)]
fn remembered_provider() -> Rc<u32> {
    compose! {
        remember all { Rc::new(#Providers.binding::<Number>()) }
    }
}

#[test]
fn remember_owns_the_provider_snapshot_and_keys_it_by_identity() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new().with_binding::<Number>(7);
    let first = slots.enter(|slots| remembered_provider(&providers, slots));
    let same = slots.enter(|slots| remembered_provider(&providers, slots));
    assert!(Rc::ptr_eq(&first, &same));

    let changed = providers.with_binding::<Number>(9);
    let next = slots.enter(|slots| remembered_provider(&changed, slots));
    assert_eq!(*next, 9);
    assert!(!Rc::ptr_eq(&first, &next));
    drop(providers);
    drop(changed);
    assert_eq!(*first, 7);
    assert_eq!(*next, 9);
}

#[context(Providers + Slots)]
fn scoped_container(value: u32) -> u32 {
    compose! {
        restartable { call(Composable) container(value) with ctx(Providers + Slots) || { #Providers.binding::<Number>() } }
    }
}

#[test]
fn with_inside_a_scope_receives_the_borrowed_owned_context() {
    let providers = ProviderMap::new();
    let root_slots = TrackedSlotGroup::new();
    RcRecomposer::<Events>::start_with_observation(
        move || root_slots.enter(|slots| scoped_container(7, &providers, slots)),
        |_, result| assert_eq!(result, 7),
    );
}

#[context(Providers + Slots)]
fn initially_captured(label: &str, make: impl FnOnce() -> u32) -> Rc<(String, u32)> {
    compose! {
        remember [] { Rc::new((label.to_owned(), make())) }
    }
}

#[test]
fn empty_keys_allow_borrowed_inputs_and_non_clone_once_constructors() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new();
    let initial = String::from("initial");
    let consumed = Box::new(41);
    let first =
        slots.enter(|slots| initially_captured(&initial, move || *consumed, &providers, slots));
    drop(initial);
    let same = slots.enter(|slots| {
        initially_captured(
            "changed",
            || panic!("cached constructor ran"),
            &providers,
            slots,
        )
    });
    assert!(Rc::ptr_eq(&first, &same));
    assert_eq!(&*same, &(String::from("initial"), 41));
}

#[context(Providers + Slots)]
fn explicitly_keyed(
    key: String,
    initial: &str,
    calls: &Cell<u32>,
) -> (String, Rc<(String, String)>) {
    let value = compose! {
        remember [key] {
            calls.set(calls.get() + 1);
            Rc::new((key, initial.to_owned()))
        }
    };
    (key, value)
}

#[test]
fn explicit_keys_ignore_other_captures_and_refresh_them_on_a_key_change() {
    let slots = SlotGroup::new();
    let providers = ProviderMap::new();
    let calls = Cell::new(0);
    let first =
        slots.enter(|slots| explicitly_keyed("one".into(), "initial", &calls, &providers, slots));
    let same =
        slots.enter(|slots| explicitly_keyed("one".into(), "ignored", &calls, &providers, slots));
    assert_eq!(
        first.0, "one",
        "key bindings remain available after remember"
    );
    assert!(Rc::ptr_eq(&first.1, &same.1));
    assert_eq!(&*same.1, &(String::from("one"), String::from("initial")));
    assert_eq!(calls.get(), 1);

    let changed =
        slots.enter(|slots| explicitly_keyed("two".into(), "current", &calls, &providers, slots));
    assert!(!Rc::ptr_eq(&first.1, &changed.1));
    assert_eq!(&*changed.1, &(String::from("two"), String::from("current")));
    assert_eq!(calls.get(), 2);
}
