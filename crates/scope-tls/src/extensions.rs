use okinawa_scope::RecomposeScopeHolder;

use crate::with_current_recompose_scope_listener;

pub trait RecomposeScopeExt<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    /// Calls the scope through the TLS listener and returns its current value.
    fn call(&self, input: I) -> O;
}

impl<I, O> RecomposeScopeExt<I, O> for RecomposeScopeHolder<I, O>
where
    I: Clone + PartialEq + 'static,
    O: Clone + PartialEq + 'static,
{
    #[track_caller]
    fn call(&self, input: I) -> O {
        with_current_recompose_scope_listener(|listener| self.call_with_listener(listener, input))
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{
        AssertUnwindSafe,
        catch_unwind,
    };

    use super::*;

    #[test]
    fn helper_requires_an_installed_listener() {
        let scope = RecomposeScopeHolder::new(|(): ()| 1_u32);

        assert!(catch_unwind(AssertUnwindSafe(|| scope.call(()))).is_err());
    }
}
