use okinawa_rc_state_tls::{
    RcStateChannel,
    ScopedRcState,
};

/// Wraps a root composition so its first result is a state handle.
///
/// Every execution of the root updates the same state. Read it between
/// recomposition passes while the listener for `K` is installed.
pub fn with_result_state<K, T>(
    mut composition: impl FnMut() -> T,
) -> impl FnMut() -> ScopedRcState<T, K>
where
    K: RcStateChannel,
    T: Clone + PartialEq + 'static,
{
    let mut result: Option<ScopedRcState<T, K>> = None;
    move || {
        let value = composition();
        let state = match &mut result {
            Some(state) => {
                state.set(value);
                state
            }
            empty @ None => empty.insert(ScopedRcState::new(value)),
        };
        state.clone()
    }
}
