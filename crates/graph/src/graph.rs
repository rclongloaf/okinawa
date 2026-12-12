use std::collections::{
    BTreeMap,
    HashMap,
    HashSet,
};

use crate::{
    CacheStatus,
    GraphKey,
    Occurrence,
    OccurrenceKey,
};

struct StoredScope<S, L, D, V>
where
    S: GraphKey,
    L: GraphKey,
    D: GraphKey,
    V: Clone,
{
    parent: Option<S>,
    // Both indexes contain exactly the currently owned children, including
    // occurrences recorded during an open calculation.
    child_positions: HashMap<OccurrenceKey<S, L>, usize>,
    ordered_children: BTreeMap<usize, OccurrenceKey<S, L>>,
    // Only direct children whose subtree contains dirty work, in occurrence
    // order. Its positions come from this owner's child_positions lookup.
    dirty_children: BTreeMap<usize, S>,
    dependencies: HashSet<D>,
    invalidated: HashSet<D>,
    driver: Option<V>,
    executing: bool,
    forced_dirty: bool,
    last_occurred_pass: u64,
    resolved_pass: u64,
}

impl<S, L, D, V> StoredScope<S, L, D, V>
where
    S: GraphKey,
    L: GraphKey,
    D: GraphKey,
    V: Clone,
{
    fn new(driver: Option<V>, occurred_pass: u64) -> Self {
        Self {
            parent: None,
            child_positions: HashMap::new(),
            ordered_children: BTreeMap::new(),
            dirty_children: BTreeMap::new(),
            dependencies: HashSet::new(),
            invalidated: HashSet::new(),
            driver,
            executing: false,
            forced_dirty: true,
            last_occurred_pass: occurred_pass,
            resolved_pass: 0,
        }
    }

    fn dirty(&self) -> bool {
        self.forced_dirty || !self.invalidated.is_empty()
    }

    fn subtree_dirty(&self) -> bool {
        self.dirty() || !self.dirty_children.is_empty()
    }
}

struct StoredLeaf<S>
where
    S: GraphKey,
{
    parent: Option<S>,
    last_occurred_pass: u64,
}

struct ExecutionFrame<S, D>
where
    S: GraphKey,
    D: GraphKey,
{
    scope: S,
    reads: HashSet<D>,
}

/// A single-root, parent-first invalidation graph configured by caller-owned
/// scope, leaf, dependency, and driver types.
///
/// The driver is an opaque cloneable value. The graph retains and returns it
/// without imposing an execution interface; only the caller invokes it.
///
/// The first scope occurrence must be restartable and becomes the graph root.
/// Every later scope and every leaf occurrence requires an open parent. Opening a
/// scope provisionally detaches its previously committed direct children.
/// Occurrences produced by the new execution attach cached components in their
/// new order.
///
/// Owners retain live key-to-position and position-to-key child maps. Opening
/// an owner empties them before its new occurrences append dense positions.
/// Detachment removes both links immediately without renumbering other edges.
///
/// An occurrence may extract an inner subtree from a detached component.
/// Extraction marks its old direct owner structurally dirty. A dirty cached
/// scope makes its enclosing cached scopes and the nearest restartable scope
/// dirty, up to a parent that is already executing. A restartable scope's changed
/// output is propagated to its direct owner.
///
/// Each scope indexes only dirty child subtrees by their occurrence positions.
/// A subtree's transition between clean and dirty propagates to its ancestors
/// until their aggregate status no longer changes. Pending-work lookup follows
/// the first indexed branch at each level instead of scanning clean siblings.
///
/// A pass is non-nested. Per-occurrence pass epochs make explicit occurrences
/// and descendants inherited through cached scopes unique throughout the pass
/// without traversing cached subtrees. Pass-local active readers and saved
/// reader ownership paths allow callers to query whether a write would conflict
/// with an earlier read. Reaching a resolved scope is a conflict, while an
/// executing scope is the safe boundary of a branch which has not run yet. The
/// graph only reports the conflict; the caller owns the resulting policy.
/// Conflicting changes must not reach [`Self::invalidate`] in the active pass.
pub struct InvalidationGraph<S, L, D, V>
where
    S: GraphKey,
    L: GraphKey,
    D: GraphKey,
    V: Clone,
{
    pass_active: bool,
    pass_id: u64,
    scopes: HashMap<S, StoredScope<S, L, D, V>>,
    leaves: HashMap<L, StoredLeaf<S>>,
    readers: HashMap<D, HashSet<S>>,
    root: Option<S>,
    stack: Vec<ExecutionFrame<S, D>>,
    pending_removals: Vec<OccurrenceKey<S, L>>,
    pending_removal_set: HashSet<OccurrenceKey<S, L>>,
    active_readers: HashMap<D, HashSet<S>>,
}

impl<S, L, D, V> Default for InvalidationGraph<S, L, D, V>
where
    S: GraphKey,
    L: GraphKey,
    D: GraphKey,
    V: Clone,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<S, L, D, V> InvalidationGraph<S, L, D, V>
where
    S: GraphKey,
    L: GraphKey,
    D: GraphKey,
    V: Clone,
{
    pub fn new() -> Self {
        Self {
            pass_active: false,
            pass_id: 0,
            scopes: HashMap::new(),
            leaves: HashMap::new(),
            readers: HashMap::new(),
            root: None,
            stack: Vec::new(),
            pending_removals: Vec::new(),
            pending_removal_set: HashSet::new(),
            active_readers: HashMap::new(),
        }
    }

    pub fn has_root(&self) -> bool {
        self.root.is_some()
    }

    pub fn pass_active(&self) -> bool {
        self.pass_active
    }

    /// Starts one non-nested reconciliation batch.
    pub fn begin_pass(&mut self) {
        if self.pass_active {
            panic!("okinawa_graph.graph.contract: pass began while another pass was active");
        }

        self.pass_id = self
            .pass_id
            .checked_add(1)
            .unwrap_or_else(|| panic!("okinawa_graph.graph.contract: pass id overflow"));
        self.pass_active = true;
    }

    /// Ends the active batch without finalizing pending removals.
    pub fn end_pass(&mut self, successful: bool) {
        if !self.pass_active {
            panic!("okinawa_graph.graph.contract: pass ended without begin");
        }

        if !successful {
            self.pass_active = false;
            self.stack.clear();
            self.pending_removals.clear();
            self.pending_removal_set.clear();
            self.active_readers.clear();

            return;
        }

        if !self.stack.is_empty() {
            panic!("okinawa_graph.graph.contract: successful pass left scopes open");
        }

        if !self.active_readers.is_empty() {
            panic!("okinawa_graph.graph.contract: successful pass left active readers");
        }

        self.pass_active = false;
    }

    /// Records a restartable scope's structural occurrence and retained driver.
    pub fn record_restartable_occurrence(&mut self, scope: S, driver: V) -> Occurrence<S, L> {
        self.record_scope_occurrence(scope, Some(driver))
    }

    /// Records a scope that runs only when its enclosing calculation calls it.
    pub fn record_cached_occurrence(&mut self, scope: S) -> Occurrence<S, L> {
        self.record_scope_occurrence(scope, None)
    }

    fn record_scope_occurrence(&mut self, scope: S, driver: Option<V>) -> Occurrence<S, L> {
        self.assert_in_pass("scope occurrence");

        if self.root.is_none() {
            assert!(
                driver.is_some(),
                "okinawa_graph.graph.contract: the root scope must be restartable"
            );
            self.scopes
                .insert(scope.clone(), StoredScope::new(driver, self.pass_id));
            self.root = Some(scope.clone());

            return Occurrence {
                key: OccurrenceKey::Scope(scope),
                parent: None,
                fresh: true,
            };
        }

        if self.root.as_ref() == Some(&scope) {
            panic!("okinawa_graph.graph.contract: graph root occurred as a child");
        }

        let parent = self.open_parent_scope("non-root scope occurrence");
        let key = OccurrenceKey::Scope(scope.clone());
        let fresh = !self.scopes.contains_key(&scope);

        if fresh {
            self.scopes
                .insert(scope.clone(), StoredScope::new(driver, self.pass_id));
        } else {
            self.assert_occurrence_reusable(&key);
            self.detach_previous_owner(&key);

            let stored = self
                .scopes
                .get_mut(&scope)
                .expect("existing occurrence scope is stored");

            assert_eq!(
                stored.driver.is_some(),
                driver.is_some(),
                "okinawa_graph.graph.contract: scope kind changed"
            );
            stored.driver = driver;
            stored.last_occurred_pass = self.pass_id;
        }

        self.attach_occurrence(&key, parent.clone());
        self.pending_removal_set.remove(&key);

        Occurrence {
            key,
            parent: Some(parent),
            fresh,
        }
    }

    /// Records a terminal leaf occurrence below the currently open scope.
    pub fn record_leaf_occurrence(&mut self, leaf: L) -> Occurrence<S, L> {
        self.assert_in_pass("leaf occurrence");

        let parent = self.open_parent_scope("leaf occurrence");
        let key = OccurrenceKey::Leaf(leaf.clone());
        let fresh = !self.leaves.contains_key(&leaf);

        if fresh {
            self.leaves.insert(
                leaf.clone(),
                StoredLeaf {
                    parent: None,
                    last_occurred_pass: self.pass_id,
                },
            );
        } else {
            self.assert_occurrence_reusable(&key);
            self.detach_previous_owner(&key);

            let stored = self
                .leaves
                .get_mut(&leaf)
                .expect("existing occurrence leaf is stored");

            stored.last_occurred_pass = self.pass_id;
        }

        self.attach_occurrence(&key, parent.clone());
        self.pending_removal_set.remove(&key);

        Occurrence {
            key,
            parent: Some(parent),
            fresh,
        }
    }

    /// Opens an attached scope for execution.
    ///
    /// Its old direct children become detached components until occurrences
    /// attach them again during this execution.
    pub fn open_scope(&mut self, scope: S) {
        self.assert_in_pass("scope open");

        if !self.is_scope_attached(&scope) {
            panic!("okinawa_graph.graph.contract: detached or missing scope opened");
        }

        {
            let stored = self
                .scopes
                .get_mut(&scope)
                .expect("attached scope is stored");

            if stored.executing {
                panic!("okinawa_graph.graph.contract: scope opened recursively");
            }

            stored.executing = true;
        }

        while let Some(child) = self
            .scopes
            .get(&scope)
            .expect("open scope is stored")
            .ordered_children
            .last_key_value()
            .map(|(_, child)| child.clone())
        {
            self.detach_occurrence(&child);
            self.queue_pending_removal(child);
        }

        self.stack.push(ExecutionFrame {
            scope,
            reads: HashSet::new(),
        });
    }

    pub fn close_scope(&mut self, scope: &S, successful: bool) {
        self.assert_in_pass("scope close");

        let frame = self
            .stack
            .pop()
            .unwrap_or_else(|| panic!("okinawa_graph.graph.contract: close without open"));

        if &frame.scope != scope {
            panic!("okinawa_graph.graph.contract: close order mismatch");
        }

        self.remove_active_reads(&frame);
        self.scopes
            .get_mut(scope)
            .expect("open scope is stored")
            .executing = false;

        if successful {
            self.commit_frame(scope, frame);
            self.mark_scope_resolved(scope);
        }
    }

    pub fn record_read(&mut self, dependency: D) {
        let Some(frame) = self.stack.last_mut() else {
            return;
        };

        if frame.reads.insert(dependency.clone()) {
            self.active_readers
                .entry(dependency)
                .or_default()
                .insert(frame.scope.clone());
        }
    }

    /// Returns whether writing `dependency` would conflict with a read whose
    /// result has already been observed in the active pass.
    ///
    /// A direct read by an open scope conflicts immediately. A previously
    /// committed reader conflicts when its ownership path reaches a scope
    /// resolved in this pass before reaching an executing scope. The query is
    /// policy-free: callers may panic, defer the dependency to another pass, or
    /// handle it in another integration-specific way without delivering the
    /// conflicting change to [`Self::invalidate`] during the current pass.
    ///
    /// Returns `false` outside an active pass.
    pub fn has_read_write_conflict(&self, dependency: &D) -> bool {
        if !self.pass_active {
            return false;
        }

        if self
            .active_readers
            .get(dependency)
            .is_some_and(|readers| !readers.is_empty())
        {
            return true;
        }

        self.readers.get(dependency).is_some_and(|readers| {
            readers
                .iter()
                .any(|reader| self.resolved_scope_on_reader_path(reader).is_some())
        })
    }

    /// Marks a scope result as resolved in the current pass, either by a
    /// successful calculation or by returning its validated cache.
    pub fn mark_scope_resolved(&mut self, scope: &S) {
        self.assert_in_pass("scope resolution");

        let stored = self
            .scopes
            .get_mut(scope)
            .unwrap_or_else(|| panic!("okinawa_graph.graph.contract: missing scope resolved"));

        stored.resolved_pass = self.pass_id;
    }

    /// Invalidates the retained readers of a changed dependency.
    ///
    /// # Caller contract
    ///
    /// During an active pass the caller must ensure that this dependency has
    /// no read-write conflict: [`Self::has_read_write_conflict`] would return
    /// `false`. A prior write-attempt check is sufficient if event ordering
    /// preserves its validity until the change is delivered here.
    ///
    /// The graph does not repeat that check or choose a conflict policy. The
    /// caller must abort the conflicting write or retain the changed dependency
    /// outside the graph until the pass ends, then invalidate it before the next
    /// calculations. Calls between passes are allowed.
    ///
    /// Violations are logical contract errors, not guaranteed panics. A
    /// successful calculation clears its invalidations; the graph does not
    /// preserve invalidations delivered after an already-observed read.
    pub fn invalidate(&mut self, dependency: D) {
        let readers = self.readers.get(&dependency).cloned().unwrap_or_default();

        for reader in readers {
            self.update_scope_dirty(&reader, |scope| {
                scope.invalidated.insert(dependency.clone());
            });
            self.propagate_cached_invalidation(&reader);
        }
    }

    /// Propagates a changed scope output through its single structural owner.
    ///
    /// An executing parent consumes the new output in its current calculation,
    /// so no invalidation is needed. Otherwise the parent becomes dirty. A
    /// resolved scope on the ownership path means that a cached result already
    /// escaped before its descendant changed, which violates pass ordering.
    pub fn scope_output_changed(&mut self, scope: &S) {
        self.assert_in_pass("scope output change");

        let Some(parent) = self
            .scopes
            .get(scope)
            .unwrap_or_else(|| panic!("okinawa_graph.graph.contract: missing scope output changed"))
            .parent
            .clone()
        else {
            return;
        };

        if self
            .scopes
            .get(&parent)
            .expect("scope output parent remains stored")
            .executing
        {
            return;
        }

        self.assert_reader_path_is_ordered(&parent);
        self.mark_scope_dirty(&parent);
    }

    pub fn cache_status(&self, scope: &S) -> CacheStatus<S> {
        if !self.scopes.contains_key(scope) {
            panic!("okinawa_graph.graph.contract: cache status requested for missing scope");
        }

        if !self.is_scope_attached(scope) {
            panic!("okinawa_graph.graph.contract: cache status requested for detached scope");
        }

        let stored = self.scopes.get(scope).expect("attached scope is stored");

        if stored.dirty() {
            return CacheStatus::Invalid;
        }

        let descendant = stored
            .dirty_children
            .first_key_value()
            .and_then(|(_, child)| self.first_dirty_scope(child));
        match descendant {
            Some(key) if self.scopes[&key].driver.is_some() => CacheStatus::DirtyDescendant(key),
            Some(_) => CacheStatus::Invalid,
            None => CacheStatus::Valid,
        }
    }

    pub fn next_pending(&self) -> Option<S> {
        let pending = self.first_dirty_scope(self.root.as_ref()?)?;
        assert!(
            self.scopes[&pending].driver.is_some(),
            "okinawa_graph.graph.internal: dirty cached scope has no pending restartable ancestor"
        );
        Some(pending)
    }

    pub fn driver(&self, scope: &S) -> Option<V> {
        self.scopes.get(scope)?.driver.clone()
    }

    pub fn finalize_pending_removals(&mut self) -> Vec<OccurrenceKey<S, L>> {
        self.assert_outside_pass("pending-removal finalization");

        let pending = std::mem::take(&mut self.pending_removals);
        let mut removed = Vec::new();

        for key in pending {
            if self.pending_removal_set.remove(&key) {
                if self.is_attached(&key) {
                    panic!(
                        "okinawa_graph.graph.contract: attached occurrence remained pending removal"
                    );
                }

                self.remove_recursive(&key, &mut removed);
            }
        }

        removed
    }

    /// Removes the retained tree in reverse child-before-parent order.
    /// Releases drivers and subscriptions and leaves an empty graph.
    ///
    /// # Caller contract
    ///
    /// Must run outside a pass, after the caller has processed all pending
    /// removals through [`Self::finalize_pending_removals`]. This method only
    /// traverses the retained root and does not finalize detached subtrees.
    /// It is not a recovery operation after an aborted pass.
    pub fn clear(&mut self) -> Vec<OccurrenceKey<S, L>> {
        self.assert_outside_pass("graph clearing");

        let mut removed = Vec::new();

        if let Some(root) = self.root.take() {
            self.remove_recursive(&OccurrenceKey::Scope(root), &mut removed);
        }

        *self = Self::new();

        removed
    }

    fn open_parent_scope(&self, operation: &str) -> S {
        self.stack
            .last()
            .unwrap_or_else(|| {
                panic!("okinawa_graph.graph.contract: {operation} without an open parent scope")
            })
            .scope
            .clone()
    }

    fn assert_in_pass(&self, operation: &str) {
        if !self.pass_active {
            panic!("okinawa_graph.graph.contract: {operation} outside a pass");
        }
    }

    fn assert_outside_pass(&self, operation: &str) {
        if self.pass_active {
            panic!("okinawa_graph.graph.contract: {operation} during an active pass");
        }
    }

    fn remove_active_reads(&mut self, frame: &ExecutionFrame<S, D>) {
        for dependency in &frame.reads {
            let remove_dependency = {
                let readers = self.active_readers.get_mut(dependency).unwrap_or_else(|| {
                    panic!(
                        "okinawa_graph.graph.contract: open scope read missing from active readers"
                    )
                });

                if !readers.remove(&frame.scope) {
                    panic!(
                        "okinawa_graph.graph.contract: open scope missing from active dependency readers"
                    );
                }

                readers.is_empty()
            };

            if remove_dependency {
                self.active_readers.remove(dependency);
            }
        }
    }

    fn assert_reader_path_is_ordered(&self, reader: &S) {
        if let Some(scope) = self.resolved_scope_on_reader_path(reader) {
            panic!(
                "okinawa_graph.graph.contract: dependency update reached scope resolved earlier in the active pass {scope:?}"
            );
        }
    }

    fn resolved_scope_on_reader_path(&self, reader: &S) -> Option<S> {
        let mut current = Some(reader.clone());

        for _ in 0..=self.scopes.len() {
            let scope = current?;
            let stored = self
                .scopes
                .get(&scope)
                .expect("dependency reader remains stored");

            if stored.resolved_pass == self.pass_id {
                return Some(scope);
            }

            if stored.executing {
                return None;
            }

            current = stored.parent.clone();
        }

        panic!("okinawa_graph.graph.internal: dependency reader ownership contains a cycle");
    }

    fn assert_occurrence_reusable(&self, key: &OccurrenceKey<S, L>) {
        if self.occurrence_pass(key) == self.pass_id {
            panic!("okinawa_graph.graph.contract: occurrence appeared twice in one pass");
        }

        // Isolated execution can move a node whose old owner is still attached
        // but has not yet confirmed its children. It must not move an ancestor
        // underneath its own descendant (including currently executing scopes).
        if let OccurrenceKey::Scope(scope) = key {
            let mut destination = self.stack.last().map(|frame| frame.scope.clone());

            for _ in 0..=self.scopes.len() {
                let Some(parent) = destination else {
                    break;
                };

                if &parent == scope {
                    panic!(
                        "okinawa_graph.graph.contract: occurrence would create an ownership cycle"
                    );
                }

                destination = self
                    .scopes
                    .get(&parent)
                    .expect("destination ancestor is stored")
                    .parent
                    .clone();
            }

            if destination.is_some() {
                panic!("okinawa_graph.graph.internal: destination ownership contains a cycle");
            }
        }

        let mut current = self.occurrence_parent(key);

        for _ in 0..=self.scopes.len() {
            let Some(ancestor) = current else {
                break;
            };

            let ancestor_scope = self
                .scopes
                .get(&ancestor)
                .expect("occurrence ancestor is stored");

            if ancestor_scope.last_occurred_pass == self.pass_id
                || (ancestor_scope.resolved_pass == self.pass_id && !ancestor_scope.executing)
            {
                panic!(
                    "okinawa_graph.graph.contract: occurrence already appeared through a cached ancestor"
                );
            }

            current = ancestor_scope.parent.clone();
        }

        if current.is_some() {
            panic!("okinawa_graph.graph.internal: occurrence ownership contains a cycle");
        }
    }

    fn contains_occurrence(&self, key: &OccurrenceKey<S, L>) -> bool {
        match key {
            OccurrenceKey::Scope(scope) => self.scopes.contains_key(scope),
            OccurrenceKey::Leaf(leaf) => self.leaves.contains_key(leaf),
        }
    }

    fn occurrence_pass(&self, key: &OccurrenceKey<S, L>) -> u64 {
        match key {
            OccurrenceKey::Scope(scope) => self
                .scopes
                .get(scope)
                .unwrap_or_else(|| {
                    panic!(
                        "okinawa_graph.graph.internal: occurrence pass requested for missing scope"
                    )
                })
                .last_occurred_pass,
            OccurrenceKey::Leaf(leaf) => self
                .leaves
                .get(leaf)
                .unwrap_or_else(|| {
                    panic!(
                        "okinawa_graph.graph.internal: occurrence pass requested for missing leaf"
                    )
                })
                .last_occurred_pass,
        }
    }

    fn occurrence_parent(&self, key: &OccurrenceKey<S, L>) -> Option<S> {
        match key {
            OccurrenceKey::Scope(scope) => self
                .scopes
                .get(scope)
                .unwrap_or_else(|| {
                    panic!(
                        "okinawa_graph.graph.internal: occurrence parent requested for missing scope"
                    )
                })
                .parent
                .clone(),
            OccurrenceKey::Leaf(leaf) => self
                .leaves
                .get(leaf)
                .unwrap_or_else(|| {
                    panic!(
                        "okinawa_graph.graph.internal: occurrence parent requested for missing leaf"
                    )
                })
                .parent
                .clone(),
        }
    }

    fn attach_occurrence(&mut self, key: &OccurrenceKey<S, L>, parent: S) {
        let dirty_child = match key {
            OccurrenceKey::Scope(scope) => {
                let stored = self
                    .scopes
                    .get_mut(scope)
                    .expect("occurrence scope is stored");

                stored.parent = Some(parent.clone());

                stored.subtree_dirty().then(|| scope.clone())
            }
            OccurrenceKey::Leaf(leaf) => {
                self.leaves
                    .get_mut(leaf)
                    .expect("occurrence leaf is stored")
                    .parent = Some(parent.clone());

                None
            }
        };

        self.update_scope_dirty(&parent, |owner| {
            // An open owner starts empty and only appends occurrences. Extracting
            // children is allowed only from unconfirmed old owners, not this frame.
            let position = owner.child_positions.len();

            owner.child_positions.insert(key.clone(), position);
            owner.ordered_children.insert(position, key.clone());

            if let Some(child) = dirty_child {
                owner.dirty_children.insert(position, child);
            }
        });
    }

    fn detach_occurrence(&mut self, key: &OccurrenceKey<S, L>) {
        let parent = match key {
            OccurrenceKey::Scope(scope) => {
                let stored = self
                    .scopes
                    .get_mut(scope)
                    .expect("occurrence scope is stored");

                stored.parent.take().expect("detached scope has an owner")
            }
            OccurrenceKey::Leaf(leaf) => self
                .leaves
                .get_mut(leaf)
                .expect("occurrence leaf is stored")
                .parent
                .take()
                .expect("detached leaf has an owner"),
        };

        self.update_scope_dirty(&parent, |owner| {
            let position = owner
                .child_positions
                .remove(key)
                .expect("detached child link is stored");

            owner.ordered_children.remove(&position);
            owner.dirty_children.remove(&position);
        });
    }

    fn component_root(&self, key: &OccurrenceKey<S, L>) -> OccurrenceKey<S, L> {
        if !self.contains_occurrence(key) {
            panic!("okinawa_graph.graph.internal: component root requested for missing occurrence");
        }

        let mut root = key.clone();
        let mut current = self.occurrence_parent(key);

        for _ in 0..=self.scopes.len() {
            let Some(parent) = current else {
                return root;
            };

            let stored = self.scopes.get(&parent).unwrap_or_else(|| {
                panic!(
                    "okinawa_graph.graph.internal: occurrence ownership references a missing parent"
                )
            });

            root = OccurrenceKey::Scope(parent);
            current = stored.parent.clone();
        }

        panic!("okinawa_graph.graph.internal: occurrence ownership contains a cycle");
    }

    fn is_attached(&self, key: &OccurrenceKey<S, L>) -> bool {
        self.contains_occurrence(key)
            && self
                .root
                .as_ref()
                .is_some_and(|root| self.component_root(key) == OccurrenceKey::Scope(root.clone()))
    }

    fn is_scope_attached(&self, scope: &S) -> bool {
        self.is_attached(&OccurrenceKey::Scope(scope.clone()))
    }

    fn detach_previous_owner(&mut self, key: &OccurrenceKey<S, L>) {
        let Some(old_parent) = self.occurrence_parent(key) else {
            return;
        };

        self.mark_scope_dirty(&old_parent);
        self.detach_occurrence(key);
    }

    fn mark_scope_dirty(&mut self, scope: &S) {
        self.update_scope_dirty(scope, |stored| stored.forced_dirty = true);
        self.propagate_cached_invalidation(scope);
    }

    fn propagate_cached_invalidation(&mut self, scope: &S) {
        let mut current = scope.clone();
        loop {
            let stored = &self.scopes[&current];
            if stored.driver.is_some() {
                break;
            }
            let Some(parent) = stored.parent.clone() else {
                break;
            };
            if self.scopes[&parent].executing {
                // The active parent will validate the child before consuming its result.
                break;
            }
            self.update_scope_dirty(&parent, |stored| stored.forced_dirty = true);
            current = parent;
        }
    }

    /// Publishes only clean/dirty transitions of the whole subtree. A change
    /// to this scope need not travel further if a dirty child already covers it.
    fn update_scope_dirty(&mut self, scope: &S, update: impl FnOnce(&mut StoredScope<S, L, D, V>)) {
        let stored = self.scopes.get_mut(scope).expect("dirty scope is stored");
        let was_dirty = stored.subtree_dirty();

        update(stored);

        let is_dirty = stored.subtree_dirty();

        if was_dirty == is_dirty {
            return;
        }

        let Some(parent) = stored.parent.clone() else {
            return;
        };

        self.update_dirty_branch(scope.clone(), parent, is_dirty);
    }

    /// Updates one child edge and propagates upwards only while the aggregate
    /// changes. Each edge's position is looked up in its current owner.
    fn update_dirty_branch(&mut self, mut child: S, mut parent: S, dirty: bool) {
        loop {
            let stored = self
                .scopes
                .get_mut(&parent)
                .expect("dirty branch owner is stored");
            let position = *stored
                .child_positions
                .get(&OccurrenceKey::Scope(child.clone()))
                .expect("dirty child link belongs to its owner");
            let was_dirty = stored.subtree_dirty();

            if dirty {
                stored.dirty_children.insert(position, child);
            } else {
                stored.dirty_children.remove(&position);
            }

            if was_dirty == stored.subtree_dirty() {
                return;
            }

            let Some(next_parent) = stored.parent.clone() else {
                return;
            };

            child = parent;
            parent = next_parent;
        }
    }

    fn queue_pending_removal(&mut self, key: OccurrenceKey<S, L>) {
        if self.pending_removal_set.insert(key.clone()) {
            self.pending_removals.push(key);
        }
    }

    fn commit_frame(&mut self, scope: &S, frame: ExecutionFrame<S, D>) {
        let old_dependencies = self
            .scopes
            .get(scope)
            .expect("executing scope is stored")
            .dependencies
            .clone();
        let new_dependencies = frame.reads;

        for dependency in old_dependencies.difference(&new_dependencies) {
            if let Some(readers) = self.readers.get_mut(dependency) {
                readers.remove(scope);

                if readers.is_empty() {
                    self.readers.remove(dependency);
                }
            }
        }

        for dependency in new_dependencies.difference(&old_dependencies) {
            self.readers
                .entry(dependency.clone())
                .or_default()
                .insert(scope.clone());
        }

        self.update_scope_dirty(scope, |stored| {
            stored.dependencies = new_dependencies;
            stored.forced_dirty = false;
            stored.invalidated.clear();
        });
    }

    fn first_dirty_scope(&self, scope: &S) -> Option<S> {
        let mut current = scope;

        loop {
            let stored = self
                .scopes
                .get(current)
                .expect("indexed dirty scope is stored");

            if stored.dirty() {
                return Some(current.clone());
            }

            current = stored.dirty_children.first_key_value()?.1;
        }
    }

    fn remove_recursive(
        &mut self,
        key: &OccurrenceKey<S, L>,
        removed: &mut Vec<OccurrenceKey<S, L>>,
    ) {
        match key {
            OccurrenceKey::Scope(scope) => {
                let Some(stored) = self.scopes.remove(scope) else {
                    return;
                };

                for child in stored.ordered_children.into_values().rev() {
                    self.remove_recursive(&child, removed);
                }

                for dependency in stored.dependencies {
                    if let Some(readers) = self.readers.get_mut(&dependency) {
                        readers.remove(scope);

                        if readers.is_empty() {
                            self.readers.remove(&dependency);
                        }
                    }
                }
            }
            OccurrenceKey::Leaf(leaf) => {
                if self.leaves.remove(leaf).is_none() {
                    return;
                }
            }
        }

        self.pending_removal_set.remove(key);
        removed.push(key.clone());
    }
}

#[cfg(test)]
mod dirty_index_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod movement_tests;
