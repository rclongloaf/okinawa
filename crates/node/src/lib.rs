//! Producer-filled output nodes with explicit, observed collection of their items.

#![forbid(unsafe_code)]

use okinawa_rc_state::{
    LateRcState,
    RcStateKey,
    RcStateListener,
};
use std::{
    collections::HashSet,
    fmt,
    hash::{
        Hash,
        Hasher,
    },
    rc::Rc,
};

/// A node's current value or ordered links to child states.
#[derive(Clone, Debug)]
pub enum NodeValue<T>
where
    T: Clone + PartialEq + 'static,
{
    Empty,
    Value(T),
    Child(Node<T>),
    Children(Rc<[Node<T>]>),
}

impl<T> NodeValue<T>
where
    T: Clone + PartialEq + 'static,
{
    /// Links child nodes in order, allocating a list only for multiple children.
    pub fn children(children: impl IntoIterator<Item = Node<T>>) -> Self {
        let mut children = children.into_iter();
        let Some(first) = children.next() else {
            return Self::Empty;
        };
        let Some(second) = children.next() else {
            return Self::Child(first);
        };
        Self::Children([first, second].into_iter().chain(children).collect())
    }
}

impl<T> PartialEq for NodeValue<T>
where
    T: Clone + PartialEq + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty) => true,
            (Self::Value(a), Self::Value(b)) => a == b,
            (Self::Child(a), Self::Child(b)) => a == b,
            (Self::Children(a), Self::Children(b)) => Rc::ptr_eq(a, b) || a == b,
            (Self::Empty, Self::Children(children)) | (Self::Children(children), Self::Empty) => {
                children.is_empty()
            }
            (Self::Child(child), Self::Children(children))
            | (Self::Children(children), Self::Child(child)) => {
                children.as_ref() == std::slice::from_ref(child)
            }
            _ => false,
        }
    }
}

impl<T> Eq for NodeValue<T> where T: Clone + Eq + 'static {}

/// A stable output channel allocated by the caller and filled by a producer.
/// Its identity can be linked before its value exists. Collection reads all
/// reachable nodes directly without calling their producers or parent scopes.
pub struct Node<T>
where
    T: Clone + PartialEq + 'static,
{
    state: LateRcState<NodeValue<T>>,
}

impl<T> Node<T>
where
    T: Clone + PartialEq + 'static,
{
    pub fn new(value: NodeValue<T>) -> Self {
        Self {
            state: LateRcState::new_with_value(value),
        }
    }

    pub fn new_uninitialized() -> Self {
        Self {
            state: LateRcState::new(),
        }
    }

    pub fn key(&self) -> RcStateKey {
        self.state.key()
    }

    #[track_caller]
    pub fn get_with_listener(&self, listener: &dyn RcStateListener) -> NodeValue<T> {
        self.state.get_with_listener(listener)
    }

    pub fn set_with_listener(&self, value: NodeValue<T>, listener: &dyn RcStateListener) {
        self.state.set_with_listener(value, listener);
    }

    /// Collects ordered items after all producers have run or validated caches.
    /// Reports each visited state to the listener; no scopes/lifecycles are used.
    /// Repeated DAG links repeat their output, ancestor cycles panic.
    /// Time O(visited nodes/items), traversal storage O(depth), plus the output.
    #[track_caller]
    pub fn collect_with_listener(&self, listener: &dyn RcStateListener) -> Vec<T> {
        struct Branch<T>
        where
            T: Clone + PartialEq + 'static,
        {
            children: Rc<[Node<T>]>,
            next: usize,
            depth: usize,
        }

        let mut output = Vec::new();
        let mut branches = Vec::<Branch<T>>::new();
        let mut ancestors = Vec::new();
        let mut active = HashSet::new();
        let mut node = self.clone();

        loop {
            let key = node.key();
            assert!(
                !active.contains(&key),
                "okinawa_node.contract: output node cycle"
            );

            let child = match node.get_with_listener(listener) {
                NodeValue::Empty => None,
                NodeValue::Value(item) => {
                    output.push(item);
                    None
                }
                NodeValue::Child(child) => Some(child),
                NodeValue::Children(children) => {
                    let first = children.first().cloned();
                    if children.len() > 1 {
                        branches.push(Branch {
                            children,
                            next: 1,
                            depth: ancestors.len() + 1,
                        });
                    }
                    first
                }
            };

            if let Some(child) = child {
                active.insert(key.clone());
                ancestors.push(key);
                node = child;
                continue;
            }

            // Only nodes with remaining siblings need a traversal frame.
            loop {
                let Some(branch) = branches.last_mut() else {
                    return output;
                };
                for ancestor in ancestors.drain(branch.depth..) {
                    active.remove(&ancestor);
                }
                if let Some(child) = branch.children.get(branch.next) {
                    branch.next += 1;
                    node = child.clone();
                    break;
                }
                branches.pop();
            }
        }
    }
}

impl<T> Clone for Node<T>
where
    T: Clone + PartialEq + 'static,
{
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
        }
    }
}

impl<T> PartialEq for Node<T>
where
    T: Clone + PartialEq + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state
    }
}

impl<T> Eq for Node<T> where T: Clone + PartialEq + 'static {}

impl<T> Hash for Node<T>
where
    T: Clone + PartialEq + 'static,
{
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        self.state.hash(hasher);
    }
}

impl<T> fmt::Debug for Node<T>
where
    T: Clone + PartialEq + 'static,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Node").field(&self.state).finish()
    }
}
