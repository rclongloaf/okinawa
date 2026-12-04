use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};

struct StaticNumber;

impl ProviderKey for StaticNumber {
    type Value = u32;
}

struct StaticText;

impl ProviderKey for StaticText {
    type Value = &'static str;
}

#[test]
fn equality_tracks_snapshot_identity() {
    let root = ProviderMap::new();
    let snapshot = root.with_binding::<StaticNumber>(1);

    assert_eq!(snapshot, snapshot.clone());
    assert_eq!(snapshot, snapshot.with_binding::<StaticNumber>(1));

    // Equal bindings rebuilt from the same parent are still distinct
    // snapshots: equality deliberately does not traverse their entries.
    assert_ne!(snapshot, root.with_binding::<StaticNumber>(1));
}

#[test]
fn snapshots_share_the_root_until_a_value_changes() {
    let root = ProviderMap::new().with_binding::<StaticNumber>(1);
    let clone = root.clone();
    let unchanged = root.with_binding::<StaticNumber>(1);

    assert!(root.ptr_eq(&clone));
    assert!(root.ptr_eq(&unchanged));
}

#[test]
fn changed_snapshot_keeps_the_previous_snapshot_unchanged() {
    let original = ProviderMap::new()
        .with_binding::<StaticNumber>(1)
        .with_binding::<StaticText>("old");
    let changed = original.with_binding::<StaticNumber>(2);

    assert!(!original.ptr_eq(&changed));
    assert_eq!(original.binding::<StaticNumber>(), 1);
    assert_eq!(original.binding::<StaticText>(), "old");
    assert_eq!(changed.binding::<StaticNumber>(), 2);
    assert_eq!(changed.binding::<StaticText>(), "old");
}

#[test]
fn provide_passes_the_child_snapshot() {
    let root = ProviderMap::new();

    let result = root.provide::<StaticNumber, _>(7, |child| child.binding::<StaticNumber>() * 2);

    assert_eq!(result, 14);
}
