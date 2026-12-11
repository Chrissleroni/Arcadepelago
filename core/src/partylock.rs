//! PartyLock dashboard state: which games are open, grouped by owner.
//!
//! Reads the PartyLock slot's `slot_data` (written by the apworld) and the unlock items it receives.
//! `slot_data` never holds key locations, so nothing here is a spoiler.
//!
//! slot_data shape (version 1):
//! ```json
//! { "version": 1, "unlock_id_base": 7340000,
//!   "owners": {"Alex": [1, 2, 3], "Sam": [4, 5, 6]},
//!   "starting_slots": [1, 4], "locked_slots": [2, 3, 5, 6],
//!   "weights": {"1": 25, "2": 91}, "copies": 2, "owner_pace": {"Alex": 2, "Sam": 1} }
//! ```
//! Receiving item id `unlock_id_base + N` opens slot N. Any copy opens it; later copies change nothing.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Deserialize)]
struct SlotData {
    #[serde(default)]
    version: u32,
    unlock_id_base: i64,
    owners: BTreeMap<String, Vec<u32>>,
    #[serde(default)]
    starting_slots: Vec<u32>,
    #[serde(default)]
    locked_slots: Vec<u32>,
    #[serde(default)]
    weights: HashMap<String, u64>,
    #[serde(default)]
    copies: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SlotView {
    pub slot: u32,
    pub open: bool,
    pub weight: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OwnerView {
    pub owner: String,
    pub slots: Vec<SlotView>,
    pub open_count: usize,
    pub total_count: usize,
    pub open_weight: u64,
    pub total_weight: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PartyView {
    pub owners: Vec<OwnerView>,
    pub copies: u32,
    pub all_open: bool,
}

#[derive(Debug, Clone)]
pub struct PartyState {
    data: SlotData,
    open: BTreeSet<u32>,
}

impl PartyState {
    pub fn from_slot_data(json: &str) -> Result<Self, String> {
        let data: SlotData = serde_json::from_str(json).map_err(|e| format!("not PartyLock slot data: {e}"))?;
        if data.version != 1 {
            return Err(format!("unsupported PartyLock slot data version {}", data.version));
        }
        let open = data.starting_slots.iter().copied().collect();
        Ok(PartyState { data, open })
    }

    /// Feed received item ids. Returns the slots that newly opened, in the order they arrived.
    pub fn apply_received(&mut self, item_ids: &[i64]) -> Vec<u32> {
        let mut newly = Vec::new();
        for id in item_ids {
            let n = id - self.data.unlock_id_base;
            if n <= 0 || n > u32::MAX as i64 {
                continue;
            }
            let slot = n as u32;
            if self.data.locked_slots.contains(&slot) && self.open.insert(slot) {
                newly.push(slot);
            }
        }
        newly
    }

    pub fn is_open(&self, slot: u32) -> bool {
        self.open.contains(&slot)
    }

    pub fn view(&self) -> PartyView {
        let owners: Vec<OwnerView> = self
            .data
            .owners
            .iter()
            .map(|(owner, slots)| {
                let views: Vec<SlotView> = slots
                    .iter()
                    .map(|s| SlotView { slot: *s, open: self.open.contains(s), weight: self.data.weights.get(&s.to_string()).copied().unwrap_or(0) })
                    .collect();
                OwnerView {
                    owner: owner.clone(),
                    open_count: views.iter().filter(|v| v.open).count(),
                    total_count: views.len(),
                    open_weight: views.iter().filter(|v| v.open).map(|v| v.weight).sum(),
                    total_weight: views.iter().map(|v| v.weight).sum(),
                    slots: views,
                }
            })
            .collect();
        let all_open = self.data.locked_slots.iter().all(|s| self.open.contains(s));
        PartyView { owners, copies: self.data.copies.max(1), all_open }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: i64 = 7_340_000;

    fn state() -> PartyState {
        PartyState::from_slot_data(
            r#"{"version":1,"unlock_id_base":7340000,
                "owners":{"Alex":[1,2,3],"Sam":[4,5,6]},
                "starting_slots":[1,4],"locked_slots":[2,3,5,6],
                "weights":{"1":25,"2":91,"3":100,"4":6,"5":10,"6":12},"copies":2}"#,
        )
        .unwrap()
    }

    #[test]
    fn starting_slots_are_open_and_others_locked() {
        let s = state();
        assert!(s.is_open(1) && s.is_open(4));
        assert!(!s.is_open(2));
        let v = s.view();
        assert_eq!(v.owners[0].owner, "Alex");
        assert_eq!((v.owners[0].open_count, v.owners[0].total_count), (1, 3));
        assert_eq!(v.owners[1].open_weight, 6);
        assert_eq!(v.owners[0].total_weight, 216);
        assert!(!v.all_open);
    }

    #[test]
    fn first_copy_opens_and_duplicates_change_nothing() {
        let mut s = state();
        assert_eq!(s.apply_received(&[BASE + 2]), vec![2]);
        assert_eq!(s.apply_received(&[BASE + 2, BASE + 2]), Vec::<u32>::new());
        assert!(s.is_open(2));
    }

    #[test]
    fn unrelated_and_starting_items_are_ignored() {
        let mut s = state();
        assert_eq!(s.apply_received(&[5, 0, -3, BASE, BASE + 1, BASE + 99]), Vec::<u32>::new());
        assert_eq!(s.view().owners[0].open_count, 1);
    }

    #[test]
    fn all_open_once_every_locked_slot_arrives() {
        let mut s = state();
        s.apply_received(&[BASE + 2, BASE + 3, BASE + 5]);
        assert!(!s.view().all_open);
        s.apply_received(&[BASE + 6]);
        assert!(s.view().all_open);
    }

    #[test]
    fn rejects_other_versions_and_garbage() {
        assert!(PartyState::from_slot_data("{}").is_err());
        assert!(PartyState::from_slot_data(r#"{"version":2,"unlock_id_base":1,"owners":{}}"#).is_err());
    }
}
