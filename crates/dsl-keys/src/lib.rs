//! Context keys for Okinawa's standard dialect.
#![forbid(unsafe_code)]

use okinawa_provider::ProviderMap;
use okinawa_slots::SlotGroupSession;
use otaru_context::{
    ContextSnapshot,
    Mutable,
    Shared,
    context_key,
};

/// The provider map visible to a composition.
#[context_key(Shared<ProviderMap>)]
pub enum Providers {}

impl ContextSnapshot for Providers {
    type Saved = ProviderMap;

    fn save(value: &&ProviderMap) -> ProviderMap {
        ProviderMap::clone(value)
    }

    fn restore(saved: &ProviderMap) -> &ProviderMap {
        saved
    }
}

/// The active session used by slot-based operations.
#[context_key(Mutable<SlotGroupSession>)]
pub enum Slots {}
