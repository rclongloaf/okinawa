use super::ArcStateKey;

/// Transferable access event emitted by the shared state family.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArcStateEvent {
    Read(ArcStateKey),
    /// Emitted before equality comparison or mutation.
    Write(ArcStateKey),
    /// Emitted after a non-equivalent value has been installed.
    Changed(ArcStateKey),
}

/// Listener contract owned by the [`ArcState`](crate::ArcState) family.
///
/// Called synchronously on the accessing thread, outside the value lock.
/// The listener is supplied per access and does not need to be `Send + Sync`.
pub trait ArcStateListener {
    fn on_state_event(&self, event: ArcStateEvent);
}

impl<F> ArcStateListener for F
where
    F: Fn(ArcStateEvent),
{
    fn on_state_event(&self, event: ArcStateEvent) {
        self(event);
    }
}
