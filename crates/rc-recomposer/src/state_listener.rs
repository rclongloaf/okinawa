use okinawa_rc_state::{
    RcStateEvent,
    RcStateKey,
    RcStateListener,
};
use okinawa_recomposer::{
    DependencyEvent,
    ExternalDependency,
    Recomposer,
};

/// Converts `RcState` events into this configured recomposer dependency type.
#[derive(Clone)]
pub struct RcStateRecomposerListener<D>
where
    D: ExternalDependency,
{
    recomposer: Recomposer<D>,
}

impl<D> RcStateRecomposerListener<D>
where
    D: ExternalDependency,
{
    pub fn new(recomposer: Recomposer<D>) -> Self {
        Self { recomposer }
    }

    pub(crate) fn recomposer(&self) -> &Recomposer<D> {
        &self.recomposer
    }
}

impl<D> RcStateListener for RcStateRecomposerListener<D>
where
    D: ExternalDependency + From<RcStateKey>,
{
    fn on_state_event(&self, event: RcStateEvent) {
        let event = match event {
            RcStateEvent::Read(key) => DependencyEvent::Read(D::from(key)),
            RcStateEvent::Write(key) => DependencyEvent::Write(D::from(key)),
            RcStateEvent::Changed(key) => DependencyEvent::Changed(D::from(key)),
        };

        self.recomposer.dependency_event(event);
    }
}
