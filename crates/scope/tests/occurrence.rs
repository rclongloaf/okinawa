use std::cell::RefCell;

use okinawa_scope::{
    CacheValidity,
    CachedScopeHolder,
    RestartableScopeHolder,
    ScopeEvent,
    ScopeKey,
    ScopeListener,
    ScopeOccurrence,
};

#[derive(Debug, PartialEq)]
enum Event {
    Occurred,
    Validated,
    Scope(ScopeEvent),
}

#[test]
fn cached_scope_consumes_each_calculation_without_retaining_it() {
    let scope = CachedScopeHolder::new();
    let listener = Listener::default();
    let first = String::from("first");
    assert_eq!(
        scope.call_with_listener(&listener, 1, move |_| first),
        "first"
    );
    listener.0.take();

    let discarded = std::rc::Rc::new(String::from("unused"));
    let captured = discarded.clone();
    assert_eq!(
        scope.call_with_listener(&listener, 1, move |_| {
            drop(captured);
            panic!("cache hit ran the new calculation");
        }),
        "first"
    );
    assert_eq!(std::rc::Rc::strong_count(&discarded), 1);
    assert_eq!(
        listener.0.take(),
        [
            Event::Occurred,
            Event::Validated,
            Event::Scope(ScopeEvent::CacheReturned(scope.key())),
        ]
    );

    let borrowed = String::from("next");
    assert_eq!(
        scope.call_with_listener(&listener, 2, |_| borrowed.clone()),
        "next"
    );
}

#[derive(Default)]
struct Listener(RefCell<Vec<Event>>);

impl ScopeListener for Listener {
    fn on_scope_occurrence(&self, _: ScopeOccurrence) {
        self.0.borrow_mut().push(Event::Occurred);
    }

    fn validate_scope(&self, _: &ScopeKey) -> CacheValidity {
        self.0.borrow_mut().push(Event::Validated);

        CacheValidity::Valid
    }

    fn on_scope_event(&self, event: ScopeEvent) {
        self.0.borrow_mut().push(Event::Scope(event));
    }
}

#[test]
fn occurrence_reports_cached_uses_but_isolated_recomposition_does_not_occur_again() {
    let scope = RestartableScopeHolder::new(|input: u32| input * 2);
    let key = scope.key();
    let listener = Listener::default();

    assert_eq!(scope.call_with_listener(&listener, 3), 6);
    assert_eq!(
        listener.0.take(),
        [
            Event::Occurred,
            Event::Scope(ScopeEvent::Opened(key.clone())),
            Event::Scope(ScopeEvent::Closed {
                key: key.clone(),
                output_changed: true
            }),
            Event::Scope(ScopeEvent::CacheReturned(key.clone())),
        ]
    );

    assert_eq!(scope.call_with_listener(&listener, 3), 6);
    assert_eq!(
        listener.0.take(),
        [
            Event::Occurred,
            Event::Validated,
            Event::Scope(ScopeEvent::CacheReturned(key.clone())),
        ]
    );

    scope.erased().recompose_with_listener(&listener);
    assert_eq!(
        listener.0.take(),
        [
            Event::Scope(ScopeEvent::Opened(key.clone())),
            Event::Scope(ScopeEvent::Closed {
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
            Event::Scope(ScopeEvent::Opened(key.clone())),
            Event::Scope(ScopeEvent::Closed {
                key: key.clone(),
                output_changed: true
            }),
            Event::Scope(ScopeEvent::CacheReturned(key)),
        ]
    );
}
