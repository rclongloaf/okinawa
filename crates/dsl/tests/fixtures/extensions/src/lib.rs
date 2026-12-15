use extension_widgets::{
    caption,
    panel as show,
};
use renamed::{
    Slots,
    context,
};

mod extension_context {
    pub use extension_macros::__extension_context_host as __otaru_context_host;
}

#[doc(hidden)]
pub use extension_widgets as __widget_runtime;

#[doc(hidden)]
pub mod __split_runtime {
    pub use crate::__fixture_split_context as emit;
}

#[macro_export]
macro_rules! __fixture_split_context {
    (payload { left $left:tt right $right:tt }) => {{
        let group = ::renamed::SlotGroup::new();
        let mut session = group.open();
        let left = ::renamed::with_context! {
            merge { $crate::ExtraSlots: &mut session } {
                ::renamed::__protocol::render! { plan $left }
            }
        };
        let right = ::renamed::with_context! {
            merge { $crate::Locale: "fr-CA" } {
                ::renamed::__protocol::render! { plan $right }
            }
        };
        (left, right)
    }};
}

#[context(support = ::renamed::__context_support, facade = crate::extension_context, Slots)]
pub fn app(offset: u32) -> u32 {
    custom_dsl! {
        restartable {
            call(Slots) show(ctx(Locale + Slots) |index| {
                restartable {
                    plus_one { call(Locale) caption(index + offset) }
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
    fn standard_plugins_capture_an_external_key_from_the_active_context() {
        let slots = TrackedSlotGroup::new();
        RcRecomposer::<Events>::start_with_observation(
            move || {
                slots.enter(|slots| {
                    let locale = String::from("en");
                    let providers = renamed::ProviderMap::new();
                    renamed::compose!(context {
                        renamed::Slots: slots,
                        renamed::Providers: &providers,
                        super::Locale: locale.as_str()
                    }, {
                        let original = remember all { #super::Locale.len() };
                        let overridden = with_context { super::Locale: "fr-CA" } {
                            restartable { #super::Locale.len() }
                        };
                        (original, overridden, #super::Locale.len())
                    })
                })
            },
            |_, result| assert_eq!(result, (2, 5, 2)),
        );
    }

    #[test]
    fn scope_saves_a_key_read_by_the_other_fragment() {
        let slots = TrackedSlotGroup::new();
        let extra = renamed::SlotGroup::new();
        RcRecomposer::<Events>::start_with_observation(
            move || {
                slots.enter(|slots| {
                    extra.enter(|extra| {
                        extension_macros::custom_dsl!(context {
                            renamed::Slots: slots,
                            super::ExtraSlots: extra,
                            super::Locale: "en"
                        }, {
                            restartable {
                                split_context {
                                    (#super::ExtraSlots.remember(|| 10), #super::Locale.len())
                                } {
                                    #super::Locale.len()
                                }
                            }
                        })
                    })
                })
            },
            |_, result| assert_eq!(result, ((10, 2), 5)),
        );
    }

    #[test]
    fn remember_all_ignores_outer_keys_rebound_in_their_fragments() {
        let slots = renamed::SlotGroup::new();
        let extra = renamed::SlotGroup::new();
        let render = |locale: &str| {
            slots.enter(|slots| {
                extra.enter(|extra| {
                    extension_macros::custom_dsl!(context {
                        renamed::Slots: slots,
                        super::ExtraSlots: extra,
                        super::Locale: locale
                    }, {
                        remember all {
                            let result = split_context {
                                #super::ExtraSlots.remember(|| 11)
                            } {
                                plus_one { #super::Locale.len() }
                            };
                            std::rc::Rc::new(result)
                        }
                    })
                })
            })
        };
        let original = render("en");
        let changed = render("de-DE");
        assert_eq!(*original, (11, 6));
        assert!(std::rc::Rc::ptr_eq(&original, &changed));
    }

    #[test]
    fn renamed_block_macro_works_standalone() {
        let value = extension_macros::custom_dsl!(context {}, {
            plus_one { 10 }
        });
        assert_eq!(value, 11);
    }
}

#[macro_export]
macro_rules! __fixture_inline_scope {
    (payload { $plan:tt }) => {
        ::renamed::__protocol::render! { plan $plan }
    };
}

#[context()]
pub fn app_without_slots(value: u32) -> u32 {
    extension_macros::inline_scope! {
        restartable { plus_one { value } }
    }
}

#[test]
fn replacement_scope_uses_the_same_body_protocol_without_slots() {
    assert_eq!(app_without_slots(10), 11);
}

#[doc(hidden)]
pub use extension_widgets::{
    ExtraSlots,
    Locale,
};

#[cfg(test)]
#[context(support = ::renamed::__context_support, facade = crate::extension_context, Slots + ExtraSlots + Locale)]
fn traced_branches(traced: bool, events: &mut Vec<u8>) -> u32 {
    use extension_widgets::{
        extra_row,
        ordinary_row as row,
    };
    custom_dsl! {
        let mut sum = 0;
        for _ in [(), ()] {
            sum += call(ExtraSlots) extra_row();
        }
        sum + if traced {
            call(Slots) row()
        } else {
            call(Locale) caption(1)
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
    #[context(Slots + ExtraSlots + Locale)]
    fn render(first: bool) -> (u32, u32) {
        extension_macros::view_with_two_slot_keys! {
            if first {
                use renamed::Slots as RenderSlots;
                (#RenderSlots.remember(|| 10), #ExtraSlots.remember(|| 100))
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
