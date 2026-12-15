//! Output nodes and node values with one statically fixed observation channel.
//!
//! ```
//! use okinawa_node_tls::{ScopedNode, ScopedNodeValue};
//! use okinawa_rc_state::{RcStateEvent, RcStateListener};
//! use okinawa_rc_state_tls::RcStateChannel;
//! use typed_tls::{TlsKey, typed_tls};
//!
//! typed_tls!(Events: dyn RcStateListener);
//! impl RcStateChannel for Events {}
//!
//! let leaf = ScopedNode::<u32, Events>::new_uninitialized();
//! let root = ScopedNode::<u32, Events>::new_uninitialized();
//!
//! Events::KEY.set(&|_: RcStateEvent| {}, || {
//!     root.set_children([leaf.clone()]); // linking does not read an unset leaf
//!     leaf.set(ScopedNodeValue::value(7));
//!
//!     assert_eq!(root.iter().collect::<Vec<_>>(), [7]);
//! });
//! ```
//!
//! Different observation channels cannot be linked by the scoped API:
//!
//! ```compile_fail,E0271
//! use okinawa_node_tls::ScopedNode;
//! use okinawa_rc_state::RcStateListener;
//! use okinawa_rc_state_tls::RcStateChannel;
//! use typed_tls::typed_tls;
//!
//! typed_tls!(A: dyn RcStateListener);
//! impl RcStateChannel for A {}
//! typed_tls!(B: dyn RcStateListener);
//! impl RcStateChannel for B {}
//!
//! let root = ScopedNode::<u32, A>::new_uninitialized();
//! let child = ScopedNode::<u32, B>::new_uninitialized();
//!
//! root.set_children([child]);
//! ```

#![forbid(unsafe_code)]

use okinawa_node::{
    Node,
    NodeValue,
};
use okinawa_rc_state_tls::RcStateChannel;
use okinawa_tree::{
    NodeContent,
    ReactiveTreeNode,
    ReactiveTreeOutput,
};
use std::{
    fmt,
    hash::{
        Hash,
        Hasher,
    },
    iter::FusedIterator,
    marker::PhantomData,
};

/// Iterates over a raw [`Node`] through a selected TLS observation channel.
pub trait NodeExt<T>
where
    T: Clone + PartialEq + 'static,
{
    /// Reports each read to the listener installed under `K` when it occurs.
    fn iter<K: RcStateChannel>(&self) -> impl FusedIterator<Item = T> + use<Self, T, K>;
}

impl<T> NodeExt<T> for Node<T>
where
    T: Clone + PartialEq + 'static,
{
    fn iter<K: RcStateChannel>(&self) -> impl FusedIterator<Item = T> + use<T, K> {
        self.iter_with_listener(&|event| K::KEY.with(|listener| listener.on_state_event(event)))
    }
}

/// A node value whose child handles are constrained to observation channel K.
pub struct ScopedNodeValue<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    value: NodeValue<T>,
    channel: PhantomData<fn() -> K>,
}

impl<T, K> ScopedNodeValue<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    pub fn empty() -> Self {
        Self {
            value: NodeValue::Empty,
            channel: PhantomData,
        }
    }

    pub fn value(value: T) -> Self {
        Self {
            value: NodeValue::Value(value),
            channel: PhantomData,
        }
    }

    pub fn children(children: impl IntoIterator<Item = ScopedNode<T, K>>) -> Self {
        Self {
            value: NodeValue::children(children.into_iter().map(|child| child.node)),
            channel: PhantomData,
        }
    }
}

/// A producer-filled output node using the RcState listener installed under K.
#[must_use = "attach the node with `emit` or keep its handle"]
pub struct ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    node: Node<T>,
    channel: PhantomData<fn() -> K>,
}

impl<T, K> ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    pub fn new_uninitialized() -> Self {
        Self {
            node: Node::new_uninitialized(),
            channel: PhantomData,
        }
    }

    #[track_caller]
    pub fn set(&self, value: ScopedNodeValue<T, K>) {
        K::KEY.with(|listener| self.node.set_with_listener(value.value, listener));
    }

    #[track_caller]
    pub fn set_empty(&self) {
        self.set(ScopedNodeValue::empty());
    }

    #[track_caller]
    pub fn set_value(&self, value: T) {
        self.set(ScopedNodeValue::value(value));
    }

    /// Links identities only; this never reads the child nodes' current values.
    #[track_caller]
    pub fn set_children(&self, children: impl IntoIterator<Item = Self>) {
        self.set(ScopedNodeValue::children(children));
    }

    /// Observes this node and returns its current value or immediate children.
    ///
    /// Child values are read separately through their handles.
    #[track_caller]
    pub fn read(&self) -> NodeContent<Vec<Self>, T> {
        let value = K::KEY.with(|listener| self.node.get_with_listener(listener));
        let scoped = |node| Self {
            node,
            channel: PhantomData,
        };

        match value {
            NodeValue::Empty => NodeContent::Empty,
            NodeValue::Value(value) => NodeContent::Leaf(value),
            NodeValue::Child(node) => NodeContent::Children(vec![scoped(node)]),
            NodeValue::Children(nodes) => {
                NodeContent::Children(nodes.iter().cloned().map(scoped).collect())
            }
        }
    }

    /// Yields leaf values in child order and observes each node when it is visited.
    ///
    /// Consume the iterator inside the reactive scope that should observe the tree.
    pub fn iter(&self) -> impl FusedIterator<Item = T> + use<T, K> {
        self.node.iter::<K>()
    }
}

impl<T, K> ReactiveTreeNode for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    type Key = Self;
    type Value = T;
    type Children = Vec<Self>;

    fn key(&self) -> Self::Key {
        self.clone()
    }

    #[track_caller]
    fn read(&self) -> NodeContent<Self::Children, Self::Value> {
        ScopedNode::read(self)
    }
}

impl<T, K> ReactiveTreeOutput for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    type Value = T;

    fn new_uninitialized() -> Self {
        ScopedNode::new_uninitialized()
    }

    fn publish(&self, content: NodeContent<impl IntoIterator<Item = Self>, Self::Value>) {
        match content {
            NodeContent::Empty => self.set_empty(),
            NodeContent::Children(children) => self.set_children(children),
            NodeContent::Leaf(value) => self.set_value(value),
        }
    }
}

impl<T, K> Clone for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn clone(&self) -> Self {
        Self {
            node: self.node.clone(),
            channel: PhantomData,
        }
    }
}

impl<T, K> PartialEq for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node
    }
}

impl<T, K> Eq for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
}

impl<T, K> Hash for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        self.node.hash(hasher);
    }
}

impl<T, K> fmt::Debug for ScopedNode<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ScopedNode").field(&self.node).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::ScopedNode;
    use okinawa_rc_state::{
        RcStateEvent,
        RcStateListener,
    };
    use okinawa_rc_state_tls::RcStateChannel;
    use std::cell::Cell;
    use typed_tls::{
        TlsKey,
        typed_tls,
    };

    typed_tls!(Events: dyn RcStateListener);
    impl RcStateChannel for Events {}

    #[test]
    fn iter_observes_only_visited_nodes_through_the_active_listener() {
        type NumberNode = ScopedNode<u32, Events>;
        let root = NumberNode::new_uninitialized();
        let branch = NumberNode::new_uninitialized();
        let first = NumberNode::new_uninitialized();
        let empty = NumberNode::new_uninitialized();
        let later = NumberNode::new_uninitialized();
        let ignore = |_: RcStateEvent| {};
        Events::KEY.set(&ignore, || {
            first.set_value(7);
            branch.set_children([first]);
            empty.set_empty();
            root.set_children([branch, empty, later.clone()]);
        });

        let mut values = root.iter();
        let first_reads = Cell::new(0);
        let first_listener = |event| {
            if matches!(event, RcStateEvent::Read(_)) {
                first_reads.set(first_reads.get() + 1);
            }
        };
        assert_eq!(Events::KEY.set(&first_listener, || values.next()), Some(7));
        assert_eq!(first_reads.get(), 3);

        Events::KEY.set(&ignore, || later.set_value(11));
        let remaining_reads = Cell::new(0);
        let remaining_listener = |event| {
            if matches!(event, RcStateEvent::Read(_)) {
                remaining_reads.set(remaining_reads.get() + 1);
            }
        };
        assert_eq!(
            Events::KEY.set(&remaining_listener, || values.next()),
            Some(11)
        );
        assert_eq!(first_reads.get(), 3);
        assert_eq!(remaining_reads.get(), 2);
        assert_eq!(values.next(), None);
        assert_eq!(values.next(), None);
    }
}
