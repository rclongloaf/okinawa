use okinawa_node_tls::{
    ScopedNode,
    ScopedNodeValue,
};
use okinawa_rc_state_tls::RcStateChannel;
use okinawa_scope_slots_tls::RecomposeScopeSlotGroupExt;
use okinawa_slots::SlotGroupSession;
#[doc(hidden)]
pub use otaru_protocol as __protocol;

/// Publishes a calculation's value into a node remembered inside its own scope.
#[doc(hidden)]
pub fn node<I, T, K>(
    slots: &mut SlotGroupSession,
    input: I,
    calculation: fn(I, &mut SlotGroupSession) -> ScopedNodeValue<T, K>,
) -> ScopedNode<T, K>
where
    I: Clone + PartialEq + 'static,
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    slots.remember_called_recompose_scope(input, move |input, slots| {
        let output = slots.remember(ScopedNode::new_uninitialized);
        let value = calculation(input, slots);

        output.set(value);

        output
    })
}

type NodeCalculationWithResult<I, T, K, R> =
    fn(I, &mut SlotGroupSession) -> (ScopedNodeValue<T, K>, R);

/// Publishes the node value and caches the independent additional result.
#[doc(hidden)]
pub fn node_with_result<I, T, K, R>(
    slots: &mut SlotGroupSession,
    input: I,
    calculation: NodeCalculationWithResult<I, T, K, R>,
) -> (ScopedNode<T, K>, R)
where
    I: Clone + PartialEq + 'static,
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
    R: Clone + PartialEq + 'static,
{
    slots.remember_called_recompose_scope(input, move |input, slots| {
        let output = slots.remember(ScopedNode::new_uninitialized);
        let (value, result) = calculation(input, slots);

        output.set(value);

        (output, result)
    })
}

#[doc(hidden)]
#[derive(Default)]
pub enum NodeChildren<T: Clone + PartialEq + 'static, K: RcStateChannel> {
    #[default]
    Empty,
    Child(ScopedNode<T, K>),
    Children(Vec<ScopedNode<T, K>>),
}

impl<T: Clone + PartialEq + 'static, K: RcStateChannel> NodeChildren<T, K> {
    pub fn push(&mut self, child: ScopedNode<T, K>) {
        *self = match std::mem::take(self) {
            Self::Empty => Self::Child(child),
            Self::Child(first) => Self::Children(vec![first, child]),
            Self::Children(mut children) => {
                children.push(child);
                Self::Children(children)
            }
        };
    }

    pub fn finish(self) -> ScopedNodeValue<T, K> {
        match self {
            Self::Empty => ScopedNodeValue::empty(),
            Self::Child(child) => ScopedNodeValue::children([child]),
            Self::Children(children) => ScopedNodeValue::children(children),
        }
    }
}

#[doc(hidden)]
pub trait IntoEmittedChild<T: Clone + PartialEq + 'static, K: RcStateChannel> {
    type Result;

    fn emit(self, children: &mut NodeChildren<T, K>) -> Self::Result;
}

impl<T: Clone + PartialEq + 'static, K: RcStateChannel> IntoEmittedChild<T, K>
    for ScopedNode<T, K>
{
    type Result = ();

    fn emit(self, children: &mut NodeChildren<T, K>) {
        children.push(self);
    }
}

impl<T: Clone + PartialEq + 'static, K: RcStateChannel, R> IntoEmittedChild<T, K>
    for (ScopedNode<T, K>, R)
{
    type Result = R;

    fn emit(self, children: &mut NodeChildren<T, K>) -> R {
        let (child, result) = self;
        children.push(child);
        result
    }
}

#[doc(hidden)]
pub fn optional_value<T, K>(value: Option<T>) -> ScopedNodeValue<T, K>
where
    T: Clone + PartialEq + 'static,
    K: RcStateChannel,
{
    match value {
        Some(value) => ScopedNodeValue::value(value),
        None => ScopedNodeValue::empty(),
    }
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_node_body {
    (context $env:tt payload { children [$children:ident] body $body:tt }) => {{
        let mut $children = $crate::NodeChildren::Empty;
        let () = $crate::__protocol::render! { context $env plan $body };
        $children.finish()
    }};
    (context $env:tt payload { children_with_result [$children:ident] body $body:tt }) => {{
        let mut $children = $crate::NodeChildren::Empty;
        let __result = $crate::__protocol::render! { context $env plan $body };
        ($children.finish(), __result)
    }};
    (context $env:tt payload { value body $body:tt }) => {
        $crate::optional_value($crate::__protocol::render! { context $env plan $body })
    };
    (context $env:tt payload { value_with_result body $body:tt }) => {{
        let (__value, __result) = $crate::__protocol::render! { context $env plan $body };
        ($crate::optional_value(__value), __result)
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __okinawa_emit_child {
    (context $env:tt payload { children [$children:ident] value $value:tt }) => {{
        #[allow(unused_braces)]
        let __child = $crate::__protocol::render! { context $env plan $value };
        $crate::IntoEmittedChild::emit(__child, &mut $children)
    }};
}
