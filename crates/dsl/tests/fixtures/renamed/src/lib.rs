use otaru::prelude::context::context;
use renamed::{
    Composable,
    compose,
};

#[context(Composable)]
pub fn identity<T>(value: T) -> T {
    value
}

#[context(Composable)]
pub fn nested(value: u32) -> u32 {
    compose! {
        let callback = remember all { std::rc::Rc::new(value) };

        restartable {
            cached (input = *callback) { call(Composable) crate::identity::<u32>(input) }
        }
    }
}
