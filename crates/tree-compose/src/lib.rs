//! Incremental mapping and composition of reactive trees.

#![forbid(unsafe_code)]

use std::{
    cell::RefCell,
    collections::HashMap,
    hash::Hash,
    rc::{
        Rc,
        Weak,
    },
};

use okinawa_dsl_keys::Slots;
use okinawa_dsl_macros::Slots;
use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
};
use okinawa_lifecycle_tls::LifecycleOccurrenceExt;
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_slots_tls::RestartableScopeSlotsExt;
use okinawa_scope_tls::RestartableScopeExt;
use okinawa_slots::SlotGroupSession;
use okinawa_tree::{
    NodeContent,
    ReactiveTreeNode,
    ReactiveTreeOutput,
};
use otaru_context::{
    context,
    ctx_args,
    val,
};

/// Incremental leaf operations available on every reactive tree node.
///
/// Pass the active `Slots` with `call!(Slots, node.map_leaves(...))` in Rust or
/// `call(Slots) node.map_leaves(...)` in a DSL block. Each callback receives the
/// session of its own leaf scope.
pub trait ReactiveTreeNodeExt: ReactiveTreeNode {
    /// Maps the leaves of an observed tree into a new tree of state-backed nodes.
    ///
    /// Each input node has a restartable scope and a stable output handle. Changes
    /// to a leaf update its output state and preserve the parent's child links.
    ///
    /// Call inside a composition with the source and output listeners installed.
    /// Each slot position retains its first callback until the root key changes.
    /// Pass changing callback data through `input`. Moves within the tree preserve
    /// node slots. Removed nodes retire at the end of the pass.
    ///
    /// ```
    /// use okinawa_dsl_keys::Slots;
    /// use okinawa_dsl_macros::Slots;
    /// use okinawa_tree::{ReactiveTreeNode, ReactiveTreeOutput};
    /// use okinawa_tree_compose::ReactiveTreeNodeExt;
    /// use otaru_context::{call, context, ctx};
    ///
    /// #[context(Slots)]
    /// fn doubled<N, O>(root: &N) -> O
    /// where
    ///     N: ReactiveTreeNode<Value = u32>,
    ///     O: ReactiveTreeOutput<Value = u32>,
    /// {
    ///     call!(Slots, root.map_leaves(2, ctx!(Slots, |value, factor| value * factor)))
    /// }
    /// ```
    #[context(Slots)]
    fn map_leaves<I, O>(
        &self,
        input: I,
        map: ctx_args!(Slots, impl Fn(Self::Value, I) -> O::Value + 'static),
    ) -> O
    where
        I: Clone + PartialEq + 'static,
        O: ReactiveTreeOutput,
    {
        traverse(self, val!(Slots), input, map, |slots| {
            slots.remember(O::new_uninitialized)
        })
    }

    /// Runs a composition for each leaf without creating an output tree.
    ///
    /// Each input node has a restartable scope. The traversal retains scopes and
    /// slots across calls. The callback and input follow the same rules as in
    /// [`Self::map_leaves`].
    #[context(Slots)]
    fn compose_leaves<I>(
        &self,
        input: I,
        compose: ctx_args!(Slots, impl Fn(Self::Value, I) + 'static),
    ) where
        I: Clone + PartialEq + 'static,
    {
        traverse(self, val!(Slots), input, compose, |_| NoOutput);
    }
}

impl<N: ReactiveTreeNode> ReactiveTreeNodeExt for N {}

#[derive(Clone, PartialEq)]
struct NoOutput;

impl ReactiveTreeOutput for NoOutput {
    type Value = ();

    fn new_uninitialized() -> Self {
        Self
    }

    fn publish(&self, _: NodeContent<impl IntoIterator<Item = Self>, Self::Value>) {}
}

type ScopeRegistry<K, I, O> = RefCell<HashMap<K, RestartableScopeHolder<I, O>>>;
type NodeScopes<N, I, O> = ScopeRegistry<<N as ReactiveTreeNode>::Key, (N, I), O>;

fn traverse<N, I, O, F>(
    root: &N,
    slots: &mut SlotGroupSession,
    input: I,
    leaf: F,
    make_output: fn(&mut SlotGroupSession) -> O,
) -> O
where
    N: ReactiveTreeNode,
    I: Clone + PartialEq + 'static,
    O: ReactiveTreeOutput,
    F: Fn(N::Value, I, &mut SlotGroupSession) -> O::Value + 'static,
{
    let (registry, leaf) = slots.remember_keyed(root.key(), || {
        (Rc::new(ScopeRegistry::default()), Rc::new(leaf))
    });

    call_node(root.clone(), input, &registry, &leaf, make_output)
}

fn call_node<N, I, O, F>(
    node: N,
    input: I,
    registry: &Rc<NodeScopes<N, I, O>>,
    leaf: &Rc<F>,
    make_output: fn(&mut SlotGroupSession) -> O,
) -> O
where
    N: ReactiveTreeNode,
    I: Clone + PartialEq + 'static,
    O: ReactiveTreeOutput,
    F: Fn(N::Value, I, &mut SlotGroupSession) -> O::Value + 'static,
{
    let key = node.key();
    let retained = registry.borrow().get(&key).cloned();
    let scope = retained.unwrap_or_else(|| {
        let weak = Rc::downgrade(registry);
        let lifetime = LifecycleObserverHolder::new(RegistryEntry {
            registry: weak.clone(),
            key: key.clone(),
        });
        let leaf = leaf.clone();

        let scope = RestartableScopeHolder::new_with_slots(move |(node, input): (N, I), slots| {
            lifetime.occur();
            let output = make_output(slots);

            let content = match node.read() {
                NodeContent::Empty => NodeContent::Empty,
                NodeContent::Leaf(value) => NodeContent::Leaf(leaf(value, input, slots)),
                NodeContent::Children(children) => {
                    let registry = weak
                        .upgrade()
                        .expect("tree registry must outlive its scopes");
                    // Visit every child before handing its output to the backend.
                    // The zero-sized outputs of compose_leaves need no heap storage.
                    let children: Vec<_> = children
                        .into_iter()
                        .map(|child| call_node(child, input.clone(), &registry, &leaf, make_output))
                        .collect();
                    NodeContent::Children(children)
                }
            };

            output.publish(content);
            output
        });

        registry.borrow_mut().insert(key, scope.clone());
        scope
    });

    scope.call((node, input))
}

struct RegistryEntry<K, I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    registry: Weak<ScopeRegistry<K, I, O>>,
    key: K,
}

impl<K, I, O> RegistryEntry<K, I, O>
where
    K: Eq + Hash,
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn retire(&self) {
        if let Some(registry) = self.registry.upgrade() {
            let retired = registry.borrow_mut().remove(&self.key);

            // Dropping captures can run user code.
            drop(retired);
        }
    }
}

impl<K, I, O> LifecycleObserver for RegistryEntry<K, I, O>
where
    K: Eq + Hash + 'static,
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn on_deactivated(&mut self) {
        self.retire();
    }

    fn on_activation_cancelled(&mut self) {
        self.retire();
    }
}
