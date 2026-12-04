#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum OccurrenceKey<S, L> {
    Scope(S),
    Leaf(L),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Occurrence<S, L> {
    pub key: OccurrenceKey<S, L>,
    pub parent: Option<S>,
    pub fresh: bool,
}
