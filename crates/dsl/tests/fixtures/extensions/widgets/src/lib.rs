pub use extension_keys::{
    ExtraSlots,
    Locale,
};
use extension_macros::custom_dsl;
pub use extension_macros::{
    ExtraSlots,
    Locale,
};
pub use framework::Slots;
use framework::{
    context,
    ctx_args,
};

#[context(support = ::framework::__context_support, Locale)]
pub fn caption(mut value: u32) -> u32 {
    custom_dsl! {
        value += #Locale.len() as u32;
    }
    value
}

#[context(support = ::framework::__context_support, Slots)]
pub fn panel(body: ctx_args!(Locale + Slots, impl FnOnce(u32) -> u32)) -> u32 {
    custom_dsl! {
        with_context { Locale: "fr" } { call(Locale + Slots) body(3) }
    }
}

#[context(support = ::framework::__context_support, ExtraSlots)]
pub fn extra_row() -> u32 {
    custom_dsl! { #ExtraSlots.remember(|| 4) }
}

#[context(support = ::framework::__context_support, Slots)]
pub fn ordinary_row() -> u32 {
    custom_dsl! { remember [] { 20 } }
}

#[doc(hidden)]
pub use framework::__protocol;

#[doc(hidden)]
#[macro_export]
macro_rules! emit {
    (payload { $plan:tt }) => {
        1 + $crate::__protocol::render! { plan $plan }
    };
}
