mod support;

use okinawa_rc_state::RcStateListener;
use std::cell::{
    Cell,
    RefCell,
};
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};
use std::rc::Rc;
use typed_tls::typed_tls;

use okinawa_lifecycle::{
    LifecycleObserver,
    LifecycleObserverHolder,
};
use okinawa_lifecycle_tls::{
    LifecycleObserverSlotGroupExt,
    LifecycleOccurrenceExt,
};
use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};

type RcRecomposer = support::TestRecomposer<RcChannel>;

use okinawa_rc_state::RcState;
use okinawa_rc_state_provider::RcStateProviderMapExt;
use okinawa_rc_state_tls::{
    RcStateChannel,
    RcStateExt,
};
use okinawa_recomposer::Recomposer;
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::{
    RestartableScopeExt,
    with_current_scope_listener,
};
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;

fn run_initial<I, O>(recomposer: &RcRecomposer, scope: &RestartableScopeHolder<I, O>, input: I) -> O
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    recomposer.run_initial(|| scope.call(input))
}

// Value-producing scopes need an output consumer; the enclosing root returns ().
fn run_initial_with_stable_root<I, O>(
    recomposer: &RcRecomposer,
    scope: &RestartableScopeHolder<I, O>,
    input: I,
) -> O
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    let child = scope.clone();
    let root = RestartableScopeHolder::new(move |input| {
        child.call(input);
    });

    run_initial(recomposer, &root, input);

    scope
        .cached_output()
        .expect("child was initially calculated")
}

const POISONED_REUSE: &str = "okinawa_recomposer.contract: poisoned recomposer reused";
const REPEATED_INITIALIZATION: &str = "okinawa_recomposer.contract: initial body invoked twice";
const CHANGED_ROOT_OUTPUT: &str =
    "okinawa_recomposer.contract: root scope output changed after initial calculation";

fn assert_panic_message<T>(expected: &str, body: impl FnOnce() -> T) {
    let payload = match catch_unwind(AssertUnwindSafe(body)) {
        Ok(_) => panic!("expected panic: {expected}"),
        Err(payload) => payload,
    };

    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str));

    assert_eq!(message, Some(expected));
}

#[test]
fn equivalent_write_after_direct_read_panics_and_poisons_recomposer() {
    let recomposer = RcRecomposer::new();
    let state = RcState::new(1_u32);
    let state_for_scope = state.clone();
    let scope = RestartableScopeHolder::new(move |()| {
        let value = state_for_scope.get::<RcChannel>();

        state_for_scope.set::<RcChannel>(value);

        value
    });

    assert!(catch_unwind(AssertUnwindSafe(|| run_initial(&recomposer, &scope, ()))).is_err());

    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

#[test]
fn equivalent_write_before_reader_scope_is_resolved_is_allowed() {
    let recomposer = RcRecomposer::new();
    let state = RcState::new(1_u32);
    let state_for_child = state.clone();
    let child = RestartableScopeHolder::new(move |()| state_for_child.get::<RcChannel>());
    let state_for_root = state.clone();
    let child_for_root = child.clone();
    let root = RestartableScopeHolder::new(move |()| {
        state_for_root.set::<RcChannel>(1);

        child_for_root.call(())
    });

    assert_eq!(run_initial(&recomposer, &root, ()), 1);
}

#[test]
fn equivalent_write_after_cached_ancestor_read_panics_and_poisons_recomposer() {
    let recomposer = RcRecomposer::new();
    let trigger = RcState::new(false);
    let source = RcState::new(1_u32);

    let source_for_leaf = source.clone();
    let leaf = RestartableScopeHolder::new(move |()| source_for_leaf.get::<RcChannel>());
    let leaf_for_middle = leaf.clone();
    let middle = RestartableScopeHolder::new(move |()| leaf_for_middle.call(()));

    let trigger_for_root = trigger.clone();
    let source_for_root = source.clone();
    let middle_for_root = middle.clone();
    let root = RestartableScopeHolder::new(move |()| {
        let must_write = trigger_for_root.get::<RcChannel>();
        let value = middle_for_root.call(());

        if must_write {
            source_for_root.set::<RcChannel>(value);
        }

        value
    });

    assert_eq!(run_initial(&recomposer, &root, ()), 1);

    recomposer.with_observation(|| trigger.set::<RcChannel>(true));

    assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());

    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

#[test]
fn recomposer_owns_the_one_shot_initialization_guard() {
    let recomposer = Recomposer::<u8>::new();
    let root = RestartableScopeHolder::new(|()| 7_u32);

    assert_eq!(recomposer.run_initial(|| root.call(())), 7);

    let body_called = Cell::new(false);

    assert_panic_message(REPEATED_INITIALIZATION, || {
        recomposer.run_initial(|| body_called.set(true));
    });

    assert!(!body_called.get());

    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

#[test]
fn initial_body_requires_one_root_recompose_scope() {
    let recomposer = Recomposer::<u8>::new();

    assert!(catch_unwind(AssertUnwindSafe(|| recomposer.run_initial(|| ()))).is_err());

    assert_panic_message(POISONED_REUSE, || recomposer.run_initial(|| ()));
    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

#[test]
fn equivalent_non_unit_root_output_is_allowed() {
    let recomposer = RcRecomposer::new();
    let source = RcState::new(1_u32);
    let source_for_root = source.clone();
    let root = RestartableScopeHolder::new(move |()| source_for_root.get::<RcChannel>() % 2);

    assert_eq!(recomposer.run_initial(|| root.call(())), 1);

    recomposer.with_observation(|| source.set::<RcChannel>(3));

    recomposer.recompose();
    assert_eq!(root.cached_output(), Some(1));
}

#[test]
fn changed_root_output_panics_for_direct_and_child_invalidation() {
    for use_child in [false, true] {
        let recomposer = RcRecomposer::new();
        let source = RcState::new(1_u32);
        let source_for_child = source.clone();
        let child = RestartableScopeHolder::new(move |()| source_for_child.get::<RcChannel>());
        let source_for_root = source.clone();
        let root = RestartableScopeHolder::new(move |()| {
            if use_child {
                child.call(())
            } else {
                source_for_root.get::<RcChannel>()
            }
        });

        assert_eq!(recomposer.run_initial(|| root.call(())), 1);

        recomposer.with_observation(|| source.set::<RcChannel>(2));
        assert_panic_message(CHANGED_ROOT_OUTPUT, || recomposer.recompose());
        assert_panic_message(POISONED_REUSE, || recomposer.recompose());
        assert_panic_message(POISONED_REUSE, || recomposer.dispose());
    }
}

#[test]
fn root_output_cannot_change_twice_during_initial_pass() {
    let recomposer = RcRecomposer::new();
    let value = Cell::new(0);
    let root = RestartableScopeHolder::new(move |()| {
        value.set(value.get() + 1);

        value.get()
    });

    assert_panic_message(CHANGED_ROOT_OUTPUT, || {
        recomposer.run_initial(|| {
            assert_eq!(root.call(()), 1);

            with_current_scope_listener(|listener| {
                root.erased().recompose_with_listener(listener);
            });
        });
    });
    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

#[test]
fn changed_child_recomposes_before_its_reader() {
    let recomposer = RcRecomposer::new();
    let source = RcState::new(1_u32);
    let child_runs = Rc::new(Cell::new(0));
    let child_runs_for_scope = Rc::clone(&child_runs);
    let source_for_child = source.clone();
    let child = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|_| {
            child_runs_for_scope.set(child_runs_for_scope.get() + 1);

            source_for_child.get::<RcChannel>() * 2
        })
    });

    let parent_runs = Rc::new(Cell::new(0));
    let parent_runs_for_scope = Rc::clone(&parent_runs);
    let child_for_parent = child.clone();
    let parent = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|group| {
            parent_runs_for_scope.set(parent_runs_for_scope.get() + 1);

            let child_group = group.remember(TrackedSlotGroup::new);

            child_for_parent.call((child_group, ())) + 1
        })
    });

    assert_eq!(
        run_initial_with_stable_root(&recomposer, &parent, (TrackedSlotGroup::new(), ()),),
        3
    );

    recomposer.with_observation(|| source.set::<RcChannel>(2));

    recomposer.recompose();

    assert_eq!(child.cached_output(), Some(4));
    assert_eq!(parent.cached_output(), Some(5));
    assert_eq!(child_runs.get(), 2);
    assert_eq!(parent_runs.get(), 2);
}

#[test]
fn equivalent_child_result_stops_propagation() {
    let recomposer = RcRecomposer::new();
    let source = RcState::new(1_u32);
    let source_for_child = source.clone();
    let child = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|_| source_for_child.get::<RcChannel>() % 2)
    });

    let parent_runs = Rc::new(Cell::new(0));
    let parent_runs_for_scope = Rc::clone(&parent_runs);
    let child_for_parent = child.clone();
    let parent = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|group| {
            parent_runs_for_scope.set(parent_runs_for_scope.get() + 1);

            let child_group = group.remember(TrackedSlotGroup::new);

            child_for_parent.call((child_group, ()))
        })
    });

    run_initial(&recomposer, &parent, (TrackedSlotGroup::new(), ()));
    recomposer.with_observation(|| source.set::<RcChannel>(3));

    recomposer.recompose();

    assert_eq!(parent_runs.get(), 1);
}

#[test]
fn directly_dirty_parent_validates_dirty_child_during_parent_execution() {
    let recomposer = RcRecomposer::new();
    let source = RcState::new(1_u32);

    let child_runs = Rc::new(Cell::new(0));
    let child_runs_for_scope = Rc::clone(&child_runs);
    let source_for_child = source.clone();
    let child = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|_| {
            child_runs_for_scope.set(child_runs_for_scope.get() + 1);

            source_for_child.get::<RcChannel>()
        })
    });

    let parent_runs = Rc::new(Cell::new(0));
    let parent_runs_for_scope = Rc::clone(&parent_runs);
    let source_for_parent = source.clone();
    let child_for_parent = child.clone();
    let parent = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|group| {
            parent_runs_for_scope.set(parent_runs_for_scope.get() + 1);

            let child_group = group.remember(TrackedSlotGroup::new);

            source_for_parent.get::<RcChannel>() + child_for_parent.call((child_group, ()))
        })
    });

    run_initial_with_stable_root(&recomposer, &parent, (TrackedSlotGroup::new(), ()));
    recomposer.with_observation(|| source.set::<RcChannel>(2));

    recomposer.recompose();

    assert_eq!(child_runs.get(), 2);
    assert_eq!(parent_runs.get(), 2);
    assert_eq!(parent.cached_output(), Some(4));
}

#[test]
fn omitted_scope_is_removed_and_revalidated_when_it_reappears() {
    let recomposer = RcRecomposer::new();
    let include = RcState::new(true);
    let child_source = RcState::new(1_u32);
    let child_runs = Rc::new(Cell::new(0_u32));
    let child_source_for_scope = child_source.clone();
    let child_runs_for_scope = Rc::clone(&child_runs);
    let child = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        child_runs_for_scope.set(child_runs_for_scope.get() + 1);

        group.enter(|_| child_source_for_scope.get::<RcChannel>())
    });

    let include_for_parent = include.clone();
    let child_for_parent = child.clone();
    let parent = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|group| {
            include_for_parent.get::<RcChannel>().then(|| {
                let child_group = group.remember(TrackedSlotGroup::new);

                child_for_parent.call((child_group, ()))
            })
        })
    });

    run_initial_with_stable_root(&recomposer, &parent, (TrackedSlotGroup::new(), ()));

    assert_eq!(child_runs.get(), 1);

    recomposer.with_observation(|| include.set::<RcChannel>(false));

    recomposer.recompose();

    recomposer.with_observation(|| child_source.set::<RcChannel>(2));

    recomposer.recompose();

    recomposer.with_observation(|| include.set::<RcChannel>(true));

    recomposer.recompose();
    assert_eq!(child_runs.get(), 2);
    assert_eq!(parent.cached_output(), Some(Some(2)));
}

struct DynamicNumber;

impl ProviderKey for DynamicNumber {
    type Value = okinawa_rc_state_tls::ScopedRcState<u32, RcChannel>;
}

#[test]
fn dynamic_provider_state_is_owned_by_each_occurrence() {
    let recomposer = RcRecomposer::new();
    let providers = ProviderMap::new();
    let first = Rc::new(RefCell::new(None));
    let second = Rc::new(RefCell::new(None));
    let first_for_scope = Rc::clone(&first);
    let second_for_scope = Rc::clone(&second);
    let root_scope = RestartableScopeHolder::new(move |root: TrackedSlotGroup| {
        root.enter(|root| {
            let child = root.remember(TrackedSlotGroup::new);
            let out = Rc::clone(&first_for_scope);

            child.enter(|group| {
                providers.provide_state::<DynamicNumber, _, _>(group, 1, |child_providers| {
                    assert_eq!(child_providers.read_state::<DynamicNumber, _>(), 1);

                    *out.borrow_mut() = Some(child_providers.binding::<DynamicNumber>());
                });
            });

            let child = root.remember(TrackedSlotGroup::new);
            let out = Rc::clone(&second_for_scope);

            child.enter(|group| {
                providers.provide_state::<DynamicNumber, _, _>(group, 2, |child_providers| {
                    assert_eq!(child_providers.read_state::<DynamicNumber, _>(), 2);

                    *out.borrow_mut() = Some(child_providers.binding::<DynamicNumber>());
                });
            });
        });
    });

    run_initial(&recomposer, &root_scope, TrackedSlotGroup::new());

    let first = first.borrow().clone().unwrap();
    let second = second.borrow().clone().unwrap();

    assert_ne!(first, second);
    assert_eq!(recomposer.with_observation(|| first.get()), 1);
    assert_eq!(recomposer.with_observation(|| second.get()), 2);
}

struct RecordingLifecycleObserver {
    name: &'static str,
    events: Rc<RefCell<Vec<String>>>,
}

impl LifecycleObserver for RecordingLifecycleObserver {
    fn on_activated(&mut self) {
        self.events.borrow_mut().push(format!("+{}", self.name));
    }

    fn on_deactivated(&mut self) {
        self.events.borrow_mut().push(format!("-{}", self.name));
    }

    fn on_activation_cancelled(&mut self) {
        self.events.borrow_mut().push(format!("!{}", self.name));
    }
}

#[test]
fn lifecycle_observers_open_forward_and_close_in_reverse() {
    let recomposer = RcRecomposer::new();
    let shown = RcState::new(true);
    let shown_for_scope = shown.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let events_for_scope = Rc::clone(&events);
    let scope = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|group| {
            if shown_for_scope.get::<RcChannel>() {
                group.remember_occurred_lifecycle_observer(|| RecordingLifecycleObserver {
                    name: "outer",
                    events: Rc::clone(&events_for_scope),
                });

                let child = group.remember(TrackedSlotGroup::new);

                child.enter(|child| {
                    child.remember_occurred_lifecycle_observer(|| RecordingLifecycleObserver {
                        name: "inner",
                        events: Rc::clone(&events_for_scope),
                    });
                });
            }
        })
    });

    run_initial(&recomposer, &scope, (TrackedSlotGroup::new(), ()));
    recomposer.with_observation(|| shown.set::<RcChannel>(false));
    recomposer.recompose();

    assert_eq!(
        events.borrow().as_slice(),
        ["+outer", "+inner", "-inner", "-outer"]
    );
}

#[test]
fn lifecycle_observer_storage_is_independent_from_slots() {
    let recomposer = RcRecomposer::new();
    let shown = RcState::new(true);
    let shown_for_scope = shown.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let observer = LifecycleObserverHolder::new(RecordingLifecycleObserver {
        name: "external",
        events: Rc::clone(&events),
    });
    let scope = RestartableScopeHolder::new(
        move |(group, observer, ()): (TrackedSlotGroup, LifecycleObserverHolder, ())| {
            group.enter(|_| {
                if shown_for_scope.get::<RcChannel>() {
                    observer.occur();
                }
            });
        },
    );

    run_initial(&recomposer, &scope, (TrackedSlotGroup::new(), observer, ()));
    recomposer.with_observation(|| shown.set::<RcChannel>(false));
    recomposer.recompose();

    assert_eq!(events.borrow().as_slice(), ["+external", "-external"]);
}

#[test]
fn lifecycle_transitions_dispatch_at_the_end_of_each_call() {
    let recomposer = RcRecomposer::new();
    let shown = RcState::new(true);
    let shown_for_scope = shown.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let [a, b, c] = ["a", "b", "c"].map(|name| {
        LifecycleObserverHolder::new(RecordingLifecycleObserver {
            name,
            events: events.clone(),
        })
    });
    let events_during_scope = events.clone();
    let scope = RestartableScopeHolder::new(move |()| {
        let previous_events = events_during_scope.borrow().clone();

        a.occur();

        if shown_for_scope.get::<RcChannel>() {
            b.occur();
        }

        c.occur();

        assert_eq!(*events_during_scope.borrow(), previous_events);
    });

    recomposer.run_initial(|| scope.call(()));

    assert_eq!(*events.borrow(), ["+a", "+b", "+c"]);

    events.borrow_mut().clear();

    for value in [false, true, false, true] {
        recomposer.with_observation(|| shown.set::<RcChannel>(value));
        recomposer.recompose();

        assert_eq!(*events.borrow(), [if value { "+b" } else { "-b" }]);

        events.borrow_mut().clear();
    }

    recomposer.recompose();
    assert!(events.borrow().is_empty());
}

#[test]
fn omitted_tracked_group_clears_slots_and_recreates_contents() {
    let recomposer = RcRecomposer::new();
    let shown = RcState::new(true);
    let shown_for_scope = shown.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let events_for_scope = Rc::clone(&events);
    let creations = Rc::new(Cell::new(0));
    let creations_for_scope = Rc::clone(&creations);
    let lazy = TrackedSlotGroup::new();
    let scope = RestartableScopeHolder::new(
        move |(owner, lazy, ()): (TrackedSlotGroup, TrackedSlotGroup, ())| {
            owner.enter(|_| {
                if shown_for_scope.get::<RcChannel>() {
                    lazy.enter(|group| {
                        group.remember_occurred_lifecycle_observer(|| {
                            creations_for_scope.set(creations_for_scope.get() + 1);

                            RecordingLifecycleObserver {
                                name: "independent",
                                events: Rc::clone(&events_for_scope),
                            }
                        });
                    });
                }
            })
        },
    );

    run_initial(
        &recomposer,
        &scope,
        (TrackedSlotGroup::new(), lazy.clone(), ()),
    );

    recomposer.with_observation(|| shown.set::<RcChannel>(false));
    recomposer.recompose();

    recomposer.with_observation(|| shown.set::<RcChannel>(true));
    recomposer.recompose();

    assert_eq!(
        events.borrow().as_slice(),
        ["+independent", "-independent", "+independent"]
    );
    assert_eq!(creations.get(), 2);
}

#[test]
fn tracked_group_move_retains_slots_without_reinitialization() {
    let recomposer = RcRecomposer::new();
    let on_right = RcState::new(false);
    let on_right_for_scope = on_right.clone();
    let creations = Rc::new(Cell::new(0));
    let creations_for_scope = Rc::clone(&creations);
    let movable = TrackedSlotGroup::new();
    let scope = RestartableScopeHolder::new(
        move |(owner, movable, ()): (TrackedSlotGroup, TrackedSlotGroup, ())| {
            owner.enter(|owner| {
                owner.enter_keyed_group(|keys| {
                    let key = if on_right_for_scope.get::<RcChannel>() {
                        "right"
                    } else {
                        "left"
                    };

                    keys.key(key, |_| {
                        movable.enter(|group| {
                            group.remember(|| {
                                creations_for_scope.set(creations_for_scope.get() + 1);

                                10_u32
                            })
                        })
                    })
                })
            })
        },
    );

    assert_eq!(
        run_initial(
            &recomposer,
            &scope,
            (TrackedSlotGroup::new(), movable.clone(), ()),
        ),
        10
    );
    assert_eq!(creations.get(), 1);

    recomposer.with_observation(|| on_right.set::<RcChannel>(true));
    recomposer.recompose();

    assert_eq!(scope.cached_output(), Some(10));
    assert_eq!(creations.get(), 1);
}

#[test]
fn detached_subtree_can_move_to_an_earlier_owner() {
    let recomposer = RcRecomposer::new();
    let moved = RcState::new(false);

    let leaf_runs = Rc::new(Cell::new(0));
    let leaf_runs_for_scope = Rc::clone(&leaf_runs);
    let leaf = RestartableScopeHolder::new(move |()| {
        leaf_runs_for_scope.set(leaf_runs_for_scope.get() + 1);

        7_u32
    });

    let leaf_for_left = leaf.clone();
    let left = RestartableScopeHolder::new(move |owns_leaf: bool| {
        owns_leaf.then(|| leaf_for_left.call(()))
    });
    let leaf_for_right = leaf.clone();
    let right = RestartableScopeHolder::new(move |owns_leaf: bool| {
        owns_leaf.then(|| leaf_for_right.call(()))
    });

    let moved_for_root = moved.clone();
    let left_for_root = left.clone();
    let right_for_root = right.clone();
    let root = RestartableScopeHolder::new(move |()| {
        if moved_for_root.get::<RcChannel>() {
            right_for_root.call(true);
            left_for_root.call(false);
        } else {
            left_for_root.call(true);
            right_for_root.call(false);
        }
    });

    run_initial(&recomposer, &root, ());

    assert_eq!(leaf_runs.get(), 1);

    recomposer.with_observation(|| moved.set::<RcChannel>(true));

    recomposer.recompose();
    assert_eq!(leaf_runs.get(), 1);
    assert_eq!(left.cached_output(), Some(None));
    assert_eq!(right.cached_output(), Some(Some(7)));
}

#[test]
fn moved_child_forces_the_old_cached_owner_to_execute() {
    let recomposer = RcRecomposer::new();
    let moved = RcState::new(false);
    let leaf = RestartableScopeHolder::new(|()| 7_u32);

    let leaf_for_left = leaf.clone();
    let left = RestartableScopeHolder::new(move |()| {
        leaf_for_left.call(());
    });
    let leaf_for_right = leaf.clone();
    let right = RestartableScopeHolder::new(move |owns_leaf: bool| {
        owns_leaf.then(|| leaf_for_right.call(()))
    });

    let moved_for_root = moved.clone();
    let left_for_root = left.clone();
    let right_for_root = right.clone();
    let root = RestartableScopeHolder::new(move |()| {
        if moved_for_root.get::<RcChannel>() {
            right_for_root.call(true);
            left_for_root.call(());
        } else {
            left_for_root.call(());
            right_for_root.call(false);
        }
    });

    run_initial(&recomposer, &root, ());
    recomposer.with_observation(|| moved.set::<RcChannel>(true));

    assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());

    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

#[test]
fn moved_inner_scope_only_recomputes_old_ancestors_when_output_changes() {
    for output_changes in [false, true] {
        let recomposer = RcRecomposer::new();
        let moved = RcState::new(false);
        let leaf_runs = Rc::new(Cell::new(0));
        let leaf_runs_for_scope = Rc::clone(&leaf_runs);
        let leaf = RestartableScopeHolder::new(move |()| {
            leaf_runs_for_scope.set(leaf_runs_for_scope.get() + 1);

            7_u32
        });

        let owner_runs = Rc::new(Cell::new(0));
        let owner_runs_for_scope = Rc::clone(&owner_runs);
        let leaf_for_owner = leaf.clone();
        let owner = RestartableScopeHolder::new(move |()| {
            let previous_runs = owner_runs_for_scope.get();

            owner_runs_for_scope.set(previous_runs + 1);

            // No dependency invalidation: extracting the leaf must force this
            // owner to reconcile its children, even if its result stays equal.
            if previous_runs == 0 {
                leaf_for_owner.call(());
            }

            if output_changes { previous_runs } else { 0 }
        });

        let ancestor_runs = Rc::new(Cell::new(0));
        let ancestor_runs_for_scope = Rc::clone(&ancestor_runs);
        let ancestor = RestartableScopeHolder::new(move |()| {
            ancestor_runs_for_scope.set(ancestor_runs_for_scope.get() + 1);

            owner.call(())
        });
        let new_owner =
            RestartableScopeHolder::new(move |owns_leaf: bool| owns_leaf.then(|| leaf.call(())));
        let moved_for_root = moved.clone();
        let ancestor_for_root = ancestor.clone();
        let root = RestartableScopeHolder::new(move |()| {
            if moved_for_root.get::<RcChannel>() {
                new_owner.call(true);
                ancestor_for_root.call(());
            } else {
                ancestor_for_root.call(());
                new_owner.call(false);
            }
        });

        run_initial(&recomposer, &root, ());
        recomposer.with_observation(|| moved.set::<RcChannel>(true));
        recomposer.recompose();

        assert_eq!(owner_runs.get(), 2);
        assert_eq!(leaf_runs.get(), 1);
        assert_eq!(ancestor_runs.get(), if output_changes { 2 } else { 1 });
        assert_eq!(ancestor.cached_output(), Some(u32::from(output_changes)));
        assert_eq!(root.cached_output(), Some(()));
    }
}

#[test]
fn callback_panic_poisoning_disallows_every_retry() {
    let recomposer = RcRecomposer::new();
    let scope = RestartableScopeHolder::new(|(group, ()): (TrackedSlotGroup, ())| -> () {
        group.enter(|_| panic!("boom"));
    });

    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            run_initial(&recomposer, &scope, (TrackedSlotGroup::new(), ()));
        }))
        .is_err()
    );

    let body_called = Cell::new(false);

    assert_panic_message(POISONED_REUSE, || {
        recomposer.run_initial(|| body_called.set(true));
    });

    assert!(!body_called.get());

    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
    assert_panic_message(POISONED_REUSE, || recomposer.dispose());
}

#[test]
fn recomposition_panic_poisoning_disallows_a_second_attempt() {
    let recomposer = RcRecomposer::new();
    let should_panic = RcState::new(false);
    let should_panic_for_scope = should_panic.clone();
    let scope = RestartableScopeHolder::new(move |(group, ()): (TrackedSlotGroup, ())| {
        group.enter(|_| {
            assert!(!should_panic_for_scope.get::<RcChannel>(), "boom");
        });
    });

    run_initial(&recomposer, &scope, (TrackedSlotGroup::new(), ()));
    recomposer.with_observation(|| should_panic.set::<RcChannel>(true));

    assert!(catch_unwind(AssertUnwindSafe(|| recomposer.recompose())).is_err());

    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
}

struct PanickingLifecycleObserver;

impl LifecycleObserver for PanickingLifecycleObserver {
    fn on_activated(&mut self) {
        panic!("lifecycle boom");
    }
}

#[test]
fn lifecycle_panic_poisoning_disallows_future_work() {
    let recomposer = RcRecomposer::new();
    let root = RestartableScopeHolder::new(|group: TrackedSlotGroup| {
        group.enter(|group| {
            group.remember_occurred_lifecycle_observer(|| PanickingLifecycleObserver);
        });
    });

    assert_panic_message("lifecycle boom", || {
        run_initial(&recomposer, &root, TrackedSlotGroup::new());
    });
    assert_panic_message(POISONED_REUSE, || recomposer.recompose());
    assert_panic_message(POISONED_REUSE, || recomposer.dispose());
}

typed_tls!(RcChannel: dyn RcStateListener);
impl RcStateChannel for RcChannel {}
