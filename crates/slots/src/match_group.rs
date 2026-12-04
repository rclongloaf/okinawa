use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use super::slot_group::{
    SlotGroup,
    SlotGroupSession,
};

struct MatchState<K> {
    selected: Option<(K, SlotGroup)>,
    active: bool,
}

/// Slot controller selecting zero or one case from one typed key family.
#[derive(Clone)]
pub struct MatchGroup<K> {
    inner: Rc<RefCell<MatchState<K>>>,
}

impl<K> Default for MatchGroup<K>
where
    K: Clone + Eq + Hash + 'static,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K> MatchGroup<K>
where
    K: Clone + Eq + Hash + 'static,
{
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(MatchState {
                selected: None,
                active: false,
            })),
        }
    }

    /// Enters this independently stored controller without consuming a parent slot.
    /// A pass may select zero or one case; selecting more than one panics.
    pub fn enter<R>(&self, body: impl FnOnce(&mut MatchGroupSession<K>) -> R) -> R {
        body(&mut self.open())
    }

    /// Starts a pass for one selected branch.
    pub fn open(&self) -> MatchGroupSession<K> {
        let mut state = self.inner.borrow_mut();
        if state.active {
            panic!("okinawa_slots.match_group.contract: match group reentered");
        }
        state.active = true;
        MatchGroupSession {
            group: self.clone(),
            case_selected: false,
        }
    }
}

impl<K> PartialEq for MatchGroup<K> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<K> Eq for MatchGroup<K> {}

pub struct MatchGroupSession<K> {
    group: MatchGroup<K>,
    case_selected: bool,
}

impl<K> MatchGroupSession<K>
where
    K: Clone + Eq + Hash + 'static,
{
    /// Selects and enters one keyed case for this match occurrence.
    pub fn case<R>(&mut self, key: K, body: impl FnOnce(&mut SlotGroupSession) -> R) -> R {
        body(&mut self.open_case(key))
    }

    pub fn open_case(&mut self, key: K) -> SlotGroupSession {
        if self.case_selected {
            panic!("okinawa_slots.match_group.contract: case selected twice");
        }

        self.case_selected = true;

        let child = {
            let mut state = self.group.inner.borrow_mut();

            match &state.selected {
                Some((old, group)) if old == &key => group.clone(),
                _ => {
                    let group = SlotGroup::new();

                    state.selected = Some((key, group.clone()));

                    group
                }
            }
        };

        child.open()
    }
}

impl<K> Drop for MatchGroupSession<K> {
    fn drop(&mut self) {
        let mut state = self.group.inner.borrow_mut();
        state.active = false;
        if !std::thread::panicking() && !self.case_selected {
            state.selected = None;
        }
    }
}
