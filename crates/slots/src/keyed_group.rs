use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

use super::slot_group::{
    SlotGroup,
    SlotGroupSession,
};

struct KeyedEntry {
    group: SlotGroup,
    last_seen_pass: u64,
}

struct KeyedState<K> {
    groups: HashMap<K, KeyedEntry>,
    pass: u64,
    active: bool,
}

impl<K> KeyedState<K> {
    fn start_pass(&mut self) -> u64 {
        if self.pass == u64::MAX {
            for entry in self.groups.values_mut() {
                entry.last_seen_pass = 0;
            }

            self.pass = 1;
        } else {
            self.pass += 1;
        }

        self.pass
    }
}

/// Slot controller mapping one typed key family to slot groups.
pub struct KeyedGroup<K> {
    inner: Rc<RefCell<KeyedState<K>>>,
}

impl<K> Clone for KeyedGroup<K> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<K> Default for KeyedGroup<K>
where
    K: Eq + Hash + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K> KeyedGroup<K>
where
    K: Eq + Hash + 'static,
{
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(KeyedState {
                groups: HashMap::new(),
                pass: 0,
                active: false,
            })),
        }
    }

    /// Enters this independently stored controller without consuming a parent slot.
    /// Keys omitted by a successful pass are removed; duplicate keys panic.
    pub fn enter<R>(&self, body: impl FnOnce(&mut KeyedGroupSession<K>) -> R) -> R {
        body(&mut self.open())
    }

    /// Starts a keyed pass and reconciles unvisited entries when it closes.
    pub fn open(&self) -> KeyedGroupSession<K> {
        let mut state = self.inner.borrow_mut();
        if state.active {
            panic!("okinawa_slots.keyed.contract: keyed group reentered");
        }
        state.active = true;
        let pass = state.start_pass();
        KeyedGroupSession {
            group: self.clone(),
            pass,
        }
    }
}

impl<K> PartialEq for KeyedGroup<K> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<K> Eq for KeyedGroup<K> {}

pub struct KeyedGroupSession<K> {
    group: KeyedGroup<K>,
    pass: u64,
}

impl<K> KeyedGroupSession<K>
where
    K: Eq + Hash + 'static,
{
    /// Enters the slot group associated with `key` for this occurrence.
    pub fn key<R>(&mut self, key: K, body: impl FnOnce(&mut SlotGroupSession) -> R) -> R {
        body(&mut self.open_key(key))
    }

    pub fn open_key(&mut self, key: K) -> SlotGroupSession {
        let child = {
            let mut state = self.group.inner.borrow_mut();
            let entry = state.groups.entry(key).or_insert_with(|| KeyedEntry {
                group: SlotGroup::new(),
                last_seen_pass: 0,
            });

            if entry.last_seen_pass == self.pass {
                panic!("okinawa_slots.keyed.contract: duplicate key in one keyed group");
            }

            entry.last_seen_pass = self.pass;

            entry.group.clone()
        };

        child.open()
    }
}

impl<K> Drop for KeyedGroupSession<K> {
    fn drop(&mut self) {
        let mut state = self.group.inner.borrow_mut();
        state.active = false;
        if !std::thread::panicking() {
            state
                .groups
                .retain(|_, entry| entry.last_seen_pass == self.pass);
        }
    }
}
