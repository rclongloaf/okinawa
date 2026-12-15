use okinawa_dsl_keys::Slots;
use okinawa_dsl_macros::Slots;
use okinawa_rc_recomposer::RcRecomposer;
use okinawa_rc_state_tls::ScopedRcState;
use okinawa_rc_state_tls_default::DefaultChannel;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
use okinawa_tree::{
    NodeContent,
    ReactiveTreeNode,
    ReactiveTreeOutput,
};
use okinawa_tree_compose::ReactiveTreeNodeExt;
use otaru_context::{
    call,
    ctx,
    val,
    with_context,
};

#[derive(Clone, PartialEq, Eq, Hash)]
struct TestNode(ScopedRcState<Contents, DefaultChannel>);

#[derive(Clone, PartialEq)]
enum Contents {
    Empty,
    Children(Vec<TestNode>),
    Leaf(u32),
}

impl ReactiveTreeNode for TestNode {
    type Key = Self;
    type Value = u32;
    type Children = Vec<Self>;

    fn key(&self) -> Self::Key {
        self.clone()
    }

    fn read(&self) -> NodeContent<Self::Children, Self::Value> {
        match self.0.get() {
            Contents::Empty => NodeContent::Empty,
            Contents::Children(children) => NodeContent::Children(children),
            Contents::Leaf(value) => NodeContent::Leaf(value),
        }
    }
}

impl ReactiveTreeOutput for TestNode {
    type Value = u32;

    fn new_uninitialized() -> Self {
        Self(ScopedRcState::new(Contents::Empty))
    }

    fn publish(&self, content: NodeContent<impl IntoIterator<Item = Self>, Self::Value>) {
        let value = match content {
            NodeContent::Empty => Contents::Empty,
            NodeContent::Children(children) => Contents::Children(children.into_iter().collect()),
            NodeContent::Leaf(value) => Contents::Leaf(value),
        };
        self.0.set(value);
    }
}

#[test]
fn maps_between_custom_tree_handles() {
    let leaf = TestNode(ScopedRcState::new(Contents::Leaf(7)));
    let root = TestNode(ScopedRcState::new(Contents::Children(vec![leaf.clone()])));
    let slots = TrackedSlotGroup::new();

    RcRecomposer::<DefaultChannel>::start_with_observation(
        move || {
            slots.enter(|slots| {
                with_context! { new { Slots: slots } {
                    call!(Slots, root.map_leaves(2, ctx!(Slots, |value, factor| {
                        value * val!(Slots).remember(|| factor)
                    })))
                } }
            })
        },
        |recomposer, mapped: TestNode| {
            let NodeContent::Children(children) = mapped.read() else {
                panic!("expected children");
            };
            assert!(matches!(children[0].read(), NodeContent::Leaf(14)));

            leaf.0.set(Contents::Leaf(8));
            recomposer.recompose();

            assert!(matches!(children[0].read(), NodeContent::Leaf(16)));
            let NodeContent::Children(current) = mapped.read() else {
                panic!("expected children");
            };
            assert!(current == children);
        },
    );
}
