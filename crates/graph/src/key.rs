use std::fmt::Debug;
use std::hash::Hash;

pub trait GraphKey: Clone + Eq + Hash + Debug + 'static {}

impl<T> GraphKey for T where T: Clone + Eq + Hash + Debug + 'static {}
