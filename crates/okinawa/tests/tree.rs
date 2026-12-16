use okinawa::prelude::*;
use okinawa_lifecycle_tls::LifecycleObserverSlotGroupExt;
use otaru::prelude::context::{
    call,
    ctx,
    val,
    with_context,
};
use std::{
    cell::{
        Cell,
        RefCell,
    },
    rc::Rc,
};

type Node = ScopedNode<u32, DefaultChannel>;

fn children(node: &Node) -> Vec<Node> {
    let NodeContent::Children(children) = node.read() else {
        panic!("expected children");
    };
    children
}

#[test]
fn mapping_and_composition_rerun_only_the_affected_leaf() {
    let first = Node::new_uninitialized();
    let second = Node::new_uninitialized();
    let root = Node::new_uninitialized();
    DefaultChannel::KEY.set(&|_: RcStateEvent| {}, || {
        first.set_value(7);
        second.set_value(7);
        root.set_children([first.clone(), second.clone()]);
    });

    let factor = ScopedRcState::<_, DefaultChannel>::new(2);
    let mapped_values = Rc::new(RefCell::new(Vec::new()));
    let composed_values = Rc::new(RefCell::new(Vec::new()));
    let root_runs = Rc::new(Cell::new(0));
    let slots = TrackedSlotGroup::new();

    let composition = {
        let factor = factor.clone();
        let mapped_values = mapped_values.clone();
        let composed_values = composed_values.clone();
        let root_runs = root_runs.clone();
        move || {
            root_runs.set(root_runs.get() + 1);
            slots.enter(|slots| {
                let mapped_values = mapped_values.clone();
                let composed_values = composed_values.clone();
                compose!(context { Slots: slots }, {
                    let mapped: Node = call(Slots) root.map_leaves(factor.get(), ctx(Slots) move |value, factor| {
                        mapped_values.borrow_mut().push(value);
                        value * remember [factor] { factor }
                    });
                    call(Slots) mapped.compose_leaves((), ctx(Slots) move |value, ()| {
                        composed_values.borrow_mut().push(value);
                    });
                    mapped
                })
            })
        }
    };

    RcRecomposer::<DefaultChannel>::start_with_observation(composition, |recomposer, mapped| {
        assert_eq!(mapped_values.take(), [7, 7]);
        assert_eq!(composed_values.take(), [14, 14]);
        let original_children = children(&mapped);
        assert_ne!(original_children[0], original_children[1]);

        first.set_value(8);
        recomposer.recompose();
        assert_eq!(root_runs.get(), 1);
        assert_eq!(mapped_values.take(), [8]);
        assert_eq!(composed_values.take(), [16]);
        assert_eq!(mapped.iter().collect::<Vec<_>>(), [16, 14]);
        assert_eq!(children(&mapped), original_children);

        first.set_empty();
        recomposer.recompose();
        assert_eq!(root_runs.get(), 1);
        assert!(mapped_values.take().is_empty());
        assert!(composed_values.take().is_empty());
        assert_eq!(mapped.iter().collect::<Vec<_>>(), [14]);
        assert_eq!(children(&mapped), original_children);

        factor.set(3);
        recomposer.recompose();
        assert_eq!(root_runs.get(), 2);
        assert_eq!(mapped_values.take(), [7]);
        assert_eq!(composed_values.take(), [21]);
        assert_eq!(mapped.iter().collect::<Vec<_>>(), [21]);
        assert_eq!(children(&mapped), original_children);
    });
}

struct LeafLifetime(Rc<Cell<usize>>);

impl LifecycleObserver for LeafLifetime {
    fn on_deactivated(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn moving_a_node_preserves_slots_and_removal_retires_them() {
    let leaf = Node::new_uninitialized();
    let left = Node::new_uninitialized();
    let right = Node::new_uninitialized();
    let root = Node::new_uninitialized();
    DefaultChannel::KEY.set(&|_: RcStateEvent| {}, || {
        leaf.set_value(7);
        left.set_children([leaf.clone()]);
        right.set_empty();
        root.set_children([left.clone(), right.clone()]);
    });

    let created = Rc::new(Cell::new(0));
    let retired = Rc::new(Cell::new(0));
    let slots = TrackedSlotGroup::new();
    let composition = {
        let created = created.clone();
        let retired = retired.clone();
        move || {
            slots.enter(|slots| {
                let created = created.clone();
                let retired = retired.clone();
                with_context! { new { Slots: slots } {
                    call!(Slots, root.map_leaves((), ctx!(Slots, move |value, ()| {
                        val!(Slots).remember_occurred_lifecycle_observer(|| {
                            created.set(created.get() + 1);
                            LeafLifetime(retired.clone())
                        });
                        value
                    })))
                } }
            })
        }
    };

    RcRecomposer::<DefaultChannel>::start_with_observation(
        composition,
        |recomposer, mapped: Node| {
            let branches = children(&mapped);
            let original = children(&branches[0])[0].clone();

            for move_right in [true, false] {
                let (old_parent, new_parent) = if move_right {
                    (&left, &right)
                } else {
                    (&right, &left)
                };
                old_parent.set_empty();
                new_parent.set_children([leaf.clone()]);
                recomposer.recompose();
                let index = usize::from(move_right);
                assert_eq!(
                    children(&branches[index]).as_slice(),
                    std::slice::from_ref(&original)
                );
                assert!(matches!(branches[1 - index].read(), NodeContent::Empty));
                assert_eq!(created.get(), 1);
                assert_eq!(retired.get(), 0);
            }

            left.set_empty();
            recomposer.recompose();
            assert_eq!(retired.get(), 1);

            left.set_children([leaf.clone()]);
            recomposer.recompose();
            assert_ne!(children(&branches[0]), [original]);
            assert_eq!(created.get(), 2);
            assert_eq!(retired.get(), 1);
        },
    );
    assert_eq!(retired.get(), 2);
}

#[derive(Clone, PartialEq)]
enum Snapshot {
    Root(Vec<Self>),
    Leaf { id: u32, value: u32 },
}

impl ReactiveTreeNode for Snapshot {
    type Key = Option<u32>;
    type Value = u32;
    type Children = Vec<Self>;

    fn key(&self) -> Self::Key {
        match self {
            Self::Root(_) => None,
            Self::Leaf { id, .. } => Some(*id),
        }
    }

    fn read(&self) -> NodeContent<Self::Children, Self::Value> {
        match self {
            Self::Root(children) => NodeContent::Children(children.clone()),
            Self::Leaf { value, .. } => NodeContent::Leaf(*value),
        }
    }
}

#[test]
fn a_new_snapshot_with_the_same_key_updates_the_existing_scope() {
    let snapshot = |value| {
        Snapshot::Root(vec![
            Snapshot::Leaf { id: 1, value },
            Snapshot::Leaf { id: 2, value: 7 },
        ])
    };
    let input = ScopedRcState::<_, DefaultChannel>::new(snapshot(7));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let slots = TrackedSlotGroup::new();
    let composition = {
        let input = input.clone();
        let seen = seen.clone();
        move || {
            slots.enter(|slots| {
                let seen = seen.clone();
                with_context! { new { Slots: slots } {
                    call!(Slots, input.get().map_leaves((), ctx!(Slots, move |value, ()| {
                        seen.borrow_mut().push(value);
                        value
                    })))
                } }
            })
        }
    };

    RcRecomposer::<DefaultChannel>::start_with_observation(
        composition,
        |recomposer, mapped: Node| {
            let handles = children(&mapped);
            assert_eq!(seen.take(), [7, 7]);
            input.set(snapshot(8));
            recomposer.recompose();
            assert_eq!(seen.take(), [8]);
            assert_eq!(children(&mapped), handles);
            assert_eq!(mapped.iter().collect::<Vec<_>>(), [8, 7]);
        },
    );
}
