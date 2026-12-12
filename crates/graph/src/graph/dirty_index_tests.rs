use std::cell::Cell;
use std::hash::{
    Hash,
    Hasher,
};
use std::rc::Rc;

use super::*;

#[derive(Clone)]
struct TestDriver;

type Graph = InvalidationGraph<u32, &'static str, &'static str, TestDriver>;

// Deliberately independent of the dirty index: reconstruct live ownership
// from parent links and compute each subtree's status by exhaustive traversal.
fn assert_dirty_index(graph: &Graph) {
    type Child = OccurrenceKey<u32, &'static str>;

    let mut children = HashMap::<u32, HashSet<Child>>::new();

    for (key, scope) in &graph.scopes {
        if let Some(parent) = scope.parent {
            assert!(graph.scopes.contains_key(&parent));

            children
                .entry(parent)
                .or_default()
                .insert(OccurrenceKey::Scope(*key));
        }
    }

    for (key, leaf) in &graph.leaves {
        if let Some(parent) = leaf.parent {
            assert!(graph.scopes.contains_key(&parent));

            children
                .entry(parent)
                .or_default()
                .insert(OccurrenceKey::Leaf(*key));
        }
    }

    fn subtree_dirty(graph: &Graph, children: &HashMap<u32, HashSet<Child>>, key: u32) -> bool {
        graph.scopes[&key].dirty()
            || children.get(&key).is_some_and(|children_of_key| {
                children_of_key.iter().any(|child| match child {
                    OccurrenceKey::Scope(child) => subtree_dirty(graph, children, *child),
                    OccurrenceKey::Leaf(_) => false,
                })
            })
    }

    for (key, scope) in &graph.scopes {
        let expected_children = children.get(key).cloned().unwrap_or_default();

        assert_eq!(
            scope
                .child_positions
                .keys()
                .cloned()
                .collect::<HashSet<_>>(),
            expected_children
        );
        assert_eq!(scope.ordered_children.len(), scope.child_positions.len());

        for (child, position) in &scope.child_positions {
            assert_eq!(scope.ordered_children.get(position), Some(child));
        }

        if scope.executing {
            assert!(
                scope
                    .ordered_children
                    .keys()
                    .copied()
                    .eq(0..scope.child_positions.len())
            );
        }

        let expected = scope
            .ordered_children
            .iter()
            .filter_map(|(position, child)| match child {
                OccurrenceKey::Scope(child) if subtree_dirty(graph, &children, *child) => {
                    Some((*position, *child))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();

        assert_eq!(scope.dirty_children, expected, "scope {key}");
    }
}

fn open(graph: &mut Graph, scope: u32) {
    graph.record_restartable_occurrence(scope, TestDriver);
    assert_dirty_index(graph);
    graph.open_scope(scope);
    assert_dirty_index(graph);
}

fn close(graph: &mut Graph, scope: u32) {
    graph.close_scope(&scope, true);
    assert_dirty_index(graph);
}

fn finish(graph: &mut Graph) -> Vec<OccurrenceKey<u32, &'static str>> {
    graph.end_pass(true);

    let removed = graph.finalize_pending_removals();

    assert_dirty_index(graph);

    removed
}

#[test]
fn dirty_branches_keep_preorder_and_survive_partial_cleaning() {
    let mut graph = Graph::new();

    graph.begin_pass();
    open(&mut graph, 1);
    open(&mut graph, 2);
    graph.record_read("parent");
    open(&mut graph, 4);
    graph.record_read("child");
    close(&mut graph, 4);
    close(&mut graph, 2);
    open(&mut graph, 3);
    graph.record_read("sibling");
    close(&mut graph, 3);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.invalidate("sibling");
    graph.invalidate("child");
    graph.invalidate("child");
    assert_dirty_index(&graph);

    // The earlier branch wins even though its dirty node is deeper.
    assert_eq!(graph.cache_status(&1), CacheStatus::DirtyDescendant(4));

    graph.invalidate("parent");
    assert_dirty_index(&graph);

    assert_eq!(graph.next_pending(), Some(2));

    graph.begin_pass();
    graph.open_scope(2);

    // The parent no longer reads its old dependency, but still uses the child.
    open(&mut graph, 4);
    graph.record_read("child");
    close(&mut graph, 4);
    close(&mut graph, 2);

    assert!(finish(&mut graph).is_empty());
    assert!(graph.scopes[&2].dependencies.is_empty());
    assert!(!graph.readers.contains_key(&"parent"));

    graph.invalidate("parent");
    assert_dirty_index(&graph);

    assert_eq!(graph.next_pending(), Some(3));

    graph.begin_pass();
    graph.open_scope(3);

    // Recalculation without a read drops the last subscription automatically.
    close(&mut graph, 3);

    assert!(finish(&mut graph).is_empty());
    assert!(graph.scopes[&3].dependencies.is_empty());
    assert!(!graph.readers.contains_key(&"sibling"));

    graph.invalidate("sibling");
    assert_dirty_index(&graph);

    assert_eq!(graph.cache_status(&1), CacheStatus::Valid);
    assert_eq!(graph.next_pending(), None);
}

#[test]
fn moving_a_dirty_subtree_updates_both_owners_without_losing_old_owner_work() {
    let mut graph = Graph::new();

    graph.begin_pass();

    for scope in 1..=4 {
        open(&mut graph, scope);
    }

    graph.record_read("state");

    for scope in (2..=4).rev() {
        close(&mut graph, scope);
    }

    open(&mut graph, 5);
    close(&mut graph, 5);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.invalidate("state");
    assert_dirty_index(&graph);

    graph.begin_pass();
    graph.open_scope(1);
    assert_dirty_index(&graph);

    assert_eq!(graph.next_pending(), None);

    open(&mut graph, 5);
    graph.record_restartable_occurrence(4, TestDriver);
    assert_dirty_index(&graph);
    close(&mut graph, 5);
    graph.record_restartable_occurrence(2, TestDriver);
    assert_dirty_index(&graph);

    assert_eq!(graph.cache_status(&2), CacheStatus::DirtyDescendant(3));

    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());
    assert_eq!(graph.next_pending(), Some(4));

    graph.begin_pass();
    graph.open_scope(4);
    graph.record_read("state");
    close(&mut graph, 4);

    assert!(finish(&mut graph).is_empty());
    assert_eq!(graph.next_pending(), Some(3));

    graph.begin_pass();
    graph.open_scope(3);
    assert_dirty_index(&graph);
    close(&mut graph, 3);

    assert!(finish(&mut graph).is_empty());
    assert_eq!(graph.next_pending(), None);
    assert_eq!(graph.scopes[&4].parent, Some(5));
}

#[test]
fn reordering_cached_dirty_children_replaces_their_old_positions() {
    let mut graph = Graph::new();

    graph.begin_pass();
    open(&mut graph, 1);

    for scope in [2, 3] {
        open(&mut graph, scope);
        graph.record_read("state");
        close(&mut graph, scope);
    }

    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.invalidate("state");

    assert_eq!(graph.next_pending(), Some(2));

    graph.begin_pass();
    graph.open_scope(1);
    assert_dirty_index(&graph);
    graph.record_leaf_occurrence("leaf");
    graph.record_restartable_occurrence(3, TestDriver);
    graph.record_restartable_occurrence(2, TestDriver);
    assert_dirty_index(&graph);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());
    assert_eq!(graph.next_pending(), Some(3));
    assert_eq!(
        graph.scopes[&1].dirty_children,
        BTreeMap::from([(1, 3), (2, 2)])
    );
}

#[test]
fn child_maps_rebuild_dense_positions_after_omission_and_reordering() {
    let mut graph = Graph::new();

    graph.begin_pass();
    open(&mut graph, 1);
    open(&mut graph, 2);
    close(&mut graph, 2);
    graph.record_leaf_occurrence("old");
    open(&mut graph, 3);
    close(&mut graph, 3);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.begin_pass();
    graph.open_scope(1);
    assert_dirty_index(&graph);
    graph.record_restartable_occurrence(3, TestDriver);
    graph.record_leaf_occurrence("new");
    graph.record_restartable_occurrence(2, TestDriver);
    assert_dirty_index(&graph);

    assert_eq!(
        graph.scopes[&1].ordered_children,
        BTreeMap::from([
            (0, OccurrenceKey::Scope(3)),
            (1, OccurrenceKey::Leaf("new")),
            (2, OccurrenceKey::Scope(2)),
        ])
    );

    close(&mut graph, 1);

    assert_eq!(finish(&mut graph), vec![OccurrenceKey::Leaf("old")]);

    graph.begin_pass();
    graph.open_scope(1);
    close(&mut graph, 1);

    assert_eq!(
        finish(&mut graph),
        vec![
            OccurrenceKey::Scope(2),
            OccurrenceKey::Leaf("new"),
            OccurrenceKey::Scope(3),
        ]
    );
}

#[test]
fn omitted_dirty_subtree_does_not_leave_pending_work_in_the_old_owner() {
    let mut graph = Graph::new();

    graph.begin_pass();

    for scope in 1..=3 {
        open(&mut graph, scope);
    }

    graph.record_read("state");

    for scope in (1..=3).rev() {
        close(&mut graph, scope);
    }

    assert!(finish(&mut graph).is_empty());

    graph.invalidate("state");
    assert_dirty_index(&graph);

    graph.begin_pass();
    graph.open_scope(1);
    assert_dirty_index(&graph);

    // The detached component retains its own index, but no longer affects root.
    assert_eq!(graph.scopes[&2].dirty_children, BTreeMap::from([(0, 3)]));
    assert_eq!(graph.next_pending(), None);

    close(&mut graph, 1);

    assert_eq!(
        finish(&mut graph),
        vec![OccurrenceKey::Scope(3), OccurrenceKey::Scope(2)]
    );

    graph.invalidate("state");
    assert_dirty_index(&graph);

    assert_eq!(graph.cache_status(&1), CacheStatus::Valid);
}

#[test]
fn conflicting_invalidation_is_deferred_until_after_the_pass() {
    let mut graph = Graph::new();

    graph.begin_pass();
    open(&mut graph, 1);
    open(&mut graph, 2);
    graph.record_read("state");
    close(&mut graph, 2);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.begin_pass();
    graph.open_scope(2);
    graph.record_read("state");

    // This is the caller's policy, not a queue or decision stored in the core.
    let mut deferred = HashSet::new();

    assert!(graph.has_read_write_conflict(&"state"));

    deferred.insert("state");
    assert_dirty_index(&graph);
    close(&mut graph, 2);

    assert!(finish(&mut graph).is_empty());
    assert_eq!(graph.next_pending(), None);

    for dependency in deferred {
        graph.invalidate(dependency);
    }

    assert_dirty_index(&graph);

    assert_eq!(graph.next_pending(), Some(2));

    graph.begin_pass();
    graph.open_scope(2);
    graph.record_read("state");
    close(&mut graph, 2);

    assert!(finish(&mut graph).is_empty());
    assert_eq!(graph.next_pending(), None);
}

#[test]
fn successful_calculation_consumes_invalidations_delivered_before_reads() {
    let mut graph = Graph::new();

    graph.begin_pass();
    open(&mut graph, 1);
    open(&mut graph, 2);
    graph.record_read("state");
    graph.record_read("omitted");
    close(&mut graph, 2);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.begin_pass();
    graph.open_scope(2);

    for dependency in ["state", "omitted"] {
        assert!(!graph.has_read_write_conflict(&dependency));

        graph.invalidate(dependency);
    }

    assert_eq!(graph.scopes[&2].invalidated.len(), 2);

    assert_dirty_index(&graph);

    graph.record_read("state");
    graph.record_read("state");

    assert_eq!(graph.stack.last().unwrap().reads.len(), 1);
    assert_eq!(graph.active_readers[&"state"].len(), 1);
    assert!(graph.has_read_write_conflict(&"state"));

    close(&mut graph, 2);

    assert!(finish(&mut graph).is_empty());

    assert_eq!(graph.scopes[&2].dependencies, HashSet::from(["state"]));
    assert!(graph.scopes[&2].invalidated.is_empty());
    assert!(!graph.readers.contains_key(&"omitted"));
    assert_eq!(graph.next_pending(), None);
}

#[test]
fn changed_outputs_and_omitted_children_refresh_ancestor_indexes() {
    let mut graph = Graph::new();

    graph.begin_pass();

    for scope in 1..=3 {
        open(&mut graph, scope);
    }

    graph.record_read("state");
    close(&mut graph, 3);
    graph.record_leaf_occurrence("leaf");
    close(&mut graph, 2);
    close(&mut graph, 1);

    assert!(finish(&mut graph).is_empty());

    graph.invalidate("state");
    graph.begin_pass();
    graph.open_scope(3);
    graph.record_read("state");
    close(&mut graph, 3);

    assert_eq!(graph.next_pending(), None);

    graph.scope_output_changed(&3);
    assert_dirty_index(&graph);

    assert_eq!(graph.cache_status(&1), CacheStatus::DirtyDescendant(2));
    assert!(finish(&mut graph).is_empty());

    graph.invalidate("state");
    assert_dirty_index(&graph);

    assert_eq!(graph.next_pending(), Some(2));

    graph.begin_pass();
    graph.open_scope(2);
    graph.record_leaf_occurrence("leaf");
    close(&mut graph, 2);

    // The dirty child was omitted, so its dependencies are removed without
    // recalculating it or leaving dirty work in its ancestors.
    assert_eq!(finish(&mut graph), vec![OccurrenceKey::Scope(3)]);
    assert!(!graph.readers.contains_key(&"state"));

    graph.invalidate("state");
    assert_dirty_index(&graph);

    assert_eq!(graph.next_pending(), None);

    graph.begin_pass();
    graph.open_scope(2);
    close(&mut graph, 2);

    assert_eq!(finish(&mut graph), vec![OccurrenceKey::Leaf("leaf")]);
    assert_eq!(graph.next_pending(), None);
}

#[test]
fn dirty_index_matches_reference_across_repeated_tree_reconciliation() {
    let mut graph = Graph::new();

    for pass in 0..12 {
        graph.invalidate("state");
        assert_dirty_index(&graph);
        graph.begin_pass();

        if pass == 0 {
            open(&mut graph, 1);
        } else {
            graph.open_scope(1);
            assert_dirty_index(&graph);
        }

        for offset in 0..3 {
            let parent = 2 + (pass + offset) % 3;

            open(&mut graph, parent);

            for child in 10..22 {
                if (child + pass) % 3 != parent - 2 || (child + pass) % 5 == 0 {
                    continue;
                }

                open(&mut graph, child);
                graph.record_read("state");
                open(&mut graph, child + 100);
                graph.record_read("state");
                close(&mut graph, child + 100);
                close(&mut graph, child);
            }

            close(&mut graph, parent);
        }

        close(&mut graph, 1);
        finish(&mut graph);

        assert_eq!(graph.next_pending(), None);
    }
}

#[derive(Clone, Debug)]
struct CountedKey {
    value: u32,
    hashes: Rc<Cell<usize>>,
}

impl PartialEq for CountedKey {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for CountedKey {}

impl Hash for CountedKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hashes.set(self.hashes.get() + 1);
        self.value.hash(state);
    }
}

#[test]
fn clean_cache_and_last_dirty_sibling_queries_do_not_scan_wide_subtrees() {
    let hashes = Rc::new(Cell::new(0));
    let key = |value| CountedKey {
        value,
        hashes: Rc::clone(&hashes),
    };
    let mut graph = InvalidationGraph::<CountedKey, (), &'static str, TestDriver>::new();
    let root = key(1);
    let branch = key(2);

    graph.begin_pass();
    graph.record_restartable_occurrence(root.clone(), TestDriver);
    graph.open_scope(root.clone());
    graph.record_restartable_occurrence(branch.clone(), TestDriver);
    graph.open_scope(branch.clone());

    for value in 3..=514 {
        let child = key(value);

        graph.record_restartable_occurrence(child.clone(), TestDriver);
        graph.open_scope(child.clone());

        if value == 514 {
            graph.record_read("state");
        }

        graph.close_scope(&child, true);
    }

    graph.close_scope(&branch, true);
    graph.close_scope(&root, true);
    graph.end_pass(true);

    hashes.set(0);

    assert_eq!(graph.cache_status(&root), CacheStatus::Valid);
    assert!(
        hashes.get() <= 16,
        "clean cache traversed {} keys",
        hashes.get()
    );

    graph.invalidate("state");
    hashes.set(0);

    assert_eq!(
        graph.cache_status(&root),
        CacheStatus::DirtyDescendant(key(514))
    );
    assert!(
        hashes.get() <= 16,
        "dirty search traversed {} keys",
        hashes.get()
    );

    hashes.set(0);

    assert_eq!(graph.next_pending(), Some(key(514)));
    assert!(
        hashes.get() <= 4,
        "pending search traversed {} keys",
        hashes.get()
    );
}
