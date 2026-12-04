/// Declares one typed key in a [`ProviderMap`](crate::ProviderMap).
pub trait ProviderKey: 'static {
    /// The actual value stored in the map for this key.
    type Value: Clone + PartialEq + 'static;
}
