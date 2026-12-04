use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use super::buffer::SlotBuffer;
use super::keyed_group::{
    KeyedGroup,
    KeyedGroupSession,
};
use super::match_group::{
    MatchGroup,
    MatchGroupSession,
};

pub(super) struct SlotGroupState {
    slots: SlotBuffer,
    active: bool,
}

struct KeyedValue<K, V> {
    key: K,
    value: V,
}

/// An independent positionally reconciled group of remembered slots.
///
/// A group has no stored parent or occurrence policy and can be remembered as
/// an ordinary value.
#[derive(Clone)]
pub struct SlotGroup {
    inner: Rc<RefCell<SlotGroupState>>,
}

impl Default for SlotGroup {
    fn default() -> Self {
        Self::new()
    }
}

impl SlotGroup {
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(SlotGroupState {
                slots: SlotBuffer::default(),
                active: false,
            })),
        }
    }

    /// Reconciles this group's positional slots for the duration of `body`.
    pub fn enter<R>(&self, body: impl FnOnce(&mut SlotGroupSession) -> R) -> R {
        body(&mut self.open())
    }

    /// Starts a positional pass. Dropping the session closes it.
    pub fn open(&self) -> SlotGroupSession {
        let mut state = self.inner.borrow_mut();
        if state.active {
            panic!("okinawa_slots.group.contract: slot group reentered");
        }
        state.active = true;

        SlotGroupSession {
            group: self.clone(),
            cursor: 0,
        }
    }

    /// Clears all stored slots when a caller-owned lifetime policy retires this group.
    pub fn clear_slots(&self) {
        let mut state = self.inner.borrow_mut();

        if state.active {
            panic!("okinawa_slots.group.contract: active group cleared");
        }

        state.slots.clear();
    }
}

impl PartialEq for SlotGroup {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for SlotGroup {}

/// Positional cursor for one execution of a [`SlotGroup`].
pub struct SlotGroupSession {
    group: SlotGroup,
    cursor: usize,
}

impl SlotGroupSession {
    pub fn remember<T>(&mut self, init: impl FnOnce() -> T) -> T
    where
        T: Clone + 'static,
    {
        let mut state = self.group.inner.borrow_mut();

        if let Some(value) = state.slots.next::<T>(&mut self.cursor) {
            return value.clone();
        }

        let value = init();

        state.slots.push(&mut self.cursor, value.clone());

        value
    }

    pub fn remember_keyed<K, T>(&mut self, keys: K, init: impl FnOnce() -> T) -> T
    where
        K: PartialEq + 'static,
        T: Clone + 'static,
    {
        let start = self.cursor;
        let mut state = self.group.inner.borrow_mut();

        if let Some(stored) = state.slots.next::<KeyedValue<K, T>>(&mut self.cursor) {
            if stored.key == keys {
                return stored.value.clone();
            }

            let value = init();

            state.slots.replace(
                start,
                KeyedValue {
                    key: keys,
                    value: value.clone(),
                },
            );

            return value;
        }

        let value = init();

        state.slots.push(
            &mut self.cursor,
            KeyedValue {
                key: keys,
                value: value.clone(),
            },
        );

        value
    }

    /// Enters another independently stored raw group.
    pub fn enter_group<R>(
        &mut self,
        child: &SlotGroup,
        body: impl FnOnce(&mut SlotGroupSession) -> R,
    ) -> R {
        child.enter(body)
    }

    /// Remembers a keyed controller in the next positional slot and enters it.
    ///
    /// Repeated calls at the same slot reuse its child groups by key. For an
    /// independently stored controller, call [`KeyedGroup::enter`] directly.
    pub fn enter_keyed_group<K, R>(
        &mut self,
        body: impl FnOnce(&mut KeyedGroupSession<K>) -> R,
    ) -> R
    where
        K: Eq + Hash + 'static,
    {
        self.keyed_group().enter(body)
    }

    pub fn keyed_group<K: Eq + Hash + 'static>(&mut self) -> KeyedGroup<K> {
        self.remember(KeyedGroup::new)
    }

    /// Remembers a match controller in the next positional slot and enters it.
    ///
    /// The selected case retains its slots until its key changes or no case is
    /// selected. For independent storage, call [`MatchGroup::enter`] directly.
    pub fn enter_match_group<K, R>(
        &mut self,
        body: impl FnOnce(&mut MatchGroupSession<K>) -> R,
    ) -> R
    where
        K: Clone + Eq + Hash + 'static,
    {
        self.match_group().enter(body)
    }

    pub fn match_group<K: Clone + Eq + Hash + 'static>(&mut self) -> MatchGroup<K> {
        self.remember(MatchGroup::new)
    }
}

impl Drop for SlotGroupSession {
    fn drop(&mut self) {
        let mut state = self.group.inner.borrow_mut();
        state.active = false;
        if !std::thread::panicking() {
            state.slots.truncate(self.cursor);
        }
    }
}
