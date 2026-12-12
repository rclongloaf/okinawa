use okinawa_scope::CachedScopeHolder;

use crate::with_current_scope_listener;

pub trait CachedScopeExt<I, O> {
    /// Calls the scope through the TLS listener.
    fn call(&self, input: I, calculation: impl FnOnce(I) -> O) -> O;
}

impl<I, O> CachedScopeExt<I, O> for CachedScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + 'static,
{
    #[track_caller]
    fn call(&self, input: I, calculation: impl FnOnce(I) -> O) -> O {
        with_current_scope_listener(|listener| {
            self.call_with_listener(listener, input, calculation)
        })
    }
}
