use super::RcStateKey;

/// Access event emitted by the reference-counted local state family.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RcStateEvent {
    Read(RcStateKey),
    /// Emitted before equality comparison or mutation.
    Write(RcStateKey),
    /// Emitted after a non-equivalent value has been installed.
    Changed(RcStateKey),
}

/// Listener contract owned by the [`RcState`](crate::RcState) family.
pub trait RcStateListener {
    fn on_state_event(&self, event: RcStateEvent);
}

impl<F> RcStateListener for F
where
    F: Fn(RcStateEvent),
{
    fn on_state_event(&self, event: RcStateEvent) {
        self(event);
    }
}
