use std::collections::HashMap;
use std::hash::{
    DefaultHasher,
    Hash,
    Hasher,
};
use std::sync::Arc;

use okinawa_arc_state::{
    ArcState,
    ArcStateKey,
};

fn hash(key: &ArcStateKey) -> u64 {
    let mut hasher = DefaultHasher::new();

    key.hash(&mut hasher);

    hasher.finish()
}

#[test]
fn keys_do_not_keep_the_state_value_alive() {
    let value = Arc::new(());
    let value_lifetime = Arc::downgrade(&value);
    let state = ArcState::new(value);
    let state_clone = state.clone();
    let key = state.key();
    let key_clone = key.clone();

    drop(state);

    assert!(value_lifetime.upgrade().is_some());

    drop(state_clone);

    assert!(value_lifetime.upgrade().is_none());
    assert_eq!(key, key_clone);

    drop((key, key_clone));
}

#[test]
fn key_identity_and_hash_remain_stable_after_the_state_is_dropped() {
    let state = ArcState::new(1_u32);
    let key = state.key();
    let same_allocation = state.clone().key();
    let original_hash = hash(&key);
    let mut entries = HashMap::from([(key.clone(), "first")]);

    drop(state);

    let cloned_after_drop = key.clone();

    assert_eq!(key, same_allocation);
    assert_eq!(key, cloned_after_drop);
    assert_eq!(hash(&key), original_hash);
    assert_eq!(hash(&same_allocation), original_hash);
    assert_eq!(hash(&cloned_after_drop), original_hash);
    assert_eq!(entries.get(&same_allocation), Some(&"first"));

    let other_state = ArcState::new(1_u32);
    let other_key = other_state.key();

    assert_ne!(key, other_key);

    drop(other_state);

    assert_ne!(key, other_key);
    assert_eq!(entries.get(&other_key), None);

    entries.insert(other_key.clone(), "second");

    assert_eq!(entries.len(), 2);
    assert_eq!(entries.remove(&cloned_after_drop), Some("first"));
    assert_eq!(entries.remove(&other_key), Some("second"));
}
