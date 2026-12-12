mod support;

use std::cell::{
    Cell,
    RefCell,
};
use std::rc::Rc;
use typed_tls::typed_tls;

use okinawa_rc_state::RcStateListener;
use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::RestartableScopeExt;
use okinawa_slots::SlotGroup;
use okinawa_tracked_slots::TrackedSlotGroup;
use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
use support::TestRecomposer as RcRecomposer;

typed_tls!(Input: dyn RcStateListener);
impl RcStateChannel for Input {}

#[test]
fn owning_occurrence_passes_raw_slots_into_a_cached_child_and_cleans_them_when_omitted() {
    let recomposer = RcRecomposer::<Input>::new();
    let shown = ScopedRcState::<_, Input>::new(true);
    let tick = ScopedRcState::<_, Input>::new(0);
    let visible = shown.clone();
    let frame = tick.clone();
    let runs = Rc::new(Cell::new(0));
    let executions = runs.clone();
    let weak_value = Rc::new(RefCell::new(None));
    let recorded_weak = weak_value.clone();
    let child = RestartableScopeHolder::new(move |group: SlotGroup| {
        executions.set(executions.get() + 1);

        group.enter(|slots| {
            let value = slots.remember(|| Rc::new(42));

            *recorded_weak.borrow_mut() = Some(Rc::downgrade(&value));

            *value
        })
    });
    let owner = TrackedSlotGroup::new();
    let retained_raw = Rc::new(RefCell::new(None));
    let recorded_raw = retained_raw.clone();
    let root = RestartableScopeHolder::new(move |()| {
        frame.get();

        if visible.get() {
            let raw = owner.occur();

            *recorded_raw.borrow_mut() = Some(raw.clone());

            assert_eq!(child.call(raw), 42);
        }
    });

    recomposer.run_initial(|| root.call(()));

    assert_eq!(runs.get(), 1);

    recomposer.with_observation(|| tick.set(1));

    recomposer.recompose();

    assert_eq!(runs.get(), 1); // Parent occurred storage; child reused its cache.
    assert!(weak_value.borrow().as_ref().unwrap().upgrade().is_some());

    recomposer.with_observation(|| shown.set(false));

    recomposer.recompose();

    assert!(weak_value.borrow().as_ref().unwrap().upgrade().is_none());

    // Raw handle retained elsewhere neither owns lifecycle nor prevents slot cleanup.
    assert_eq!(
        retained_raw
            .borrow()
            .as_ref()
            .unwrap()
            .enter(|slots| slots.remember(|| 7_u8)),
        7
    );

    recomposer.dispose();
}
