//! Node contracts for traversing observed trees.

#![forbid(unsafe_code)]
#![no_std]

use core::hash::Hash;

/// The current contents of one node.
pub enum NodeContent<C, V> {
    Empty,
    Children(C),
    Leaf(V),
}

/// A handle to a single node in an observed tree.
///
/// Each key occurs once per tree. A node keeps its key when moved to another
/// parent. Handle equality determines whether a retained scope has a new
/// input, so it must distinguish changed snapshots that share a key.
pub trait ReactiveTreeNode: Clone + PartialEq + 'static {
    type Key: Clone + Eq + Hash + 'static;
    type Value: 'static;
    type Children: IntoIterator<Item = Self>;

    /// Returns the node's identity without reading its contents.
    fn key(&self) -> Self::Key;

    /// Observes this node and returns its value or its immediate child handles.
    fn read(&self) -> NodeContent<Self::Children, Self::Value>;
}

/// A state-backed handle published by an incremental tree calculation.
///
/// Equality compares handle identity. Changes to values and child links are
/// published through the handle's storage.
pub trait ReactiveTreeOutput: Clone + PartialEq + 'static {
    type Value: 'static;

    /// Allocates a handle for a new node.
    fn new_uninitialized() -> Self;

    /// Publishes a node's current contents after its children have run.
    fn publish(&self, content: NodeContent<impl IntoIterator<Item = Self>, Self::Value>);
}
