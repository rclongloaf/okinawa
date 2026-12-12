use std::any::TypeId;
use std::fmt;
use std::rc::Rc;

use rpds::HashTrieMap;

use crate::ProviderKey;
use crate::value::{
    ErasedValue,
    TypedValue,
};

/// An immutable, identity-comparable provider snapshot backed by a HAMT.
///
/// Clones share their root, and an update copies only the path to its changed
/// binding. The map transports abstract values only. Static/dynamic provider
/// policy is implemented by helpers outside the map itself.
///
/// # Equality
///
/// Equality is intentionally based only on the identity of the HAMT root and
/// therefore takes `O(1)`. A clone and an unchanged update compare equal. Two
/// maps reconstructed independently from equal bindings compare unequal.
///
/// Preserve snapshot identity by cloning a [`ProviderMap`] and applying
/// persistent updates to it. Do not deep-copy, serialize and restore, or
/// otherwise rebuild provider maps when their equality is used for deciding
/// whether a scope may reuse its cached result. Composition trees are expected
/// to rebuild provider snapshots from their live roots instead.
#[derive(Clone, Default)]
pub struct ProviderMap {
    entries: HashTrieMap<TypeId, Rc<dyn ErasedValue>>,
}

impl ProviderMap {
    /// Creates an empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a snapshot in which `K` is bound to `value`.
    pub fn with_binding<K>(&self, value: K::Value) -> Self
    where
        K: ProviderKey,
    {
        let key = TypeId::of::<K>();
        let value: Rc<dyn ErasedValue> = Rc::new(TypedValue(value));

        if self
            .entries
            .get(&key)
            .is_some_and(|current| current.equals(value.as_ref()))
        {
            return self.clone();
        }

        Self {
            entries: self.entries.insert(key, value),
        }
    }

    /// Runs `body` with a child snapshot in which `K` is bound to `value`.
    pub fn provide<K, R>(&self, value: K::Value, body: impl FnOnce(&ProviderMap) -> R) -> R
    where
        K: ProviderKey,
    {
        let child = self.with_binding::<K>(value);

        body(&child)
    }

    /// Returns a clone of the binding stored for `K`.
    ///
    /// Missing bindings and type-contract violations are programmer errors and
    /// therefore panic.
    #[track_caller]
    pub fn binding<K>(&self) -> K::Value
    where
        K: ProviderKey,
    {
        self.try_binding::<K>().unwrap_or_else(|| {
            panic!(
                "okinawa_provider.provider.contract: missing provider key {}",
                std::any::type_name::<K>()
            )
        })
    }

    /// Returns the binding when the provider key exists in this snapshot.
    #[track_caller]
    pub fn try_binding<K>(&self) -> Option<K::Value>
    where
        K: ProviderKey,
    {
        self.entries.get(&TypeId::of::<K>()).map(|value| {
            value
                .as_any()
                .downcast_ref::<K::Value>()
                .unwrap_or_else(|| {
                    panic!(
                        "okinawa_provider.provider.contract: value type mismatch for {}",
                        std::any::type_name::<K>()
                    )
                })
                .clone()
        })
    }

    /// Returns whether both handles share the same immutable map allocation.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.entries.ptr_eq(&other.entries)
    }
}

impl PartialEq for ProviderMap {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}

impl fmt::Debug for ProviderMap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProviderMap")
            .field("len", &self.entries.size())
            .finish()
    }
}
