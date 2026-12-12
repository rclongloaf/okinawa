use std::cell::Cell;
use std::marker::PhantomData;
use std::panic::{
    AssertUnwindSafe,
    catch_unwind,
};
use std::rc::Rc;

use okinawa_rc_state::{
    RcStateEvent,
    RcStateKey,
    RcStateListener,
};
use okinawa_rc_state_tls::{
    RcStateChannel,
    with_forwarding_listener,
};
use okinawa_recomposer::Recomposer;
use okinawa_scope::RestartableScopeHolder;
use okinawa_scope_tls::RestartableScopeExt;

use crate::RcStateRecomposerListener;

mod subscribed;

pub use subscribed::SubscribedRcRecomposer;

/// Owns a running RcState composition.
///
/// Dropping it retires a usable graph. A poisoned graph is
/// released without dispatching lifecycle callbacks again.
pub struct RcRecomposer<K: RcStateChannel> {
    state: Rc<RecomposerState>,
    channel: PhantomData<fn() -> K>,
}

struct RecomposerState {
    direct: RcStateRecomposerListener<RcStateKey>,
    phase: Cell<RecompositionState>,
}

impl RecomposerState {
    fn new() -> Self {
        Self {
            direct: RcStateRecomposerListener::new(Recomposer::new()),
            phase: Cell::new(RecompositionState::Ready),
        }
    }

    #[track_caller]
    fn with_active_listener<K: RcStateChannel, R>(
        &self,
        body: impl FnOnce(&Recomposer<RcStateKey>) -> R,
    ) -> R {
        assert!(
            self.phase.get() != RecompositionState::Running,
            "okinawa_rc_recomposer: recursive recomposition",
        );
        self.phase.set(RecompositionState::Running);
        let _guard = RecompositionGuard(self);
        with_forwarding_listener::<K, _>(&self.direct, || body(self.direct.recomposer()))
    }
}

impl RcStateListener for RecomposerState {
    fn on_state_event(&self, event: RcStateEvent) {
        // The temporary TLS listener processes events during a run.
        if self.phase.get() == RecompositionState::Ready {
            self.direct.on_state_event(event);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecompositionState {
    Ready,
    Running,
    Poisoned,
}

struct RecompositionGuard<'a>(&'a RecomposerState);

impl Drop for RecompositionGuard<'_> {
    fn drop(&mut self) {
        self.0
            .phase
            .set(if self.0.direct.recomposer().is_poisoned() {
                RecompositionState::Poisoned
            } else {
                RecompositionState::Ready
            });
    }
}

impl<K: RcStateChannel> RcRecomposer<K> {
    /// Supplies the recomposer and its initial output to a synchronous observation block.
    /// State changes in the block reach this recomposer.
    pub fn start_with_observation<T: 'static, R>(
        composition: impl FnMut() -> T + 'static,
        body: impl FnOnce(&Self, T) -> R,
    ) -> R {
        let state = Rc::new(RecomposerState::new());

        with_forwarding_listener::<K, _>(state.as_ref(), || {
            let result =
                state.with_active_listener::<K, _>(|inner| Self::run_initial(inner, composition));
            let recomposer = Self {
                state: state.clone(),
                channel: PhantomData,
            };
            body(&recomposer, result)
        })
    }

    /// Drains pending work.
    /// State changes during lifecycle callbacks are processed on the next call.
    /// Panics if called recursively on the same recomposer.
    #[track_caller]
    pub fn recompose(&self) {
        self.state
            .with_active_listener::<K, _>(Recomposer::recompose);
    }

    fn run_initial<T: 'static>(
        inner: &Recomposer<RcStateKey>,
        mut composition: impl FnMut() -> T + 'static,
    ) -> T {
        // The graph root returns unit. This slot transfers only its first output to the caller.
        let result = Rc::new(Cell::new(None));
        let mut result_slot = Some(result.clone());
        let root = RestartableScopeHolder::new(move |()| {
            let value = composition();
            if let Some(slot) = result_slot.take() {
                slot.set(Some(value));
            }
        });
        inner.run_initial(|| {
            root.call(());
            result.take().expect("initial composition sets a result")
        })
    }
}

impl<K: RcStateChannel> Drop for RcRecomposer<K> {
    fn drop(&mut self) {
        if self.state.direct.recomposer().is_poisoned() {
            return;
        }

        let dispose = || self.state.with_active_listener::<K, _>(Recomposer::dispose);
        if std::thread::panicking() {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(dispose)) {
                // Preserve the original unwind, including when a panic payload has a destructor.
                std::mem::forget(payload);
            }
        } else {
            dispose();
        }
    }
}
