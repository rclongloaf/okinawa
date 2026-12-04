use extension_macros::widget;

framework::declare_context_key!(
    __fixture_locale_lookup as __fixture_locale,
    Locale,
    "fixture::Locale"
);

#[macro_export]
macro_rules! __locale_pass {
    ($name:ident) => {
        $name
    };
}

#[macro_export]
macro_rules! __locale_save {
    ($name:ident) => {
        $name.to_owned()
    };
}

#[macro_export]
macro_rules! __locale_restore {
    ($name:ident) => {
        $name.as_str()
    };
}

#[widget(context(LocaleOnly))]
pub fn caption(mut value: u32) -> u32 {
    view! {
        value += #Locale.len() as u32;
    }
    value
}

#[widget(context(SlotsOnly))]
pub fn panel(#[widget(context(Localized))] body: impl FnOnce(u32) -> u32) -> u32 {
    view! {
        with_context { Locale: "fr" } { body(3) }
    }
}

framework::declare_context_key!(
    __fixture_extra_slots_lookup as __fixture_extra_slots,
    ExtraSlots,
    "fixture::ExtraSlots"
);

#[widget(context(ExtraSlotsOnly))]
pub fn extra_row() -> u32 {
    view! { #ExtraSlots.remember(|| 4) }
}

#[widget(context(SlotsOnly))]
pub fn ordinary_row() -> u32 {
    view! { remember [] { 20 } }
}
