use std::cell::RefCell;
use std::rc::Rc;

use super::erased::{
    ErasedRestartableScope,
    ErasedRestartableScopeHolder,
};
use crate::common::ScopeCache;
use crate::{
    CacheValidity,
    ScopeEvent,
    ScopeKey,
    ScopeListener,
    ScopeOccurrence,
};

type RestartableScopeCalculation<I, O> = dyn FnMut(I) -> O;

struct RestartableScope<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    calculation: Option<Box<RestartableScopeCalculation<I, O>>>,
    cache: ScopeCache<I, O>,
}

/// Reference-counted holder for one repeatable computation.
///
/// User calculations receive only their input. Scope listeners, slot-group
/// listeners and state-family listeners are supplied independently through
/// explicit low-level methods or the corresponding thread-local helpers.
pub struct RestartableScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    scope: Rc<RefCell<RestartableScope<I, O>>>,
}

impl<I, O> RestartableScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    pub fn new(calculation: impl FnMut(I) -> O + 'static) -> Self {
        Self {
            scope: Rc::new(RefCell::new(RestartableScope {
                calculation: Some(Box::new(calculation)),
                cache: ScopeCache::new(),
            })),
        }
    }

    pub fn key(&self) -> ScopeKey {
        ScopeKey::from_allocation(Rc::clone(&self.scope))
    }

    pub fn erased(&self) -> ErasedRestartableScopeHolder {
        ErasedRestartableScopeHolder::from_allocation(Rc::clone(&self.scope))
    }

    pub fn cached_output(&self) -> Option<O> {
        self.scope.borrow().cache.output().cloned()
    }

    /// Calls this scope with the supplied input and returns its current value.
    ///
    /// Every call reports an occurrence, even when a valid cached output is reused.
    /// Changed input or invalid cache executes the calculation. Isolated
    /// recomposition uses the separate last-input path without a new occurrence.
    pub fn call_with_listener(&self, listener: &dyn ScopeListener, input: I) -> O {
        let erased = self.erased();
        let key = erased.key();

        listener.on_scope_occurrence(ScopeOccurrence::Restartable(erased));

        let input_matches = self.scope.borrow().cache.matches(&input);
        let output = if !input_matches || listener.validate_scope(&key) != CacheValidity::Valid {
            execute(&self.scope, key.clone(), listener, input)
        } else {
            self.cached_output()
                .expect("validated scope has cached output")
        };

        listener.on_scope_event(ScopeEvent::CacheReturned(key));

        output
    }
}

fn execute<I, O>(
    scope: &RefCell<RestartableScope<I, O>>,
    key: ScopeKey,
    listener: &dyn ScopeListener,
    input: I,
) -> O
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    let (mut calculation, previous_output) = {
        let mut scope = scope.borrow_mut();

        scope.cache.begin();

        (
            scope
                .calculation
                .take()
                .expect("scope calculation is available"),
            scope.cache.output().cloned(),
        )
    };

    listener.on_scope_event(ScopeEvent::Opened(key.clone()));

    let output = calculation(input.clone());
    let output_changed = previous_output.as_ref() != Some(&output);

    {
        let mut scope = scope.borrow_mut();

        scope.calculation = Some(calculation);
        scope.cache.finish(input, output.clone());
    }

    listener.on_scope_event(ScopeEvent::Closed {
        key,
        output_changed,
    });

    output
}

impl<I, O> ErasedRestartableScope for RefCell<RestartableScope<I, O>>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn recompose_with_listener(&self, key: ScopeKey, listener: &dyn ScopeListener) {
        let input = self.borrow().cache.input().cloned().expect(
            "okinawa_scope.scope.contract: scope recomposed before its initial input was cached",
        );
        execute(self, key, listener, input);
    }
}

impl<I, O> Clone for RestartableScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn clone(&self) -> Self {
        Self {
            scope: Rc::clone(&self.scope),
        }
    }
}

impl<I, O> PartialEq for RestartableScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.scope, &other.scope)
    }
}

impl<I, O> Eq for RestartableScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
}

#[cfg(test)]
mod tests {
    use std::panic::{
        AssertUnwindSafe,
        catch_unwind,
    };

    use super::*;

    struct UnusedListener;

    impl ScopeListener for UnusedListener {
        fn on_scope_occurrence(&self, _scope: ScopeOccurrence) {
            unreachable!()
        }

        fn validate_scope(&self, _key: &ScopeKey) -> CacheValidity {
            unreachable!()
        }

        fn on_scope_event(&self, _event: ScopeEvent) {
            unreachable!()
        }
    }

    #[test]
    #[should_panic(
        expected = "okinawa_scope.scope.contract: scope recomposed before its initial input was cached"
    )]
    fn recomposing_before_initial_input_is_cached_panics() {
        let scope = RestartableScopeHolder::new(|()| ());

        scope.erased().recompose_with_listener(&UnusedListener);
    }

    struct RecordingListener {
        events: RefCell<Vec<ScopeEvent>>,
    }

    impl ScopeListener for RecordingListener {
        fn on_scope_occurrence(&self, _scope: ScopeOccurrence) {}

        fn validate_scope(&self, _key: &ScopeKey) -> CacheValidity {
            unreachable!()
        }

        fn on_scope_event(&self, event: ScopeEvent) {
            self.events.borrow_mut().push(event);
        }
    }

    struct HolderRecordingListener {
        holders: RefCell<Vec<ScopeOccurrence>>,
    }

    impl ScopeListener for HolderRecordingListener {
        fn on_scope_occurrence(&self, scope: ScopeOccurrence) {
            self.holders.borrow_mut().push(scope);
        }

        fn validate_scope(&self, _key: &ScopeKey) -> CacheValidity {
            CacheValidity::Valid
        }

        fn on_scope_event(&self, _event: ScopeEvent) {}
    }

    #[test]
    fn occurrences_reuse_the_scope_allocation_as_erased_holder() {
        let scope = RestartableScopeHolder::new(|()| 1_u32);
        let listener = HolderRecordingListener {
            holders: RefCell::new(Vec::new()),
        };

        assert_eq!(scope.call_with_listener(&listener, (),), 1);
        assert_eq!(scope.call_with_listener(&listener, (),), 1);

        let holders = listener.holders.borrow();

        assert_eq!(holders[0], holders[1]);
    }

    #[test]
    fn calculation_panic_unwinds_without_a_closed_event() {
        let scope = RestartableScopeHolder::new(|()| -> () { panic!("boom") });
        let listener = RecordingListener {
            events: RefCell::new(Vec::new()),
        };

        assert!(
            catch_unwind(AssertUnwindSafe(|| scope.call_with_listener(&listener, (),))).is_err()
        );
        assert_eq!(
            listener.events.into_inner(),
            vec![ScopeEvent::Opened(scope.key())]
        );
    }
}
