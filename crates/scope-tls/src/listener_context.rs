use std::rc::Rc;

use okinawa_scope::RecomposeScopeListener;
use typed_tls::{
    AccessError,
    scoped_tls,
};

type Listener = Rc<dyn RecomposeScopeListener>;

scoped_tls!(static CURRENT_LISTENER: dyn RecomposeScopeListener + 'static);

/// Temporarily installs one okinawa-scope listener in the current thread.
pub fn with_recompose_scope_listener<R>(listener: Listener, body: impl FnOnce() -> R) -> R {
    CURRENT_LISTENER.set(listener.as_ref(), body)
}

/// Runs `body` with the currently installed okinawa-scope listener.
///
/// # Panics
///
/// Panics when [`with_recompose_scope_listener`] has not installed a listener.
#[track_caller]
pub fn with_current_recompose_scope_listener<R>(
    body: impl FnOnce(&(dyn RecomposeScopeListener + 'static)) -> R,
) -> R {
    match CURRENT_LISTENER.try_with(body) {
        Ok(result) => result,
        Err(AccessError::NotInstalled) => panic!(
            "okinawa_scope_tls.contract: no RecomposeScopeListener is installed in the current thread"
        ),
    }
}
