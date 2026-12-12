use super::*;
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};

type Graph = InvalidationGraph<u32, &'static str, &'static str, u32>;

fn initial_graph() -> Graph {
    let mut graph = Graph::new();

    graph.begin_pass();
    graph.record_restartable_occurrence(0, 0);
    graph.open_scope(0);
    graph.record_restartable_occurrence(1, 1);
    graph.open_scope(1);
    graph.close_scope(&1, true);
    graph.record_restartable_occurrence(2, 2);
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 3);
    graph.open_scope(3);
    graph.record_leaf_occurrence("leaf");
    graph.close_scope(&3, true);
    graph.close_scope(&2, true);
    graph.close_scope(&0, true);
    graph.end_pass(true);

    assert!(graph.finalize_pending_removals().is_empty());

    graph
}

#[test]
fn isolated_destination_can_extract_from_an_unconfirmed_attached_owner() {
    let mut graph = initial_graph();

    graph.begin_pass();

    // Root does not reexecute. Its old children are still attached.
    graph.open_scope(1);
    graph.record_restartable_occurrence(3, 3);
    graph.close_scope(&1, true);

    assert_eq!(graph.scopes[&3].parent, Some(1));
    assert_eq!(graph.cache_status(&2), CacheStatus::Invalid);

    graph.open_scope(2);
    graph.close_scope(&2, true);
    graph.end_pass(true);

    assert!(graph.finalize_pending_removals().is_empty());
    assert_eq!(graph.leaves["leaf"].parent, Some(3));
}

#[test]
fn moving_a_leaf_from_a_previously_resolved_owner_is_rejected() {
    let mut graph = initial_graph();

    graph.begin_pass();
    graph.open_scope(2);
    graph.record_restartable_occurrence(3, 3);
    graph.mark_scope_resolved(&3);
    graph.close_scope(&2, true);
    graph.open_scope(1);

    assert!(catch_unwind(AssertUnwindSafe(|| graph.record_leaf_occurrence("leaf"))).is_err());
}

#[test]
fn an_unconfirmed_ancestor_cannot_become_its_own_descendant() {
    let mut graph = initial_graph();

    graph.begin_pass();
    graph.open_scope(3);

    assert!(
        catch_unwind(AssertUnwindSafe(
            || graph.record_restartable_occurrence(2, 2)
        ))
        .is_err()
    );

    // The rejected move did not mutate either edge.
    assert_eq!(graph.scopes[&2].parent, Some(0));
    assert_eq!(graph.scopes[&3].parent, Some(2));
}

#[test]
fn the_old_owner_cannot_reclaim_a_moved_scope() {
    let mut graph = initial_graph();

    graph.begin_pass();
    graph.open_scope(1);
    graph.record_restartable_occurrence(3, 3);
    graph.close_scope(&1, true);
    graph.open_scope(2);

    assert!(
        catch_unwind(AssertUnwindSafe(
            || graph.record_restartable_occurrence(3, 3)
        ))
        .is_err()
    );
}
