use std::collections::HashMap;
use std::collections::hash_map::Entry;

use okinawa_lifecycle::LifecycleObserverHolder;

#[derive(Clone, Copy)]
enum PendingTransition {
    Activating(usize),
    Deactivating,
    DeactivatingThenActivating(usize),
    CancellingActivation(usize),
}

/// Deferred lifecycle transitions selected by this recomposer implementation.
///
/// The ordering and cancellation rules are adapter policy. They deliberately
/// do not live in the feature crates or `okinawa-graph`.
/// An identity index makes staging and cancellation expected amortized O(1).
/// Cancelled queue entries remain empty until dispatch, preserving event order.
/// Reoccurrence retains a pending deactivation and stages a new activation.
#[derive(Default)]
pub struct LifecycleBatch {
    pending: HashMap<LifecycleObserverHolder, PendingTransition>,
    activating: Vec<Option<LifecycleObserverHolder>>,
    deactivating: Vec<LifecycleObserverHolder>,
    cancelling_activation: Vec<Option<LifecycleObserverHolder>>,
}

impl LifecycleBatch {
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub(crate) fn stage_activation(&mut self, observer: LifecycleObserverHolder) {
        match self.pending.entry(observer) {
            Entry::Occupied(mut entry) => {
                let index = self.activating.len();

                let transition = match *entry.get() {
                    PendingTransition::Deactivating => {
                        PendingTransition::DeactivatingThenActivating(index)
                    }
                    PendingTransition::CancellingActivation(cancelled_index) => {
                        self.cancelling_activation[cancelled_index] = None;

                        PendingTransition::Activating(index)
                    }
                    PendingTransition::Activating(_)
                    | PendingTransition::DeactivatingThenActivating(_) => {
                        panic!("okinawa_recomposer.lifecycle.contract: observer staged twice");
                    }
                };

                self.activating.push(Some(entry.key().clone()));
                entry.insert(transition);
            }
            Entry::Vacant(entry) => {
                let index = self.activating.len();

                self.activating.push(Some(entry.key().clone()));
                entry.insert(PendingTransition::Activating(index));
            }
        }
    }

    pub(crate) fn retire(&mut self, observer: LifecycleObserverHolder) {
        match self.pending.entry(observer) {
            Entry::Occupied(mut entry) => {
                match *entry.get() {
                    PendingTransition::Activating(index) => {
                        self.activating[index] = None;
                    }
                    PendingTransition::DeactivatingThenActivating(index) => {
                        self.activating[index] = None;
                        entry.insert(PendingTransition::Deactivating);

                        return;
                    }
                    PendingTransition::Deactivating
                    | PendingTransition::CancellingActivation(_) => {
                        panic!("okinawa_recomposer.lifecycle.contract: observer retired twice");
                    }
                }

                let index = self.cancelling_activation.len();

                self.cancelling_activation.push(Some(entry.key().clone()));
                entry.insert(PendingTransition::CancellingActivation(index));
            }
            Entry::Vacant(entry) => {
                self.deactivating.push(entry.key().clone());
                entry.insert(PendingTransition::Deactivating);
            }
        }
    }

    /// Runs closings before openings, skipping cancelled entries.
    ///
    /// Detaches all queues and clears their index before invoking user code.
    /// If a callback panics, the remaining events are dropped, not retained for
    /// retry. Dispatch is linear in staged entries, including cancelled ones.
    pub fn dispatch(&mut self) {
        let Self {
            pending: _,
            activating,
            deactivating,
            cancelling_activation,
        } = std::mem::take(self);

        for observer in deactivating {
            observer.dispatch_deactivated();
        }

        for observer in cancelling_activation.into_iter().flatten() {
            observer.dispatch_activation_cancelled();
        }

        for observer in activating.into_iter().flatten() {
            observer.dispatch_activated();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{
        Cell,
        RefCell,
    };
    use std::panic::{
        AssertUnwindSafe,
        catch_unwind,
    };
    use std::rc::Rc;

    use okinawa_lifecycle::{
        LifecycleObserver,
        LifecycleObserverHolder,
    };

    use super::LifecycleBatch;

    type Events = Rc<RefCell<Vec<(&'static str, &'static str)>>>;

    struct RecordingObserver {
        name: &'static str,
        events: Events,
    }

    impl LifecycleObserver for RecordingObserver {
        fn on_activated(&mut self) {
            self.events.borrow_mut().push((self.name, "activated"));
        }

        fn on_deactivated(&mut self) {
            self.events.borrow_mut().push((self.name, "deactivated"));
        }

        fn on_activation_cancelled(&mut self) {
            self.events
                .borrow_mut()
                .push((self.name, "activation_cancelled"));
        }
    }

    fn recording_observer() -> (LifecycleObserverHolder, Events) {
        let events = Rc::new(RefCell::new(Vec::new()));
        let observer = named_observer("observer", &events);

        (observer, events)
    }

    fn named_observer(name: &'static str, events: &Events) -> LifecycleObserverHolder {
        LifecycleObserverHolder::new(RecordingObserver {
            name,
            events: Rc::clone(events),
        })
    }

    #[test]
    fn retirement_before_first_dispatch_cancels_activation() {
        let (observer, events) = recording_observer();
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());
        batch.retire(observer);
        batch.dispatch();

        assert_eq!(*events.borrow(), [("observer", "activation_cancelled")]);
    }

    #[test]
    fn a_reoccurrence_dispatches_deactivation_then_activation() {
        let (observer, events) = recording_observer();
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());
        batch.dispatch();
        batch.retire(observer.clone());
        batch.stage_activation(observer);

        assert!(!batch.is_empty());

        batch.dispatch();

        assert_eq!(
            *events.borrow(),
            [
                ("observer", "activated"),
                ("observer", "deactivated"),
                ("observer", "activated"),
            ]
        );
    }

    #[test]
    fn retiring_reactivations_keeps_one_deactivation_without_cancellation() {
        let (observer, events) = recording_observer();
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());
        batch.dispatch();
        events.borrow_mut().clear();

        batch.retire(observer.clone());

        for _ in 0..3 {
            batch.stage_activation(observer.clone());
            batch.retire(observer.clone());
        }

        assert_eq!(batch.pending.len(), 1);
        assert_eq!(batch.deactivating.len(), 1);
        assert!(batch.activating.iter().all(Option::is_none));
        assert!(batch.cancelling_activation.is_empty());

        batch.dispatch();

        assert_eq!(*events.borrow(), [("observer", "deactivated")]);
        assert!(batch.is_empty());

        batch.stage_activation(observer);
        batch.dispatch();

        assert_eq!(
            *events.borrow(),
            [("observer", "deactivated"), ("observer", "activated"),]
        );
    }

    #[test]
    fn a_reoccurrence_after_cancelled_activation_is_activated() {
        let (observer, events) = recording_observer();
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());
        batch.retire(observer.clone());
        batch.stage_activation(observer);
        batch.dispatch();

        assert_eq!(*events.borrow(), [("observer", "activated")]);
    }

    #[test]
    fn cancelling_a_middle_activation_preserves_surviving_order() {
        let events = Events::default();
        let [a, b, c] = ["a", "b", "c"].map(|name| named_observer(name, &events));
        let mut batch = LifecycleBatch::default();

        for observer in [&a, &b, &c] {
            batch.stage_activation(observer.clone());
        }

        batch.retire(b);

        assert_eq!(batch.activating.len(), 3);
        assert!(batch.activating[1].is_none());

        batch.dispatch();

        assert_eq!(
            *events.borrow(),
            [
                ("b", "activation_cancelled"),
                ("a", "activated"),
                ("c", "activated"),
            ]
        );
        assert!(batch.is_empty());
        assert!(batch.activating.is_empty());
        assert!(batch.cancelling_activation.is_empty());
    }

    #[test]
    fn repeated_reoccurrences_append_activation_at_the_latest_position() {
        let events = Events::default();
        let [a, b, c] = ["a", "b", "c"].map(|name| named_observer(name, &events));
        let mut batch = LifecycleBatch::default();

        for observer in [&a, &b, &c] {
            batch.stage_activation(observer.clone());
        }

        for _ in 0..3 {
            batch.retire(b.clone());
            batch.stage_activation(b.clone());
        }

        assert_eq!(batch.pending.len(), 3);

        batch.dispatch();

        assert_eq!(
            *events.borrow(),
            [("a", "activated"), ("c", "activated"), ("b", "activated"),]
        );
        assert!(batch.is_empty());
    }

    #[test]
    fn reactivation_preserves_deactivation_order_and_dispatch_phases() {
        let events = Events::default();
        let [a, b, c, d, e] = ["a", "b", "c", "d", "e"].map(|name| named_observer(name, &events));
        let mut batch = LifecycleBatch::default();

        for observer in [&a, &b, &c] {
            batch.stage_activation(observer.clone());
        }

        batch.dispatch();
        events.borrow_mut().clear();

        for observer in [&a, &b, &c] {
            batch.retire(observer.clone());
        }

        batch.stage_activation(b);

        assert_eq!(batch.deactivating.len(), 3);

        batch.stage_activation(d);
        batch.stage_activation(e.clone());
        batch.retire(e);
        batch.dispatch();

        assert_eq!(
            *events.borrow(),
            [
                ("a", "deactivated"),
                ("b", "deactivated"),
                ("c", "deactivated"),
                ("e", "activation_cancelled"),
                ("b", "activated"),
                ("d", "activated"),
            ]
        );
    }

    #[test]
    fn repeated_reactivation_keeps_original_closing_and_latest_opening_order() {
        let events = Events::default();
        let [a, b, c] = ["a", "b", "c"].map(|name| named_observer(name, &events));
        let mut batch = LifecycleBatch::default();

        for observer in [&a, &b, &c] {
            batch.stage_activation(observer.clone());
        }

        batch.dispatch();
        events.borrow_mut().clear();

        for observer in [&a, &b, &c] {
            batch.retire(observer.clone());
        }

        batch.stage_activation(a.clone());
        batch.stage_activation(b);
        batch.retire(a.clone());
        batch.stage_activation(c);
        batch.stage_activation(a);
        batch.dispatch();

        assert_eq!(
            *events.borrow(),
            [
                ("a", "deactivated"),
                ("b", "deactivated"),
                ("c", "deactivated"),
                ("b", "activated"),
                ("c", "activated"),
                ("a", "activated"),
            ]
        );
    }

    #[test]
    fn duplicate_pending_transitions_still_panic() {
        let (observer, _) = recording_observer();
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());

        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                batch.stage_activation(observer.clone());
            }))
            .is_err()
        );

        for activated in [false, true] {
            let mut batch = LifecycleBatch::default();

            batch.stage_activation(observer.clone());

            if activated {
                batch.dispatch();
            }

            batch.retire(observer.clone());

            assert!(
                catch_unwind(AssertUnwindSafe(|| {
                    batch.retire(observer.clone());
                }))
                .is_err()
            );
        }
    }

    #[test]
    #[should_panic(expected = "okinawa_recomposer.lifecycle.contract: observer staged twice")]
    fn duplicate_reactivation_still_panics() {
        let (observer, _) = recording_observer();
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());
        batch.dispatch();
        batch.retire(observer.clone());
        batch.stage_activation(observer.clone());
        batch.stage_activation(observer);
    }

    #[test]
    fn panicking_dispatch_leaves_no_pending_index_or_events() {
        struct PanicOnDeactivate(Rc<Cell<usize>>);

        impl LifecycleObserver for PanicOnDeactivate {
            fn on_activated(&mut self) {}

            fn on_deactivated(&mut self) {
                self.0.set(self.0.get() + 1);
                panic!("deactivation failed");
            }

            fn on_activation_cancelled(&mut self) {}
        }

        let calls = Rc::new(Cell::new(0));
        let observer = LifecycleObserverHolder::new(PanicOnDeactivate(Rc::clone(&calls)));
        let mut batch = LifecycleBatch::default();

        batch.stage_activation(observer.clone());
        batch.dispatch();
        batch.retire(observer);

        let (later, events) = recording_observer();

        batch.stage_activation(later);

        assert!(catch_unwind(AssertUnwindSafe(|| batch.dispatch())).is_err());
        assert!(batch.is_empty());
        assert!(batch.deactivating.is_empty());
        assert!(batch.cancelling_activation.is_empty());
        assert!(batch.activating.is_empty());

        batch.dispatch();

        assert_eq!(calls.get(), 1);
        assert!(events.borrow().is_empty());
    }
}
