use std::cell::RefCell;

use okinawa_scope::{
    CacheValidity,
    ErasedRecomposeScopeHolder,
    RecomposeScopeEvent,
    RecomposeScopeHolder,
    RecomposeScopeKey,
    RecomposeScopeListener,
};

#[derive(Debug, PartialEq)]
enum Event {
    Occurred,
    Validated,
    Scope(RecomposeScopeEvent),
}

#[derive(Default)]
struct Listener(RefCell<Vec<Event>>);

impl RecomposeScopeListener for Listener {
    fn on_scope_occurrence(&self, _: ErasedRecomposeScopeHolder) {
        self.0.borrow_mut().push(Event::Occurred);
    }

    fn validate_scope(&self, _: &RecomposeScopeKey) -> CacheValidity {
        self.0.borrow_mut().push(Event::Validated);

        CacheValidity::Valid
    }

    fn on_scope_event(&self, event: RecomposeScopeEvent) {
        self.0.borrow_mut().push(Event::Scope(event));
    }
}

#[test]
fn occurrence_reports_cached_uses_but_isolated_recomposition_does_not_occur_again() {
    let scope = RecomposeScopeHolder::new(|input: u32| input * 2);
    let key = scope.key();
    let listener = Listener::default();

    assert_eq!(scope.call_with_listener(&listener, 3), 6);
    assert_eq!(
        listener.0.take(),
        [
            Event::Occurred,
            Event::Scope(RecomposeScopeEvent::Opened(key.clone())),
            Event::Scope(RecomposeScopeEvent::Closed {
                key: key.clone(),
                output_changed: true
            }),
            Event::Scope(RecomposeScopeEvent::CacheReturned(key.clone())),
        ]
    );

    assert_eq!(scope.call_with_listener(&listener, 3), 6);
    assert_eq!(
        listener.0.take(),
        [
            Event::Occurred,
            Event::Validated,
            Event::Scope(RecomposeScopeEvent::CacheReturned(key.clone())),
        ]
    );

    scope.erased().recompose_with_listener(&listener);
    assert_eq!(
        listener.0.take(),
        [
            Event::Scope(RecomposeScopeEvent::Opened(key.clone())),
            Event::Scope(RecomposeScopeEvent::Closed {
                key: key.clone(),
                output_changed: false
            }),
        ]
    );

    assert_eq!(scope.call_with_listener(&listener, 4), 8);
    assert_eq!(
        listener.0.take(),
        [
            Event::Occurred,
            Event::Scope(RecomposeScopeEvent::Opened(key.clone())),
            Event::Scope(RecomposeScopeEvent::Closed {
                key: key.clone(),
                output_changed: true
            }),
            Event::Scope(RecomposeScopeEvent::CacheReturned(key)),
        ]
    );
}
