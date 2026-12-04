use std::cell::RefCell;
use std::rc::Rc;

use crate::erased::{
    ErasedRecomposeScope,
    ErasedRecomposeScopeHolder,
};
use crate::key::RecomposeScopeKey;
use crate::listener::{
    CacheValidity,
    RecomposeScopeEvent,
    RecomposeScopeListener,
};

type RecomposeScopeCalculation<I, O> = dyn FnMut(I) -> O;

struct RecomposeScope<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    calculation: Option<Box<RecomposeScopeCalculation<I, O>>>,
    input: Option<I>,
    output: Option<O>,
    executing: bool,
}

/// Reference-counted holder for one repeatable computation.
///
/// User calculations receive only their input. Scope listeners, slot-group
/// listeners and state-family listeners are supplied independently through
/// explicit low-level methods or the corresponding thread-local helpers.
pub struct RecomposeScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    scope: Rc<RefCell<RecomposeScope<I, O>>>,
}

impl<I, O> RecomposeScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    pub fn new(calculation: impl FnMut(I) -> O + 'static) -> Self {
        Self {
            scope: Rc::new(RefCell::new(RecomposeScope {
                calculation: Some(Box::new(calculation)),
                input: None,
                output: None,
                executing: false,
            })),
        }
    }

    pub fn key(&self) -> RecomposeScopeKey {
        RecomposeScopeKey::from_allocation(Rc::clone(&self.scope))
    }

    pub fn erased(&self) -> ErasedRecomposeScopeHolder {
        ErasedRecomposeScopeHolder::from_allocation(Rc::clone(&self.scope))
    }

    pub fn cached_output(&self) -> Option<O> {
        self.scope.borrow().output.clone()
    }

    /// Calls this scope with the supplied input and returns its current value.
    ///
    /// Every call reports an occurrence, even when a valid cached output is reused.
    /// Changed input or invalid cache executes the calculation. Isolated
    /// recomposition uses the separate last-input path without a new occurrence.
    pub fn call_with_listener(&self, listener: &dyn RecomposeScopeListener, input: I) -> O {
        let erased = self.erased();
        let key = erased.key();

        listener.on_scope_occurrence(erased);

        let (has_cache, input_changed) = {
            let state = self.scope.borrow();

            (
                state.output.is_some(),
                state
                    .input
                    .as_ref()
                    .is_none_or(|previous| previous != &input),
            )
        };

        let must_execute =
            !has_cache || input_changed || listener.validate_scope(&key) != CacheValidity::Valid;

        let output = if must_execute {
            execute(&self.scope, key.clone(), listener, input)
        } else {
            self.scope
                .borrow()
                .output
                .clone()
                .expect("validated scope has cached output")
        };

        listener.on_scope_event(RecomposeScopeEvent::CacheReturned(key));

        output
    }
}

fn execute<I, O>(
    scope: &RefCell<RecomposeScope<I, O>>,
    key: RecomposeScopeKey,
    listener: &dyn RecomposeScopeListener,
    input: I,
) -> O
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    let (mut calculation, previous_output) = {
        let mut scope = scope.borrow_mut();

        if scope.executing {
            panic!("okinawa_scope.scope.contract: reentrant scope execution");
        }

        scope.executing = true;

        (
            scope
                .calculation
                .take()
                .expect("scope calculation is available"),
            scope.output.clone(),
        )
    };

    listener.on_scope_event(RecomposeScopeEvent::Opened(key.clone()));

    let output = calculation(input.clone());
    let output_changed = previous_output.as_ref() != Some(&output);

    {
        let mut scope = scope.borrow_mut();

        scope.calculation = Some(calculation);
        scope.input = Some(input);
        scope.output = Some(output.clone());
        scope.executing = false;
    }

    listener.on_scope_event(RecomposeScopeEvent::Closed {
        key,
        output_changed,
    });

    output
}

impl<I, O> ErasedRecomposeScope for RefCell<RecomposeScope<I, O>>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn recompose_with_listener(
        &self,
        key: RecomposeScopeKey,
        listener: &dyn RecomposeScopeListener,
    ) {
        let input = self.borrow().input.clone().expect(
            "okinawa_scope.scope.contract: scope recomposed before its initial input was cached",
        );
        execute(self, key, listener, input);
    }
}

impl<I, O> Clone for RecomposeScopeHolder<I, O>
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

impl<I, O> PartialEq for RecomposeScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.scope, &other.scope)
    }
}

impl<I, O> Eq for RecomposeScopeHolder<I, O>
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

    impl RecomposeScopeListener for UnusedListener {
        fn on_scope_occurrence(&self, _scope: ErasedRecomposeScopeHolder) {
            unreachable!()
        }

        fn validate_scope(&self, _key: &RecomposeScopeKey) -> CacheValidity {
            unreachable!()
        }

        fn on_scope_event(&self, _event: RecomposeScopeEvent) {
            unreachable!()
        }
    }

    #[test]
    #[should_panic(
        expected = "okinawa_scope.scope.contract: scope recomposed before its initial input was cached"
    )]
    fn recomposing_before_initial_input_is_cached_panics() {
        let scope = RecomposeScopeHolder::new(|()| ());

        scope.erased().recompose_with_listener(&UnusedListener);
    }

    struct RecordingListener {
        events: RefCell<Vec<RecomposeScopeEvent>>,
    }

    impl RecomposeScopeListener for RecordingListener {
        fn on_scope_occurrence(&self, _scope: ErasedRecomposeScopeHolder) {}

        fn validate_scope(&self, _key: &RecomposeScopeKey) -> CacheValidity {
            unreachable!()
        }

        fn on_scope_event(&self, event: RecomposeScopeEvent) {
            self.events.borrow_mut().push(event);
        }
    }

    struct HolderRecordingListener {
        holders: RefCell<Vec<ErasedRecomposeScopeHolder>>,
    }

    impl RecomposeScopeListener for HolderRecordingListener {
        fn on_scope_occurrence(&self, scope: ErasedRecomposeScopeHolder) {
            self.holders.borrow_mut().push(scope);
        }

        fn validate_scope(&self, _key: &RecomposeScopeKey) -> CacheValidity {
            CacheValidity::Valid
        }

        fn on_scope_event(&self, _event: RecomposeScopeEvent) {}
    }

    #[test]
    fn occurrences_reuse_the_scope_allocation_as_erased_holder() {
        let scope = RecomposeScopeHolder::new(|()| 1_u32);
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
        let scope = RecomposeScopeHolder::new(|()| -> () { panic!("boom") });
        let listener = RecordingListener {
            events: RefCell::new(Vec::new()),
        };

        assert!(
            catch_unwind(AssertUnwindSafe(|| scope.call_with_listener(&listener, (),))).is_err()
        );
        assert_eq!(
            listener.events.into_inner(),
            vec![RecomposeScopeEvent::Opened(scope.key())]
        );
    }
}
