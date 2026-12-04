#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CacheStatus<S> {
    Valid,
    Invalid,
    DirtyDescendant(S),
}
