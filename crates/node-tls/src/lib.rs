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
//!     assert_eq!(root.collect(), [7]);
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
use std::{
    fmt,
    hash::{
        Hash,
        Hasher,
    },
    marker::PhantomData,
};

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

    /// Observes the reachable tree in the current reactive scope.
    #[track_caller]
    pub fn collect(&self) -> Vec<T> {
        K::KEY.with(|listener| self.node.collect_with_listener(listener))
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
