/// A chain of nested relay installations.
pub trait RelayChain: Sized {
    /// Appends the next relay or chain inside the existing installations.
    fn then<B: RelayChain>(self, next: B) -> RelayPair<Self, B> {
        RelayPair {
            previous: self,
            next,
        }
    }

    /// Installs the relays from left to right and runs the block inside all of them.
    fn run<R>(self, body: impl FnOnce() -> R) -> R;
}

/// A relay or chain appended by [`RelayChain::then`].
pub struct RelayPair<A, B> {
    previous: A,
    next: B,
}

impl<A: RelayChain, B: RelayChain> RelayChain for RelayPair<A, B> {
    fn run<R>(self, body: impl FnOnce() -> R) -> R {
        let Self { previous, next } = self;
        previous.run(|| next.run(body))
    }
}
