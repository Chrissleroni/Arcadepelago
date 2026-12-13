//! The placement index: for every item, which slot's location holds it.
//! This is spoiler data. It lives only in WASM memory, and the exported API never hands
//! lists of placements to JavaScript.

use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub finding_slot: u32,
    pub location_id: i64,
    pub receiving_slot: u32,
    pub item_id: i64,
    pub flags: u32,
}

#[derive(Debug, Default, Clone)]
pub struct PlacementIndex {
    seed_name: String,
    by_item: HashMap<(u32, i64), Vec<Placement>>,
    by_receiver: HashMap<u32, Vec<Placement>>,
    by_location: HashMap<(u32, i64), Placement>,
    /// Logic spheres, earliest first: which locations (finding slot, location id) open up together.
    spheres: Vec<Vec<(u32, i64)>>,
    count: usize,
}

impl PlacementIndex {
    pub fn from_placements(seed_name: &str, placements: Vec<Placement>) -> Self {
        let mut index = PlacementIndex { seed_name: seed_name.to_string(), count: placements.len(), ..Default::default() };
        for p in placements {
            index.by_location.insert((p.finding_slot, p.location_id), p);
            index.by_item.entry((p.receiving_slot, p.item_id)).or_default().push(p);
            index.by_receiver.entry(p.receiving_slot).or_default().push(p);
        }
        index
    }

    /// Adds the logic spheres (kept separate because the spoiler-log fallback has a thinner version of them).
    pub fn with_spheres(mut self, spheres: Vec<Vec<(u32, i64)>>) -> Self {
        self.spheres = spheres;
        self
    }

    pub(crate) fn spheres(&self) -> &[Vec<(u32, i64)>] {
        &self.spheres
    }

    pub(crate) fn at(&self, finding_slot: u32, location_id: i64) -> Option<&Placement> {
        self.by_location.get(&(finding_slot, location_id))
    }

    pub fn seed_name(&self) -> &str {
        &self.seed_name
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Item ids that `receiving_slot` will receive, sorted and unique. Ids only, no locations.
    pub fn item_ids_for(&self, receiving_slot: u32) -> Vec<i64> {
        let set: BTreeSet<i64> = self.by_receiver.get(&receiving_slot).map(|v| v.iter().map(|p| p.item_id).collect()).unwrap_or_default();
        set.into_iter().collect()
    }

    /// Every copy of one item for one receiver.
    pub(crate) fn copies(&self, receiving_slot: u32, item_id: i64) -> &[Placement] {
        self.by_item.get(&(receiving_slot, item_id)).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Every placement that sends a progression item to `receiving_slot`.
    pub(crate) fn progression_for(&self, receiving_slot: u32) -> Vec<Placement> {
        self.by_receiver.get(&receiving_slot).map(|v| v.iter().filter(|p| p.flags & 1 != 0).copied().collect()).unwrap_or_default()
    }

    /// Slots that appear as a receiver.
    pub fn receivers(&self) -> Vec<u32> {
        let mut r: Vec<u32> = self.by_receiver.keys().copied().collect();
        r.sort();
        r
    }
}

#[cfg(test)]
pub(crate) fn test_index() -> PlacementIndex {
    // slot 1 world: loc 10 holds item 100 for slot 2 (progression), loc 11 holds item 101 for slot 1
    // slot 2 world: loc 20 holds item 100 for slot 2 (a second copy, junk flags), loc 21 holds item 102 for slot 1 (progression)
    let p = |finding_slot, location_id, receiving_slot, item_id, flags| Placement { finding_slot, location_id, receiving_slot, item_id, flags };
    PlacementIndex::from_placements(
        "seed",
        vec![p(1, 10, 2, 100, 1), p(1, 11, 1, 101, 0), p(2, 20, 2, 100, 0), p(2, 21, 1, 102, 1)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_by_item_and_receiver() {
        let i = test_index();
        assert_eq!(i.count(), 4);
        assert_eq!(i.copies(2, 100).len(), 2);
        assert_eq!(i.copies(1, 100).len(), 0);
        assert_eq!(i.item_ids_for(1), vec![101, 102]);
        assert_eq!(i.progression_for(1).len(), 1);
        assert_eq!(i.receivers(), vec![1, 2]);
    }
}
