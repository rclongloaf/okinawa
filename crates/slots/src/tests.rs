//! Direct slot-group contract tests.

use super::*;
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};

#[test]
fn child_groups_are_remembered_values() {
    let root = SlotGroup::new();
    let first = root.enter(|root| {
        let child = root.remember(SlotGroup::new);

        root.enter_group(&child, |child| child.remember(|| 10_u32))
    });
    let second = root.enter(|root| {
        let child = root.remember(SlotGroup::new);

        root.enter_group(&child, |child| child.remember(|| 20_u32))
    });

    assert_eq!((first, second), (10, 10));
}

#[test]
fn entering_keyed_groups_remembers_their_controllers() {
    let root = SlotGroup::new();
    let first = root.enter(|root| {
        root.enter_keyed_group(|keys| keys.key("a", |group| group.remember(|| 10_u32)))
    });
    let second = root.enter(|root| {
        root.enter_keyed_group(|keys| keys.key("a", |group| group.remember(|| 20_u32)))
    });

    assert_eq!((first, second), (10, 10));
}

#[test]
fn keyed_group_rejects_a_duplicate_only_within_the_current_pass() {
    let keyed = KeyedGroup::new();

    let duplicate = catch_unwind(AssertUnwindSafe(|| {
        keyed.enter(|keys| {
            keys.key("a", |_| {});
            keys.key("a", |_| {});
        });
    }));

    assert!(duplicate.is_err());

    keyed.enter(|keys| {
        keys.key("a", |_| {});
    });
}

#[test]
fn keyed_group_discards_entries_not_seen_in_a_successful_pass() {
    let keyed = KeyedGroup::new();

    let first = keyed.enter(|keys| keys.key("a", |group| group.remember(|| 10_u32)));

    keyed.enter(|_| {});

    let recreated = keyed.enter(|keys| keys.key("a", |group| group.remember(|| 20_u32)));

    assert_eq!((first, recreated), (10, 20));
}

#[test]
fn keyed_group_does_not_require_cloneable_keys() {
    #[derive(PartialEq, Eq, Hash)]
    struct NonCloneKey(u8);

    let root = SlotGroup::new();

    root.enter(|slots| {
        slots.enter_keyed_group(|keys| {
            keys.key(NonCloneKey(1), |_| {});
        });
    });
}

#[test]
fn match_groups_use_one_typed_case_family() {
    let root = SlotGroup::new();
    let first = root.enter(|root| {
        root.enter_match_group(|match_group| {
            match_group.case("visible", |group| group.remember(|| 10_u32))
        })
    });
    let second = root.enter(|root| {
        root.enter_match_group(|match_group| {
            match_group.case("visible", |group| group.remember(|| 20_u32))
        })
    });

    assert_eq!((first, second), (10, 10));
}

#[test]
fn group_helpers_keep_independent_positional_storage() {
    let root = SlotGroup::new();
    let run = |value| {
        root.enter(|slots| {
            let before = slots.remember(|| value);
            let left = slots
                .enter_keyed_group(|keys| keys.key("same", |slots| slots.remember(|| value + 1)));
            let branch = slots.enter_match_group(|cases| {
                cases.case("same", |slots| slots.remember(|| value + 2))
            });
            let right = slots
                .enter_keyed_group(|keys| keys.key("same", |slots| slots.remember(|| value + 3)));
            let after = slots.remember(|| value + 4);

            (before, left, branch, right, after)
        })
    };

    assert_eq!(run(10_u32), (10, 11, 12, 13, 14));
    assert_eq!(run(20_u32), (10, 11, 12, 13, 14));

    root.enter(|_| {});

    assert_eq!(run(30_u32), (30, 31, 32, 33, 34));
}

#[test]
fn keyed_helper_preserves_order_independent_slots_and_prunes_missing_keys() {
    let root = SlotGroup::new();
    let creations = std::cell::Cell::new(0_u32);
    let run = |order: &[u8]| {
        root.enter(|slots| {
            slots.enter_keyed_group(|keys| {
                order
                    .iter()
                    .map(|&key| {
                        keys.key(key, |slots| {
                            slots.remember(|| {
                                creations.set(creations.get() + 1);

                                creations.get()
                            })
                        })
                    })
                    .collect::<Vec<_>>()
            })
        })
    };

    assert_eq!(run(&[1, 2]), [1, 2]);
    assert_eq!(run(&[2, 1]), [2, 1]);
    assert_eq!(run(&[2]), [2]);
    assert_eq!(run(&[1, 2]), [3, 2]);
}

#[test]
fn match_helper_recreates_changed_or_previously_unselected_cases() {
    let root = SlotGroup::new();
    let run = |key: Option<&'static str>, value: u32| {
        root.enter(|slots| {
            slots.enter_match_group(|cases| {
                key.map(|key| cases.case(key, |slots| slots.remember(|| value)))
            })
        })
    };

    assert_eq!(run(Some("a"), 10), Some(10));
    assert_eq!(run(Some("a"), 20), Some(10));
    assert_eq!(run(Some("b"), 30), Some(30));
    assert_eq!(run(Some("a"), 40), Some(40));
    assert_eq!(run(None, 0), None);
    assert_eq!(run(Some("a"), 50), Some(50));
}
