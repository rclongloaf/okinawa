use std::cell::RefCell;
use std::fmt;
use std::hash::Hash;
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
    resume_unwind,
};
use std::rc::Rc;

use okinawa_graph::{
    CacheStatus,
    InvalidationGraph,
    OccurrenceKey,
};
use okinawa_lifecycle::{
    LifecycleObserverHolder,
    LifecycleOccurrenceListener,
};
use okinawa_lifecycle_tls::with_lifecycle_occurrence_listener;
use okinawa_scope::{
    CacheValidity,
    ErasedRestartableScopeHolder,
    ScopeEvent,
    ScopeKey,
    ScopeListener,
    ScopeOccurrence,
};
use okinawa_scope_tls::with_scope_listener;

use crate::LifecycleBatch;

/// Constraint for an integration-owned dependency reference.
pub trait ExternalDependency: Clone + Eq + Hash + fmt::Debug + 'static {}

impl<T> ExternalDependency for T where T: Clone + Eq + Hash + fmt::Debug + 'static {}

/// Explicit external dependency event accepted by a recomposer adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DependencyEvent<D>
where
    D: ExternalDependency,
{
    Read(D),
    /// A pre-mutation write attempt, including an equivalent write.
    Write(D),
    Changed(D),
}

struct RecomposerState<D>
where
    D: ExternalDependency,
{
    initialized: bool,
    poisoned: bool,
    disposed: bool,
    dispatching_lifecycle: bool,
    root_scope: Option<ScopeKey>,
    root_output_initialized: bool,
    graph: InvalidationGraph<ScopeKey, LifecycleObserverHolder, D, ErasedRestartableScopeHolder>,
    lifecycle: LifecycleBatch,
}

impl<D> RecomposerState<D>
where
    D: ExternalDependency,
{
    fn new() -> Self {
        Self {
            initialized: false,
            poisoned: false,
            disposed: false,
            dispatching_lifecycle: false,
            root_scope: None,
            root_output_initialized: false,
            graph: InvalidationGraph::new(),
            lifecycle: LifecycleBatch::default(),
        }
    }

    fn assert_usable(&self) {
        if self.poisoned {
            panic!("okinawa_recomposer.contract: poisoned recomposer reused");
        }

        if self.disposed {
            panic!("okinawa_recomposer.contract: disposed recomposer reused");
        }
    }

    fn record_scope_occurrence(&mut self, scope: ScopeOccurrence) {
        match scope {
            ScopeOccurrence::Restartable(driver) => {
                let key = driver.key();
                let occurrence = self
                    .graph
                    .record_restartable_occurrence(key.clone(), driver);
                if occurrence.parent.is_none() {
                    self.root_scope = Some(key);
                }
            }
            ScopeOccurrence::Cached(key) => {
                self.graph.record_cached_occurrence(key);
            }
        }
    }

    fn record_lifecycle_occurrence(&mut self, observer: LifecycleObserverHolder) {
        let occurrence = self.graph.record_leaf_occurrence(observer.clone());

        if occurrence.fresh {
            self.lifecycle.stage_activation(observer);
        }
    }

    fn open_scope(&mut self, key: ScopeKey) {
        self.graph.open_scope(key);
    }

    fn close_scope(&mut self, key: &ScopeKey, output_changed: bool) {
        let is_root = self.root_scope.as_ref() == Some(key);

        if is_root && self.root_output_initialized && output_changed {
            panic!(
                "okinawa_recomposer.contract: root scope output changed after initial calculation"
            );
        }

        self.graph.close_scope(key, true);

        if is_root {
            self.root_output_initialized = true;
        }

        if output_changed {
            self.graph.scope_output_changed(key);
        }
    }

    fn record_read(&mut self, dependency: D) {
        self.graph.record_read(dependency);
    }

    fn record_write_attempt(&mut self, dependency: D) {
        if self.graph.has_read_write_conflict(&dependency) {
            panic!(
                "okinawa_recomposer.contract: dependency write attempted after an earlier read in the active pass: {dependency:?}"
            );
        }
    }

    fn mark_scope_resolved(&mut self, key: &ScopeKey) {
        self.graph.mark_scope_resolved(key);
    }

    fn invalidate(&mut self, dependency: D) {
        self.graph.invalidate(dependency);
    }

    fn driver(&self, key: &ScopeKey) -> Option<ErasedRestartableScopeHolder> {
        self.graph.driver(key)
    }

    fn next_pending(&self) -> Option<ScopeKey> {
        self.graph.next_pending()
    }

    fn cache_status(&self, key: &ScopeKey) -> CacheStatus<ScopeKey> {
        self.graph.cache_status(key)
    }

    fn begin_pass(&mut self) {
        assert!(
            !self.dispatching_lifecycle,
            "okinawa_recomposer.contract: composition during lifecycle dispatch",
        );

        self.graph.begin_pass();
    }

    fn end_pass(&mut self, successful: bool) {
        self.graph.end_pass(successful);
    }

    fn abort_pass_if_active(&mut self) {
        if self.graph.pass_active() {
            self.graph.end_pass(false);
        }
    }

    fn finalize_pending_removals(&mut self) {
        let removed = self.graph.finalize_pending_removals();

        self.cleanup_removed_nodes(removed);
    }

    fn cleanup_removed_nodes(
        &mut self,
        removed: Vec<OccurrenceKey<ScopeKey, LifecycleObserverHolder>>,
    ) {
        for occurrence in removed {
            if let OccurrenceKey::Leaf(observer) = occurrence {
                self.lifecycle.retire(observer);
            }
        }
    }

    fn take_lifecycle(&mut self) -> LifecycleBatch {
        std::mem::take(&mut self.lifecycle)
    }
}

/// Example adapter from independent scope and lifecycle crates to the graph core.
#[derive(Clone)]
pub struct Recomposer<D>
where
    D: ExternalDependency,
{
    core: Rc<RefCell<RecomposerState<D>>>,
}

impl<D> Default for Recomposer<D>
where
    D: ExternalDependency,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<D> Recomposer<D>
where
    D: ExternalDependency,
{
    pub fn new() -> Self {
        Self {
            core: Rc::new(RefCell::new(RecomposerState::new())),
        }
    }

    /// Whether a calculation or lifecycle callback previously panicked.
    pub fn is_poisoned(&self) -> bool {
        self.core.borrow().poisoned
    }

    pub(crate) fn assert_usable(&self) {
        self.core.borrow().assert_usable();
    }

    pub(crate) fn poison(&self) {
        self.core.borrow_mut().poisoned = true;
    }

    /// Delivers one explicit integration-owned dependency event.
    pub fn dependency_event(&self, event: DependencyEvent<D>) {
        let mut core = self.core.borrow_mut();

        // Final lifecycle callbacks may use state, but the graph is already
        // retired and must not acquire new subscriptions or pending work.
        if core.disposed && core.dispatching_lifecycle {
            return;
        }

        core.assert_usable();

        match event {
            DependencyEvent::Read(dependency) => {
                core.record_read(dependency);
            }
            DependencyEvent::Write(dependency) => {
                core.record_write_attempt(dependency);
            }
            DependencyEvent::Changed(dependency) => {
                core.invalidate(dependency);
            }
        }
    }

    fn validate_cached(&self, key: &ScopeKey) -> CacheValidity {
        loop {
            let candidate = match self.core.borrow().cache_status(key) {
                CacheStatus::Valid => return CacheValidity::Valid,
                CacheStatus::Invalid => return CacheValidity::Invalid,
                CacheStatus::DirtyDescendant(candidate) => candidate,
            };

            let scope = self
                .core
                .borrow()
                .driver(&candidate)
                .expect("dirty descendant remains retained");

            scope.recompose_with_listener(&RecomposerScopeListener::new(self.clone()));
        }
    }

    /// Evaluates pending scopes, then dispatches lifecycle once after the pass.
    ///
    /// Changes made by lifecycle callbacks remain pending for the next call;
    /// they do not restart this drain. A calculation or lifecycle panic poisons
    /// this recomposer and propagates without retry.
    pub fn recompose(&self) {
        self.assert_usable();
        #[cfg(feature = "profiling")]
        let _profile = tracing::info_span!("okinawa.pending").entered();

        self.with_pass(|| {
            loop {
                let candidate = self.core.borrow().next_pending();
                let Some(candidate) = candidate else {
                    break;
                };

                let scope = self
                    .core
                    .borrow()
                    .driver(&candidate)
                    .expect("pending scope remains retained");
                scope.recompose_with_listener(&RecomposerScopeListener::new(self.clone()));
            }
        });
    }

    // Only dispatch after successful reconciliation, outside the graph pass.
    // State context installed by the assembly is still active.
    fn dispatch_lifecycle(&self) {
        #[cfg(feature = "profiling")]
        let _profile = tracing::info_span!("okinawa.lifecycle").entered();

        self.with_lifecycle_dispatch(|| {
            let mut lifecycle = self.core.borrow_mut().take_lifecycle();

            lifecycle.dispatch();
        });
    }

    /// Permanently closes this recomposer and all of its clones.
    ///
    /// Retires the graph and dispatches pending lifecycle transitions before
    /// returning: active observers are deactivated in reverse structural order.
    /// No scope is recalculated.
    /// Requires a usable recomposer outside a pass or lifecycle dispatch.
    /// Repeated disposal and later composition operations panic. Final callbacks
    /// may use externally installed state listeners; their events are ignored
    /// by this closed graph. A panic propagates without rollback or retry.
    pub fn dispose(&self) {
        self.with_lifecycle_dispatch(|| {
            let mut graph = {
                let mut core = self.core.borrow_mut();

                core.disposed = true;
                core.root_scope = None;

                std::mem::take(&mut core.graph)
            };

            // Release scope captures outside the recomposer RefCell borrow.
            for occurrence in graph.clear() {
                if let OccurrenceKey::Leaf(observer) = occurrence {
                    self.core.borrow_mut().lifecycle.retire(observer);
                }
            }

            let mut lifecycle = self.core.borrow_mut().take_lifecycle();

            lifecycle.dispatch();
        });
    }

    fn with_lifecycle_dispatch(&self, body: impl FnOnce()) {
        {
            let mut core = self.core.borrow_mut();

            core.assert_usable();

            if core.graph.pass_active() {
                panic!("okinawa_recomposer.contract: lifecycle dispatch during an active pass");
            }

            if core.dispatching_lifecycle {
                panic!("okinawa_recomposer.contract: nested lifecycle dispatch");
            }

            core.dispatching_lifecycle = true;
        }

        let result = catch_unwind(AssertUnwindSafe(body));

        self.core.borrow_mut().dispatching_lifecycle = false;

        if let Err(payload) = result {
            self.poison();
            resume_unwind(payload);
        }
    }

    /// Runs this recomposer's non-retained initial body exactly once.
    ///
    /// The body must call exactly one root restartable scope. That scope owns or
    /// borrows any root storage/lifecycle values it needs; every other scope or
    /// lifecycle occurrence must be produced below it. Later work is driven
    /// exclusively by the retained scope graph.
    ///
    /// The root's first successful calculation establishes its output. Every
    /// later root calculation must return an equivalent value (`PartialEq`):
    /// this recomposer has no consumer for a changed root output. A violation
    /// panics and poisons the recomposer, without rolling back user changes.
    /// Lifecycle callbacks run after the successful pass and before returning,
    /// just as in [`Self::recompose`].
    pub fn run_initial<R>(&self, body: impl FnOnce() -> R) -> R {
        self.assert_usable();

        self.with_pass(
            || {
                {
                    let mut core = self
                        .core
                        .borrow_mut();

                    if core.initialized {
                        panic!("okinawa_recomposer.contract: initial body invoked twice");
                    }

                    core.initialized = true;
                }

                let result = body();

                if !self
                    .core
                    .borrow()
                    .graph
                    .has_root()
                {
                    panic!(
                        "okinawa_recomposer.contract: initial body produced no root restartable scope occurrence"
                    );
                }

                result
            },
        )
    }

    fn with_pass<R>(&self, body: impl FnOnce() -> R) -> R {
        self.with_recomposer_listeners(|| {
            self.core.borrow_mut().begin_pass();

            let result = catch_unwind(AssertUnwindSafe(|| {
                let value = body();

                self.core.borrow_mut().end_pass(true);
                self.finalize_pending_removals();

                value
            }));

            match result {
                Ok(value) => {
                    self.dispatch_lifecycle();

                    value
                }
                Err(payload) => {
                    self.core.borrow_mut().abort_pass_if_active();
                    self.poison();

                    resume_unwind(payload)
                }
            }
        })
    }

    fn with_recomposer_listeners<R>(&self, body: impl FnOnce() -> R) -> R {
        let scope_listener: Rc<dyn ScopeListener> =
            Rc::new(RecomposerScopeListener::new(self.clone()));
        let lifecycle_listener: Rc<dyn LifecycleOccurrenceListener> =
            Rc::new(RecomposerLifecycleOccurrenceListener::new(self.clone()));

        with_scope_listener(scope_listener, || {
            with_lifecycle_occurrence_listener(lifecycle_listener, body)
        })
    }

    fn finalize_pending_removals(&self) {
        self.core.borrow_mut().finalize_pending_removals();
    }
}

struct RecomposerScopeListener<D>
where
    D: ExternalDependency,
{
    recomposer: Recomposer<D>,
}

impl<D> RecomposerScopeListener<D>
where
    D: ExternalDependency,
{
    fn new(recomposer: Recomposer<D>) -> Self {
        Self { recomposer }
    }
}

impl<D> ScopeListener for RecomposerScopeListener<D>
where
    D: ExternalDependency,
{
    fn on_scope_occurrence(&self, scope: ScopeOccurrence) {
        self.recomposer.assert_usable();

        let mut core = self.recomposer.core.borrow_mut();

        core.record_scope_occurrence(scope);
    }

    fn validate_scope(&self, key: &ScopeKey) -> CacheValidity {
        self.recomposer.validate_cached(key)
    }

    fn on_scope_event(&self, event: ScopeEvent) {
        match event {
            ScopeEvent::Opened(key) => {
                self.recomposer.core.borrow_mut().open_scope(key);
            }
            ScopeEvent::Closed {
                key,
                output_changed,
            } => {
                self.recomposer
                    .core
                    .borrow_mut()
                    .close_scope(&key, output_changed);
            }
            ScopeEvent::CacheReturned(key) => {
                self.recomposer.core.borrow_mut().mark_scope_resolved(&key);
            }
        }
    }
}

struct RecomposerLifecycleOccurrenceListener<D>
where
    D: ExternalDependency,
{
    recomposer: Recomposer<D>,
}

impl<D> RecomposerLifecycleOccurrenceListener<D>
where
    D: ExternalDependency,
{
    fn new(recomposer: Recomposer<D>) -> Self {
        Self { recomposer }
    }
}

impl<D> LifecycleOccurrenceListener for RecomposerLifecycleOccurrenceListener<D>
where
    D: ExternalDependency,
{
    fn on_lifecycle_occurrence(&self, observer: LifecycleObserverHolder) {
        self.recomposer.assert_usable();
        self.recomposer
            .core
            .borrow_mut()
            .record_lifecycle_occurrence(observer);
    }
}
