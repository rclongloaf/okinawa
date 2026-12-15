use okinawa_node::{
    Node,
    NodeValue,
};
use okinawa_rc_state::RcStateEvent;
use std::{
    cell::RefCell,
    panic::{
        AssertUnwindSafe,
        catch_unwind,
    },
    rc::Rc,
};

#[test]
fn links_can_precede_values_and_collection_observes_every_node_directly() {
    let leaf = Node::<u32>::new_uninitialized();
    let branch = Node::new(NodeValue::children([leaf.clone()]));
    let root = Node::new(NodeValue::children([branch.clone()]));
    let reads = Rc::new(RefCell::new(Vec::new()));
    let reads_in = reads.clone();
    let listener = move |event| {
        if let RcStateEvent::Read(key) = event {
            reads_in.borrow_mut().push(key);
        }
    };

    assert!(
        catch_unwind(AssertUnwindSafe(|| root
            .iter_with_listener(&listener)
            .collect::<Vec<_>>()))
        .is_err()
    );

    leaf.set_with_listener(NodeValue::Value(7), &listener);
    reads.borrow_mut().clear();

    assert_eq!(root.iter_with_listener(&listener).collect::<Vec<_>>(), [7]);
    assert_eq!(&*reads.borrow(), &[root.key(), branch.key(), leaf.key()]);

    leaf.set_with_listener(NodeValue::Value(8), &listener);

    assert_eq!(root.iter_with_listener(&listener).collect::<Vec<_>>(), [8]);

    // Ancestor values remain stable state links, independent of the leaf value.
    assert_eq!(branch.get_with_listener(&listener), NodeValue::Child(leaf));

    let replacement = Node::new(NodeValue::Value(9));
    branch.set_with_listener(NodeValue::Child(replacement.clone()), &listener);
    reads.borrow_mut().clear();

    assert_eq!(root.iter_with_listener(&listener).collect::<Vec<_>>(), [9]);
    assert_eq!(
        &*reads.borrow(),
        &[root.key(), branch.key(), replacement.key()]
    );
}

#[test]
fn shared_links_preserve_order_and_cycles_are_reported() {
    let leaf = Node::new(NodeValue::Value(3));
    let branch = Node::new(NodeValue::Child(leaf));
    let children = NodeValue::children([branch.clone(), branch]);
    assert!(matches!(&children, NodeValue::Children(nodes) if nodes.len() == 2));
    let root = Node::new(children);
    let listener = |_: RcStateEvent| {};

    assert_eq!(
        root.iter_with_listener(&listener).collect::<Vec<_>>(),
        [3, 3]
    );

    root.set_with_listener(NodeValue::Child(root.clone()), &listener);

    assert!(
        catch_unwind(AssertUnwindSafe(|| root
            .iter_with_listener(&listener)
            .collect::<Vec<_>>()))
        .is_err()
    );

    let empty = NodeValue::children([]);
    assert!(matches!(empty, NodeValue::Empty));
    root.set_with_listener(empty, &listener); // release the deliberately cyclic links

    assert!(root.iter_with_listener(&listener).next().is_none());
}
