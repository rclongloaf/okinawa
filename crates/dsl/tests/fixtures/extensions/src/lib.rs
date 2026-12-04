use extension_macros::widget;
use extension_widgets::{
    caption,
    panel as show,
};

#[macro_export]
macro_rules! __fixture_plus_one {
    (context $environment:tt payload { $plan:tt }) => {
        1 + ::renamed::__protocol::render! { context $environment plan $plan }
    };
}

#[widget(context(SlotsOnly))]
pub fn app(offset: u32) -> u32 {
    view! {
        scope {
            call show(|index| {
                scope {
                    plus_one { call caption(index + offset) }
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use okinawa_rc_recomposer::RcRecomposer;
    use okinawa_rc_state::RcStateListener;
    use okinawa_rc_state_tls::RcStateChannel;
    use okinawa_tracked_slots::TrackedSlotGroup;
    use okinawa_tracked_slots_tls::TrackedSlotGroupExt;
    use typed_tls::typed_tls;

    typed_tls!(Events: dyn RcStateListener);
    impl RcStateChannel for Events {}

    #[test]
    fn external_plugin_composes_with_scope_and_a_foreign_callback() {
        let root_slots = TrackedSlotGroup::new();
        RcRecomposer::<Events>::start_with_observation(
            move || root_slots.enter(|slots| super::app(7, slots)),
            |_, result| assert_eq!(result, 13),
        );
    }

    #[test]
    fn renamed_block_macro_works_standalone() {
        let value = extension_macros::view!(context {}, {
            plus_one { 10 }
        });
        assert_eq!(value, 11);
    }
}

#[macro_export]
macro_rules! __fixture_inline_scope {
    (context $environment:tt payload { $plan:tt }) => {
        ::renamed::__protocol::render! { context $environment plan $plan }
    };
}

#[extension_macros::inline_scope]
pub fn app_without_slots(value: u32) -> u32 {
    view! {
        scope { plus_one { value } }
    }
}

#[test]
fn replacement_scope_uses_the_same_body_protocol_without_slots() {
    assert_eq!(app_without_slots(10), 11);
}

#[doc(hidden)]
pub use extension_widgets::{
    __fixture_extra_slots,
    __fixture_locale,
    __locale_pass,
    __locale_restore,
    __locale_save,
};

#[cfg(test)]
#[widget(context(WithExtraSlots))]
fn traced_branches(traced: bool, events: &mut Vec<u8>) -> u32 {
    use extension_widgets::{
        extra_row,
        ordinary_row as row,
    };
    view! {
        let mut sum = 0;
        for _ in [(), ()] {
            sum += call extra_row();
        }
        sum + if traced {
            call row()
        } else {
            call caption(1)
        }
    }
}

#[test]
fn tracing_and_slots_transform_the_same_if_using_cross_crate_schemas() {
    let slots = renamed::SlotGroup::new();
    let extra = renamed::SlotGroup::new();
    let mut events = Vec::new();
    let first = slots
        .enter(|slots| extra.enter(|extra| traced_branches(true, &mut events, slots, extra, "en")));
    let second = slots.enter(|slots| {
        extra.enter(|extra| traced_branches(false, &mut events, slots, extra, "en"))
    });
    assert_eq!((first, second), (28, 11));
    assert_eq!(events, [0, 1]);
}

#[test]
fn both_slot_keys_isolate_their_branches() {
    #[extension_macros::widget_with_two_slot_keys(context(WithExtraSlots))]
    fn render(first: bool) -> (u32, u32) {
        view! {
            if first {
                (#Slots.remember(|| 10), #ExtraSlots.remember(|| 100))
            } else {
                (#Slots.remember(|| 20), #ExtraSlots.remember(|| 200))
            }
        }
    }

    let slots = renamed::SlotGroup::new();
    let extra = renamed::SlotGroup::new();
    let first = slots.enter(|slots| extra.enter(|extra| render(true, slots, extra, "en")));
    let second = slots.enter(|slots| extra.enter(|extra| render(false, slots, extra, "en")));
    assert_eq!(first, (10, 100));
    assert_eq!(second, (20, 200));
}
