use renamed::{
    Composable,
    context,
};

#[context(Composable)]
pub fn identity<T>(value: T) -> T {
    value
}

#[context(Composable)]
pub fn nested(value: u32) -> u32 {
    compose! {
        let callback = remember all { std::rc::Rc::new(value) };

        scope { call crate::identity::<u32>(*callback) }
    }
}
