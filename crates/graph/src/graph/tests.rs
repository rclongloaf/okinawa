use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};

use super::*;

type Graph = InvalidationGraph<u32, &'static str, &'static str, u32>;

fn finish_pass(graph: &mut Graph) {
    graph.end_pass(true);

    assert!(graph.finalize_pending_removals().is_empty());
}

#[test]
fn clear_returns_reverse_tree_order_and_releases_subscriptions() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_read("root-state");
    graph.record_leaf_occurrence("outer");
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_read("child-state");
    graph.record_leaf_occurrence("inner");
    graph.close_scope(&2, true);
    graph.record_leaf_occurrence("last");
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    assert_eq!(
        graph.clear(),
        vec![
            OccurrenceKey::Leaf("last"),
            OccurrenceKey::Leaf("inner"),
            OccurrenceKey::Scope(2),
            OccurrenceKey::Leaf("outer"),
            OccurrenceKey::Scope(1),
        ]
    );
    assert!(!graph.has_root());
    assert!(graph.scopes.is_empty());
    assert!(graph.leaves.is_empty());
    assert!(graph.readers.is_empty());
    assert!(graph.clear().is_empty());
}

#[test]
fn clear_rejects_an_active_pass_and_clears_the_finalized_tree() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_leaf_occurrence("old");
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_leaf_occurrence("new");

    assert!(catch_unwind(AssertUnwindSafe(|| graph.clear())).is_err());

    graph.close_scope(&1, true);
    graph.end_pass(true);

    assert_eq!(
        graph.finalize_pending_removals(),
        vec![OccurrenceKey::Leaf("old")]
    );
    assert_eq!(
        graph.clear(),
        vec![OccurrenceKey::Leaf("new"), OccurrenceKey::Scope(1),]
    );
    assert!(graph.pending_removals.is_empty());
    assert!(graph.pending_removal_set.is_empty());
}

#[test]
fn first_scope_is_the_only_root_and_leaf_cannot_be_root() {
    let mut graph = Graph::new();

    graph.begin_pass();

    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            graph.record_leaf_occurrence("leaf");
        }))
        .is_err()
    );

    let root = graph.record_restartable_occurrence(1, 10);

    assert_eq!(root.parent, None);
    assert!(root.fresh);
    assert_eq!(graph.cache_status(&1), CacheStatus::Invalid);

    graph.open_scope(1);

    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            graph.record_restartable_occurrence(1, 20);
        }))
        .is_err()
    );
}

#[test]
fn scope_and_leaf_have_separate_identity_types_and_only_scope_has_driver() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);

    let child = graph.record_restartable_occurrence(2, 20);
    let leaf = graph.record_leaf_occurrence("effect");

    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    assert_eq!(child.parent, Some(1));
    assert_eq!(leaf.parent, Some(1));
    assert_eq!(graph.driver(&2), Some(20));
}

#[test]
fn parent_is_selected_before_dirty_child() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_read("state");
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_read("state");
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.invalidate("state");

    assert_eq!(graph.next_pending(), Some(1));
}

#[test]
#[should_panic(expected = "okinawa_graph.graph.contract: cache status requested for missing scope")]
fn cache_status_rejects_a_missing_scope() {
    Graph::new().cache_status(&1);
}

#[test]
#[should_panic(
    expected = "okinawa_graph.graph.contract: cache status requested for detached scope"
)]
fn cache_status_rejects_a_detached_scope() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.cache_status(&2);
}

#[test]
fn pass_cannot_be_nested() {
    let mut graph = Graph::new();

    graph.begin_pass();

    assert!(catch_unwind(AssertUnwindSafe(|| graph.begin_pass())).is_err());

    graph.end_pass(true);
}

#[test]
fn inner_detached_scope_moves_and_dirties_old_owner() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.record_restartable_occurrence(4, 40);
    graph.open_scope(4);
    graph.close_scope(&4, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(4, 40);
    graph.open_scope(4);
    graph.record_restartable_occurrence(3, 30);
    graph.close_scope(&4, true);
    graph.record_restartable_occurrence(2, 20);

    assert_eq!(graph.cache_status(&2), CacheStatus::Invalid);

    graph.close_scope(&1, true);
    graph.end_pass(true);

    assert_eq!(graph.next_pending(), Some(2));
    assert!(
        graph
            .scopes
            .get(&2)
            .expect("moved occurrence's old owner remains stored")
            .ordered_children
            .is_empty()
    );
    assert!(graph.scopes[&2].child_positions.is_empty());
    assert_eq!(
        graph.scopes[&4]
            .child_positions
            .get(&OccurrenceKey::Scope(3)),
        Some(&0)
    );

    graph.begin_pass();
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.end_pass(true);

    assert!(
        graph
            .scopes
            .get(&2)
            .expect("old owner remains stored")
            .ordered_children
            .is_empty()
    );
    assert_eq!(graph.occurrence_parent(&OccurrenceKey::Scope(3)), Some(4));
    assert_eq!(graph.next_pending(), None);
    assert!(graph.finalize_pending_removals().is_empty());
}

#[test]
fn cached_scope_claim_blocks_later_duplicate_child_occurrence() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.record_restartable_occurrence(4, 40);
    graph.open_scope(4);
    graph.close_scope(&4, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.record_restartable_occurrence(4, 40);
    graph.open_scope(4);

    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            graph.record_restartable_occurrence(3, 30);
        }))
        .is_err()
    );
}

#[test]
fn executing_ancestor_releases_omitted_child_for_reuse() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.record_restartable_occurrence(4, 40);
    graph.open_scope(4);
    graph.close_scope(&4, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.record_restartable_occurrence(4, 40);
    graph.open_scope(4);
    graph.record_restartable_occurrence(3, 30);
    graph.close_scope(&4, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);
}

#[test]
fn leaf_occurrence_is_unique_even_through_cached_scope() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_leaf_occurrence("effect");
    graph.close_scope(&2, true);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.close_scope(&3, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);

    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            graph.record_leaf_occurrence("effect");
        }))
        .is_err()
    );
}

#[test]
fn removed_subtree_reports_leaves_before_their_scope() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_leaf_occurrence("first");
    graph.record_leaf_occurrence("second");
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.close_scope(&1, true);
    graph.end_pass(true);

    assert_eq!(
        graph.finalize_pending_removals(),
        vec![
            OccurrenceKey::Leaf("second"),
            OccurrenceKey::Leaf("first"),
            OccurrenceKey::Scope(2),
        ]
    );
}

#[test]
fn extracted_inner_occurrence_only_dirties_its_direct_owner() {
    for moved in [OccurrenceKey::Scope(4), OccurrenceKey::Leaf("leaf")] {
        let mut graph = Graph::new();

        graph.begin_pass();

        for scope in 1..=4 {
            graph.record_restartable_occurrence(scope, scope * 10);
            graph.open_scope(scope);
        }

        graph.close_scope(&4, true);
        graph.record_leaf_occurrence("leaf");

        for scope in (1..=3).rev() {
            graph.close_scope(&scope, true);
        }

        finish_pass(&mut graph);

        graph.begin_pass();
        graph.open_scope(1);

        match &moved {
            OccurrenceKey::Scope(scope) => {
                graph.record_restartable_occurrence(*scope, *scope * 10);
            }
            OccurrenceKey::Leaf(leaf) => {
                graph.record_leaf_occurrence(*leaf);
            }
        }

        graph.record_restartable_occurrence(2, 20);

        assert_eq!(graph.cache_status(&3), CacheStatus::Invalid);
        assert_eq!(graph.cache_status(&2), CacheStatus::DirtyDescendant(3));
        assert_eq!(graph.cache_status(&1), CacheStatus::DirtyDescendant(3));
        assert_eq!(graph.next_pending(), Some(3));

        // Validation recalculates only the old direct owner; it keeps
        // whichever child was not extracted and returns an unchanged result.
        graph.open_scope(3);

        match moved {
            OccurrenceKey::Scope(_) => {
                graph.record_leaf_occurrence("leaf");
            }
            OccurrenceKey::Leaf(_) => {
                graph.record_restartable_occurrence(4, 40);
            }
        }

        graph.close_scope(&3, true);
        graph.mark_scope_resolved(&2);
        graph.close_scope(&1, true);
        graph.end_pass(true);

        assert!(graph.finalize_pending_removals().is_empty());
        assert_eq!(graph.next_pending(), None);
    }
}

#[test]
fn extracted_occurrence_updates_both_child_maps() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(0, 0);
    graph.open_scope(0);
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.close_scope(&3, true);
    graph.close_scope(&1, true);
    graph.close_scope(&0, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(0);
    graph.record_restartable_occurrence(2, 20);

    assert_eq!(
        graph
            .scopes
            .get(&1)
            .expect("old owner remains stored")
            .ordered_children,
        BTreeMap::from([(1, OccurrenceKey::Scope(3))])
    );
    assert_eq!(
        graph.scopes[&1].child_positions,
        HashMap::from([(OccurrenceKey::Scope(3), 1)])
    );

    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(3, 30);
    graph.close_scope(&1, true);
    graph.close_scope(&0, true);
    finish_pass(&mut graph);

    assert_eq!(
        graph
            .scopes
            .get(&1)
            .expect("old owner remains stored")
            .ordered_children,
        BTreeMap::from([(0, OccurrenceKey::Scope(3))])
    );
    assert_eq!(
        graph.scopes[&1].child_positions,
        HashMap::from([(OccurrenceKey::Scope(3), 0)])
    );
    assert!(graph.finalize_pending_removals().is_empty());
}

#[test]
fn direct_read_reports_a_read_write_conflict() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_read("state");

    assert!(graph.has_read_write_conflict(&"state"));

    graph.end_pass(false);
}

#[test]
fn direct_read_by_open_ancestor_reports_a_nested_conflict() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_read("state");
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);

    assert!(graph.has_read_write_conflict(&"state"));

    graph.end_pass(false);
}

#[test]
fn write_before_direct_read_has_no_conflict() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);

    assert!(!graph.has_read_write_conflict(&"state"));

    graph.record_read("state");
    graph.close_scope(&1, true);
    finish_pass(&mut graph);
}

#[test]
fn cached_ancestor_reports_descendant_read_write_conflict() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.record_read("state");
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.mark_scope_resolved(&2);

    assert!(graph.has_read_write_conflict(&"state"));

    graph.end_pass(false);
}

#[test]
fn changed_child_output_is_consumed_by_executing_parent() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.scope_output_changed(&2);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    assert_eq!(graph.next_pending(), None);
}

#[test]
fn independently_changed_child_output_dirties_its_single_parent() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.scope_output_changed(&2);

    assert_eq!(graph.cache_status(&1), CacheStatus::Invalid);
    assert_eq!(graph.next_pending(), Some(1));

    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.mark_scope_resolved(&2);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    assert_eq!(graph.next_pending(), None);
}

#[test]
fn changed_child_output_cannot_cross_resolved_ancestor() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.mark_scope_resolved(&1);
    graph.open_scope(3);
    graph.close_scope(&3, true);

    assert!(catch_unwind(AssertUnwindSafe(|| graph.scope_output_changed(&3))).is_err());

    graph.end_pass(false);
}

#[test]
fn saved_reader_in_unprocessed_branch_is_invalidated_until_open_ancestor() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 30);
    graph.open_scope(3);
    graph.record_read("state");
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);

    assert!(!graph.has_read_write_conflict(&"state"));

    graph.invalidate("state");

    assert_eq!(graph.cache_status(&2), CacheStatus::DirtyDescendant(3));

    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    assert_eq!(graph.next_pending(), Some(3));
}

#[test]
fn saved_read_of_currently_executing_scope_is_not_a_completed_read() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_read("state");
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);

    assert!(!graph.has_read_write_conflict(&"state"));

    graph.invalidate("state");
    graph.record_read("state");
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    assert_eq!(graph.next_pending(), None);
}

#[test]
fn write_before_cached_ancestor_resolution_is_allowed() {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(1, 10);
    graph.open_scope(1);
    graph.record_restartable_occurrence(2, 20);
    graph.open_scope(2);
    graph.record_read("state");
    graph.close_scope(&2, true);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);

    graph.begin_pass();
    graph.open_scope(1);

    assert!(!graph.has_read_write_conflict(&"state"));

    graph.record_restartable_occurrence(2, 20);
    graph.mark_scope_resolved(&2);
    graph.close_scope(&1, true);
    finish_pass(&mut graph);
}

#[test]
fn conflict_query_is_false_outside_a_pass() {
    let graph = Graph::new();

    assert!(!graph.has_read_write_conflict(&"state"));
}
