#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CacheStatus<S> {
    Valid,
    Invalid,
    /// Validate again after running this restartable descendant.
    DirtyDescendant(S),
}
