use std::marker::PhantomData;

use okinawa_rc_state_tls::RcStateChannel;

use crate::{
    RcRecomposer,
    ResultRecomposer,
};

/// A composition to start in its own TLS observation block.
pub trait Observation {
    /// The recomposer passed to the observation block.
    type Recomposer: 'static;

    /// The output of the initial composition.
    type Output: 'static;

    #[doc(hidden)]
    fn start<R>(self, body: impl FnOnce(&Self::Recomposer, Self::Output) -> R) -> R;
}

struct Composition<K, T, F> {
    calculate: F,
    types: PhantomData<fn() -> (K, T)>,
}

impl<K, T, F> Observation for Composition<K, T, F>
where
    K: RcStateChannel,
    T: 'static,
    F: FnMut() -> T + 'static,
{
    type Recomposer = RcRecomposer<K>;
    type Output = T;

    fn start<R>(self, body: impl FnOnce(&Self::Recomposer, Self::Output) -> R) -> R {
        RcRecomposer::start_with_observation(self.calculate, body)
    }
}

/// Prepares a composition to run in an observation chain.
pub fn observe<K: RcStateChannel, T: 'static>(
    calculate: impl FnMut() -> T + 'static,
) -> impl Observation<Recomposer = RcRecomposer<K>, Output = T> {
    Composition {
        calculate,
        types: PhantomData,
    }
}

struct ResultComposition<K, T, F> {
    calculate: F,
    types: PhantomData<fn() -> (K, T)>,
}

/// Prepares a composition that supplies a [`ResultRecomposer`] to the observation block.
pub fn observe_with_result<K, T>(
    calculate: impl FnMut() -> T + 'static,
) -> impl for<'scope> ObservationChain<
    Recomposers<'scope> = ResultRecomposer<K, T, &'scope RcRecomposer<K>>,
>
where
    K: RcStateChannel,
    T: Clone + PartialEq + 'static,
{
    ResultComposition {
        calculate,
        types: PhantomData,
    }
}

/// Compositions that can be started as a chain of nested observation blocks.
///
/// Each call to `then` groups the preceding chain and the next observation
/// into a pair. Three observations appended in order yield
/// `((first, second), third)`.
pub trait ObservationChain: Sized {
    /// Values supplied by the observations, grouped by the calls to `then`.
    type Recomposers<'scope>;

    /// Appends the next observation or chain as the innermost block.
    fn then<B: ObservationChain>(self, next: B) -> ObservationPair<Self, B> {
        ObservationPair {
            previous: self,
            next,
        }
    }

    /// Starts the compositions from left to right and ends them in reverse order.
    fn run<R>(self, body: impl for<'scope> FnOnce(Self::Recomposers<'scope>) -> R) -> R;

    #[doc(hidden)]
    fn shorten<'short, 'long: 'short>(
        recomposers: Self::Recomposers<'long>,
    ) -> Self::Recomposers<'short>;
}

impl<A: Observation> ObservationChain for A {
    type Recomposers<'scope> = (&'scope A::Recomposer, A::Output);

    fn run<R>(self, body: impl for<'scope> FnOnce(Self::Recomposers<'scope>) -> R) -> R {
        self.start(|recomposer, result| body((recomposer, result)))
    }

    fn shorten<'short, 'long: 'short>(
        recomposers: Self::Recomposers<'long>,
    ) -> Self::Recomposers<'short> {
        recomposers
    }
}

impl<K, T, F> ObservationChain for ResultComposition<K, T, F>
where
    K: RcStateChannel,
    T: Clone + PartialEq + 'static,
    F: FnMut() -> T + 'static,
{
    type Recomposers<'scope> = ResultRecomposer<K, T, &'scope RcRecomposer<K>>;

    fn run<R>(self, body: impl for<'scope> FnOnce(Self::Recomposers<'scope>) -> R) -> R {
        ResultRecomposer::start_with_observation(self.calculate, body)
    }

    fn shorten<'short, 'long: 'short>(
        recomposer: Self::Recomposers<'long>,
    ) -> Self::Recomposers<'short> {
        recomposer
    }
}

/// An observation appended to an existing chain by [`ObservationChain::then`].
pub struct ObservationPair<A, B> {
    previous: A,
    next: B,
}

impl<A: ObservationChain, B: ObservationChain> ObservationChain for ObservationPair<A, B> {
    type Recomposers<'scope> = (A::Recomposers<'scope>, B::Recomposers<'scope>);

    fn run<R>(self, body: impl for<'scope> FnOnce(Self::Recomposers<'scope>) -> R) -> R {
        let Self { previous, next } = self;
        previous.run(|previous| next.run(|next| body((A::shorten(previous), B::shorten(next)))))
    }

    fn shorten<'short, 'long: 'short>(
        (previous, next): Self::Recomposers<'long>,
    ) -> Self::Recomposers<'short> {
        (A::shorten(previous), B::shorten(next))
    }
}
