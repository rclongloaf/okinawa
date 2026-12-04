use std::any::Any;

pub(super) trait ErasedValue {
    fn as_any(&self) -> &dyn Any;

    fn equals(&self, other: &dyn ErasedValue) -> bool;
}

pub(super) struct TypedValue<T>(pub(super) T);

impl<T> ErasedValue for TypedValue<T>
where
    T: Clone + PartialEq + 'static,
{
    fn as_any(&self) -> &dyn Any {
        &self.0
    }

    fn equals(&self, other: &dyn ErasedValue) -> bool {
        other
            .as_any()
            .downcast_ref::<T>()
            .is_some_and(|value| self.0 == *value)
    }
}
