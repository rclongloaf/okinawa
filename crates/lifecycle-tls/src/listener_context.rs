use std::rc::Rc;

use okinawa_lifecycle::LifecycleOccurrenceListener;
use typed_tls::{
    AccessError,
    scoped_tls,
};

type Listener = Rc<dyn LifecycleOccurrenceListener>;

scoped_tls!(static CURRENT_LISTENER: dyn LifecycleOccurrenceListener + 'static);

/// Temporarily installs one lifecycle-occurrence listener in the current thread.
pub fn with_lifecycle_occurrence_listener<R>(listener: Listener, body: impl FnOnce() -> R) -> R {
    CURRENT_LISTENER.set(listener.as_ref(), body)
}

/// Runs `body` with the currently installed lifecycle-occurrence listener.
///
/// # Panics
///
/// Panics when [`with_lifecycle_occurrence_listener`] has not installed a listener.
#[track_caller]
pub fn with_current_lifecycle_occurrence_listener<R>(
    body: impl FnOnce(&(dyn LifecycleOccurrenceListener + 'static)) -> R,
) -> R {
    match CURRENT_LISTENER.try_with(body) {
        Ok(result) => result,
        Err(AccessError::NotInstalled) => panic!(
            "okinawa_lifecycle_tls.contract: no LifecycleOccurrenceListener is installed in the current thread"
        ),
    }
}
