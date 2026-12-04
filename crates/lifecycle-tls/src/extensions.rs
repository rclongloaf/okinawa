use okinawa_lifecycle::LifecycleObserverHolder;

use crate::with_current_lifecycle_occurrence_listener;

pub trait LifecycleOccurrenceExt {
    fn occur(&self);
}

impl LifecycleOccurrenceExt for LifecycleObserverHolder {
    #[track_caller]
    fn occur(&self) {
        with_current_lifecycle_occurrence_listener(|listener| self.occur_with_listener(listener));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::panic::{
        AssertUnwindSafe,
        catch_unwind,
    };
    use std::rc::Rc;

    use okinawa_lifecycle::{
        LifecycleObserver,
        LifecycleOccurrenceListener,
    };

    use super::*;
    use crate::with_lifecycle_occurrence_listener;

    struct EmptyObserver;

    impl LifecycleObserver for EmptyObserver {}

    struct CountingListener(Cell<u32>);

    impl LifecycleOccurrenceListener for CountingListener {
        fn on_lifecycle_occurrence(&self, _observer: LifecycleObserverHolder) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn nested_listener_restores_previous_value() {
        let observer = LifecycleObserverHolder::new(EmptyObserver);
        let outer = Rc::new(CountingListener(Cell::new(0)));

        with_lifecycle_occurrence_listener(outer.clone(), || {
            let inner = Rc::new(CountingListener(Cell::new(0)));

            with_lifecycle_occurrence_listener(inner.clone(), || observer.occur());
            observer.occur();

            assert_eq!(inner.0.get(), 1);
        });

        assert_eq!(outer.0.get(), 1);
    }

    #[test]
    fn helper_requires_an_installed_listener() {
        let observer = LifecycleObserverHolder::new(EmptyObserver);

        assert!(catch_unwind(AssertUnwindSafe(|| observer.occur())).is_err());
    }
}
