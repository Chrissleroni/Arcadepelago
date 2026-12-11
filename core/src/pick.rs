//! Candidate pools and target picking. Sans-IO, in three steps:
//!
//! 1. `plan` says which slots' status TypeScript must fetch.
//! 2. TypeScript feeds the status back (`set_slot_status`, `mark_unverified`, `set_scout_results`).
//! 3. `pick` chooses one target at random with a seeded generator.
//!
//! A location is a candidate only if it is unchecked in its slot and no existing hint already
//! points at it (a hint on a found location is still created by the server, so filter first).

use crate::hints::{HintRequest, LockedTarget, PickPlan, PickResult, ScoutPlan, Tier};
use crate::placements::{Placement, PlacementIndex};
use crate::protocol::{FLAG_PROGRESSION, NetworkItem};
use crate::rng::Rng;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Default, Clone)]
pub struct SlotStatus {
    pub checked: HashSet<i64>,
    /// Locations not yet checked, if known (the `Connected` packet lists them).
    pub missing: Option<HashSet<i64>>,
    pub hinted: HashSet<i64>,
}

#[derive(Debug, Default, Clone)]
pub struct PickContext {
    connected_slot: u32,
    statuses: HashMap<u32, SlotStatus>,
    unverified: HashSet<u32>,
    scouted: Vec<NetworkItem>,
    names: HashMap<u32, String>,
}

impl PickContext {
    pub fn new(connected_slot: u32) -> Self {
        PickContext { connected_slot, ..Default::default() }
    }

    pub fn set_name(&mut self, slot: u32, name: &str) {
        self.names.insert(slot, name.to_string());
    }

    pub fn set_slot_status(&mut self, slot: u32, checked: Vec<i64>, missing: Option<Vec<i64>>, hinted: Vec<i64>) {
        self.unverified.remove(&slot);
        self.statuses.insert(
            slot,
            SlotStatus { checked: checked.into_iter().collect(), missing: missing.map(|m| m.into_iter().collect()), hinted: hinted.into_iter().collect() },
        );
    }

    /// A probe of this slot failed (password, timeout). Its copies stay in the pool, unchecked.
    pub fn mark_unverified(&mut self, slot: u32) {
        self.unverified.insert(slot);
        self.statuses.remove(&slot);
    }

    pub fn set_scout_results(&mut self, items: Vec<NetworkItem>) {
        self.scouted = items;
    }

    fn name(&self, slot: u32) -> String {
        self.names.get(&slot).cloned().unwrap_or_else(|| format!("slot {slot}"))
    }

    /// Unchecked, unhinted locations of a slot, sorted. `None` if its status is unknown.
    fn open_locations(&self, slot: u32) -> Option<Vec<i64>> {
        let s = self.statuses.get(&slot)?;
        let base: Vec<i64> = s.missing.as_ref()?.iter().copied().collect();
        let mut out: Vec<i64> = base.into_iter().filter(|l| !s.checked.contains(l) && !s.hinted.contains(l)).collect();
        out.sort();
        Some(out)
    }

    /// True if this placement can still be hinted. Unknown or unverified slots stay in the pool.
    fn still_open(&self, p: &Placement) -> bool {
        match self.statuses.get(&p.finding_slot) {
            Some(s) => !s.checked.contains(&p.location_id) && !s.hinted.contains(&p.location_id),
            None => true,
        }
    }

    fn needed_slots(&self, req: &HintRequest, index: Option<&PlacementIndex>) -> BTreeSet<u32> {
        let mut set = BTreeSet::new();
        match (req, index) {
            (HintRequest::Random { slot }, _) | (HintRequest::SelectedLocation { slot, .. }, _) | (HintRequest::RandomProgression { slot }, None) => {
                set.insert(*slot);
            }
            (HintRequest::RandomProgression { slot }, Some(idx)) => {
                set.extend(idx.progression_for(*slot).iter().map(|p| p.finding_slot));
            }
            (HintRequest::SelectedItem { receiving_slot, item_id }, Some(idx)) => {
                set.extend(idx.copies(*receiving_slot, *item_id).iter().map(|p| p.finding_slot));
            }
            (HintRequest::SelectedItem { .. }, None) => {}
        }
        set
    }

    pub fn plan(&self, req: &HintRequest, index: Option<&PlacementIndex>) -> PickPlan {
        let needed = self.needed_slots(req, index);
        PickPlan {
            use_connected: needed.contains(&self.connected_slot),
            probe_slots: needed.into_iter().filter(|s| *s != self.connected_slot).collect(),
            needs_scout: matches!((req, index), (HintRequest::RandomProgression { .. }, None)),
        }
    }

    /// Room-only random progression: which locations to scout silently. Needs the slot's status first.
    pub fn scout_plan(&self, req: &HintRequest) -> Option<ScoutPlan> {
        let HintRequest::RandomProgression { slot } = req else { return None };
        let ids = self.open_locations(*slot)?;
        Some(ScoutPlan { slot: *slot, location_ids: ids })
    }

    pub fn pick(&self, req: &HintRequest, index: Option<&PlacementIndex>, seed: u64) -> PickResult {
        let mut rng = Rng::new(seed);
        let none = |reason: String| PickResult::NoCandidates { reason };
        match req {
            HintRequest::Random { slot } => {
                let Some(pool) = self.open_locations(*slot) else { return none(format!("No data for {} yet.", self.name(*slot))) };
                match rng.pick(&pool) {
                    Some(loc) => locked(Tier::Random, *slot, *loc, None),
                    None => none(format!("Every location in {}'s world has been found or hinted.", self.name(*slot))),
                }
            }
            HintRequest::RandomProgression { slot } => match index {
                Some(idx) => {
                    let mut pool: Vec<Placement> = idx.progression_for(*slot).into_iter().filter(|p| self.still_open(p)).collect();
                    pool.sort_by_key(|p| (p.finding_slot, p.location_id));
                    match rng.pick(&pool) {
                        Some(p) => locked(Tier::RandomProgression, p.finding_slot, p.location_id, Some(p)),
                        None => none(format!("Every progression item for {} has been found or hinted.", self.name(*slot))),
                    }
                }
                None => {
                    let Some(open) = self.open_locations(*slot) else { return none(format!("No data for {} yet.", self.name(*slot))) };
                    let open: HashSet<i64> = open.into_iter().collect();
                    let mut pool: Vec<&NetworkItem> = self.scouted.iter().filter(|i| i.flags & FLAG_PROGRESSION != 0 && open.contains(&i.location)).collect();
                    pool.sort_by_key(|i| i.location);
                    match rng.pick(&pool) {
                        Some(i) => PickResult::Locked {
                            target: LockedTarget {
                                tier: Tier::RandomProgression,
                                finding_slot: *slot,
                                location_id: i.location,
                                receiving_slot: Some(i.player),
                                item_id: Some(i.item),
                                item_flags: Some(i.flags),
                            },
                        },
                        None => none(format!("Every progression item in {}'s world has been found or hinted.", self.name(*slot))),
                    }
                }
            },
            HintRequest::SelectedLocation { slot, location_id } => {
                let Some(pool) = self.open_locations(*slot) else { return none(format!("No data for {} yet.", self.name(*slot))) };
                if pool.contains(location_id) {
                    locked(Tier::Selected, *slot, *location_id, None)
                } else {
                    none("That check was already found or hinted.".into())
                }
            }
            HintRequest::SelectedItem { receiving_slot, item_id } => {
                let Some(idx) = index else { return none("Item search needs the seed's zip file.".into()) };
                let mut pool: Vec<Placement> = idx.copies(*receiving_slot, *item_id).iter().filter(|p| self.still_open(p)).copied().collect();
                pool.sort_by_key(|p| (p.finding_slot, p.location_id));
                match rng.pick(&pool) {
                    Some(p) => locked(Tier::Selected, p.finding_slot, p.location_id, Some(p)),
                    None => none("Every copy of that item has been found or hinted.".into()),
                }
            }
        }
    }
}

fn locked(tier: Tier, finding_slot: u32, location_id: i64, placement: Option<&Placement>) -> PickResult {
    PickResult::Locked {
        target: LockedTarget {
            tier,
            finding_slot,
            location_id,
            receiving_slot: placement.map(|p| p.receiving_slot),
            item_id: placement.map(|p| p.item_id),
            item_flags: placement.map(|p| p.flags),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placements::test_index;

    fn ctx() -> PickContext {
        let mut c = PickContext::new(1);
        c.set_name(1, "Alex");
        c.set_name(2, "Sam");
        c
    }

    fn target(r: PickResult) -> LockedTarget {
        match r {
            PickResult::Locked { target } => target,
            PickResult::NoCandidates { reason } => panic!("no candidates: {reason}"),
        }
    }

    #[test]
    fn random_picks_an_open_location_and_skips_hinted_and_checked() {
        let mut c = ctx();
        c.set_slot_status(1, vec![10], Some(vec![10, 11, 12, 13]), vec![11, 12]);
        for seed in 0..50 {
            let t = target(c.pick(&HintRequest::Random { slot: 1 }, None, seed));
            assert_eq!(t.location_id, 13);
            assert_eq!(t.finding_slot, 1);
            assert_eq!(t.item_id, None);
        }
    }

    #[test]
    fn random_with_empty_pool_gives_friendly_reason() {
        let mut c = ctx();
        c.set_slot_status(1, vec![], Some(vec![10]), vec![10]);
        match c.pick(&HintRequest::Random { slot: 1 }, None, 1) {
            PickResult::NoCandidates { reason } => assert!(reason.contains("Alex")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn same_seed_same_pick() {
        let mut c = ctx();
        c.set_slot_status(1, vec![], Some((100..140).collect()), vec![]);
        let a = c.pick(&HintRequest::Random { slot: 1 }, None, 99);
        let b = c.pick(&HintRequest::Random { slot: 1 }, None, 99);
        assert_eq!(a, b);
    }

    #[test]
    fn plan_for_room_mode_needs_only_the_slot() {
        let c = ctx();
        let p = c.plan(&HintRequest::Random { slot: 2 }, None);
        assert!(!p.use_connected);
        assert_eq!(p.probe_slots, vec![2]);
        assert!(!p.needs_scout);
        let p = c.plan(&HintRequest::RandomProgression { slot: 1 }, None);
        assert!(p.use_connected && p.probe_slots.is_empty() && p.needs_scout);
    }

    #[test]
    fn room_mode_random_progression_uses_scouted_flags() {
        let mut c = ctx();
        c.set_slot_status(1, vec![], Some(vec![10, 11, 12]), vec![12]);
        let plan = c.scout_plan(&HintRequest::RandomProgression { slot: 1 }).unwrap();
        assert_eq!(plan.location_ids, vec![10, 11]);
        c.set_scout_results(vec![
            NetworkItem { item: 5, location: 10, player: 2, flags: 0 },
            NetworkItem { item: 6, location: 11, player: 2, flags: 1 },
            NetworkItem { item: 7, location: 12, player: 1, flags: 1 },
        ]);
        let t = target(c.pick(&HintRequest::RandomProgression { slot: 1 }, None, 3));
        assert_eq!((t.location_id, t.item_id, t.receiving_slot), (11, Some(6), Some(2)));
    }

    #[test]
    fn selected_location_must_still_be_open() {
        let mut c = ctx();
        c.set_slot_status(1, vec![11], Some(vec![10, 11]), vec![]);
        assert!(matches!(c.pick(&HintRequest::SelectedLocation { slot: 1, location_id: 10 }, None, 1), PickResult::Locked { .. }));
        assert!(matches!(c.pick(&HintRequest::SelectedLocation { slot: 1, location_id: 11 }, None, 1), PickResult::NoCandidates { .. }));
    }

    #[test]
    fn zip_mode_selected_item_picks_an_unfound_copy() {
        let idx = test_index();
        let mut c = ctx();
        let req = HintRequest::SelectedItem { receiving_slot: 2, item_id: 100 };
        let plan = c.plan(&req, Some(&idx));
        assert!(plan.use_connected);
        assert_eq!(plan.probe_slots, vec![2]);
        // Copy in slot 1 (loc 10) is found; the copy in slot 2 (loc 20) is open.
        c.set_slot_status(1, vec![10], None, vec![]);
        c.set_slot_status(2, vec![], None, vec![]);
        for seed in 0..20 {
            let t = target(c.pick(&req, Some(&idx), seed));
            assert_eq!((t.finding_slot, t.location_id, t.receiving_slot, t.item_id), (2, 20, Some(2), Some(100)));
        }
        // Hint the other copy too: nothing left.
        c.set_slot_status(2, vec![], None, vec![20]);
        assert!(matches!(c.pick(&req, Some(&idx), 1), PickResult::NoCandidates { .. }));
    }

    #[test]
    fn unverified_slot_keeps_its_copies_in_the_pool() {
        let idx = test_index();
        let mut c = ctx();
        c.set_slot_status(2, vec![20], None, vec![]);
        c.mark_unverified(1);
        let t = target(c.pick(&HintRequest::SelectedItem { receiving_slot: 2, item_id: 100 }, Some(&idx), 4));
        assert_eq!((t.finding_slot, t.location_id), (1, 10));
    }

    #[test]
    fn zip_mode_random_progression_only_uses_progression_for_that_slot() {
        let idx = test_index();
        let c = ctx();
        // Slot 1 receives progression item 102 from loc 21 in slot 2's world.
        let t = target(c.pick(&HintRequest::RandomProgression { slot: 1 }, Some(&idx), 8));
        assert_eq!((t.finding_slot, t.location_id, t.item_id), (2, 21, Some(102)));
        let plan = c.plan(&HintRequest::RandomProgression { slot: 1 }, Some(&idx));
        assert_eq!(plan.probe_slots, vec![2]);
        assert!(!plan.needs_scout);
    }

    #[test]
    fn selected_item_without_zip_is_refused_politely() {
        let c = ctx();
        match c.pick(&HintRequest::SelectedItem { receiving_slot: 1, item_id: 1 }, None, 1) {
            PickResult::NoCandidates { reason } => assert!(reason.contains("zip")),
            other => panic!("{other:?}"),
        }
    }
}
