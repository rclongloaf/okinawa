use otaru_context::{
    ContextSnapshot,
    Mutable,
    Shared,
    context_key,
};

#[context_key(Shared<str>)]
pub enum Locale {}

impl ContextSnapshot for Locale {
    type Saved = String;

    fn save(value: &&str) -> String {
        (*value).to_owned()
    }

    fn restore(saved: &String) -> &str {
        saved.as_str()
    }
}

#[context_key(Mutable<okinawa_slots::SlotGroupSession>)]
pub enum ExtraSlots {}
