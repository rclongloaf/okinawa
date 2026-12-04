use okinawa_arc_state::ArcStateListener;
use okinawa_arc_state_tls::ArcStateChannel;
use std::cell::RefCell;
use std::rc::Rc;
use typed_tls::{
    TlsKey,
    typed_tls,
};

use okinawa_arc_state::ArcStateEvent;
use okinawa_arc_state_provider::ArcStateProviderMapExt;
use okinawa_provider::{
    ProviderKey,
    ProviderMap,
};
use okinawa_slots::SlotGroup;

struct Count;

impl ProviderKey for Count {
    type Value = ArcState<u32>;
}

#[test]
fn bindings_retain_their_state_and_isolate_sibling_occurrences() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();

    ArcChannel::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let providers = ProviderMap::new();
        let first = SlotGroup::new();
        let second = SlotGroup::new();
        let first_map = first.enter(|slots| providers.with_arc_state_binding::<Count, _>(slots, 1));
        let second_map =
            second.enter(|slots| providers.with_arc_state_binding::<Count, _>(slots, 2));

        assert_ne!(first_map.binding::<Count>(), second_map.binding::<Count>());

        let updated = first.enter(|slots| providers.with_arc_state_binding::<Count, _>(slots, 3));

        assert_eq!(first_map.binding::<Count>(), updated.binding::<Count>());
        assert_eq!(first_map.read_arc_state::<Count, _>(), 3);
        assert_eq!(second_map.read_arc_state::<Count, _>(), 2);

        // Updating the remembered state preserves an already-bound map's root.
        let unchanged = first.enter(|slots| updated.with_arc_state_binding::<Count, _>(slots, 4));

        assert_eq!(updated, unchanged);
        assert_eq!(first_map.read_arc_state::<Count, _>(), 4);
    });
}

#[test]
fn provider_callback_observes_writes_changes_and_reads_without_a_recomposer() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = events.clone();

    ArcChannel::KEY.set(&move |event| recorded.borrow_mut().push(event), || {
        let providers = ProviderMap::new();
        let group = SlotGroup::new();
        let initial = group.enter(|slots| providers.with_arc_state_binding::<Count, _>(slots, 10));
        let binding = initial.binding::<Count>();

        let ArcStateEvent::Write(key) = events.borrow()[0].clone() else {
            panic!("expected provider write");
        };

        assert_eq!(*events.borrow(), vec![ArcStateEvent::Write(key.clone())]);

        events.borrow_mut().clear();

        let result = group.enter(|slots| {
            providers.provide_arc_state::<Count, _, _>(slots, 20, |child| {
                assert_eq!(child.binding::<Count>(), binding);

                child.read_arc_state::<Count, _>()
            })
        });

        assert_eq!(result, 20);
        assert_eq!(
            *events.borrow(),
            vec![
                ArcStateEvent::Write(key.clone()),
                ArcStateEvent::Changed(key.clone()),
                ArcStateEvent::Read(key),
            ]
        );
    });
}

#[test]
#[should_panic(expected = "no value installed")]
fn binding_requires_a_state_listener() {
    SlotGroup::new().enter(|slots| ProviderMap::new().with_arc_state_binding::<Count, _>(slots, 1));
}

#[test]
#[should_panic(expected = "no value installed")]
fn reading_requires_a_state_listener() {
    ProviderMap::new()
        .with_binding::<Count>(ArcState::new(1))
        .read_arc_state::<Count, _>();
}

type ArcState<T> = okinawa_arc_state_tls::ScopedArcState<T, ArcChannel>;

typed_tls!(ArcChannel: dyn ArcStateListener);
impl ArcStateChannel for ArcChannel {}
