//! "I feel stuck": where the seed's logic says progress is waiting, given what every slot has checked.
//!
//! This is spoiler data, used on purpose and only after the player confirms it. Unlike the rest of the index it
//! returns a handful of placements (never more than `max_items`), and it gives a location's id only when the
//! player has already hinted it. Everything else is "which game to play" and "which item to hint for".
//!
//! Idea: a sphere is a set of locations that become reachable together, so once every progression item in the
//! earlier spheres has been collected, all of the next sphere that holds progression is reachable now. The earliest
//! sphere with an unchecked progression location is therefore what stands between the players and the rest.

use crate::placements::PlacementIndex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct GameNeed {
    pub slot: u32,
    /// How many of the open progression checks are in this slot's game.
    pub checks: u32,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ItemNeed {
    /// The slot whose game holds the item.
    pub finder: u32,
    /// The slot the item belongs to.
    pub receiver: u32,
    pub item_id: i64,
    /// Already hinted, so the player knows where it is.
    pub hinted: bool,
    /// Only given when `hinted` is true.
    pub location_id: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Advice {
    /// "ok", "done" (no progression left to find) or "unavailable" (the seed data has no spheres).
    pub status: &'static str,
    /// The sphere the players are in, counting from 1.
    pub sphere: u32,
    pub total_spheres: u32,
    /// Unchecked progression locations in that sphere, all reachable now.
    pub open_checks: u32,
    pub games: Vec<GameNeed>,
    pub items: Vec<ItemNeed>,
}

fn bare(status: &'static str, total: usize) -> Advice {
    Advice { status, sphere: 0, total_spheres: total as u32, open_checks: 0, games: Vec::new(), items: Vec::new() }
}

impl PlacementIndex {
    /// `checked` and `hinted` hold what is known per slot. A slot that is missing from `checked` is treated as
    /// unknown and its locations are left out, rather than advising checks that may already be done.
    pub fn stuck_advice(&self, checked: &HashMap<u32, HashSet<i64>>, hinted: &HashMap<u32, HashSet<i64>>, max_items: usize) -> Advice {
        let spheres = self.spheres();
        if spheres.is_empty() {
            return bare("unavailable", 0);
        }
        for (k, sphere) in spheres.iter().enumerate() {
            let open: Vec<_> = sphere
                .iter()
                .filter(|(slot, loc)| checked.get(slot).is_some_and(|c| !c.contains(loc)))
                .filter_map(|(slot, loc)| self.at(*slot, *loc))
                .filter(|p| p.flags & 1 != 0)
                .collect();
            if open.is_empty() {
                continue;
            }
            let mut per_game: HashMap<u32, u32> = HashMap::new();
            for p in &open {
                *per_game.entry(p.finding_slot).or_default() += 1;
            }
            let mut games: Vec<GameNeed> = per_game.into_iter().map(|(slot, checks)| GameNeed { slot, checks }).collect();
            games.sort_by_key(|g| (std::cmp::Reverse(g.checks), g.slot));

            let is_hinted = |slot: u32, loc: i64| hinted.get(&slot).is_some_and(|h| h.contains(&loc));
            let mut items: Vec<ItemNeed> = Vec::new();
            let mut seen: HashSet<(u32, i64)> = HashSet::new();
            let mut ordered = open.clone();
            // not yet hinted first: those are the ones a hint helps with
            ordered.sort_by_key(|p| (is_hinted(p.finding_slot, p.location_id), p.finding_slot, p.location_id));
            for p in ordered {
                if items.len() >= max_items {
                    break;
                }
                if !seen.insert((p.receiving_slot, p.item_id)) {
                    continue;
                }
                let hinted = is_hinted(p.finding_slot, p.location_id);
                items.push(ItemNeed { finder: p.finding_slot, receiver: p.receiving_slot, item_id: p.item_id, hinted, location_id: hinted.then_some(p.location_id) });
            }
            return Advice { status: "ok", sphere: k as u32 + 1, total_spheres: spheres.len() as u32, open_checks: open.len() as u32, games, items };
        }
        bare("done", spheres.len())
    }
}

#[cfg(test)]
mod tests {
    use crate::placements::{Placement, PlacementIndex};
    use std::collections::{HashMap, HashSet};

    fn p(finding_slot: u32, location_id: i64, receiving_slot: u32, item_id: i64, flags: u32) -> Placement {
        Placement { finding_slot, location_id, receiving_slot, item_id, flags }
    }

    /// Sphere 1: slot 1 has locs 10 (progression item 100 for slot 2) and 11 (junk); slot 2 has loc 20 (progression 200 for slot 1).
    /// Sphere 2: slot 1 loc 12 (progression 101 for slot 2), slot 2 loc 21 (junk). Sphere 3: slot 2 loc 22 (progression 201 for slot 1).
    fn index() -> PlacementIndex {
        PlacementIndex::from_placements(
            "seed",
            vec![p(1, 10, 2, 100, 1), p(1, 11, 1, 300, 0), p(2, 20, 1, 200, 1), p(1, 12, 2, 101, 1), p(2, 21, 2, 301, 0), p(2, 22, 1, 201, 1)],
        )
        .with_spheres(vec![vec![(1, 10), (1, 11), (2, 20)], vec![(1, 12), (2, 21)], vec![(2, 22)]])
    }

    fn known(c: &[(u32, &[i64])]) -> HashMap<u32, HashSet<i64>> {
        c.iter().map(|(s, ids)| (*s, ids.iter().copied().collect())).collect()
    }

    #[test]
    fn starts_in_the_first_sphere_and_names_the_games_and_items() {
        let a = index().stuck_advice(&known(&[(1, &[]), (2, &[])]), &HashMap::new(), 8);
        assert_eq!((a.status, a.sphere, a.total_spheres, a.open_checks), ("ok", 1, 3, 2));
        assert_eq!(a.games.iter().map(|g| (g.slot, g.checks)).collect::<Vec<_>>(), vec![(1, 1), (2, 1)]);
        let items: Vec<_> = a.items.iter().map(|i| (i.receiver, i.item_id)).collect();
        assert_eq!(items, vec![(2, 100), (1, 200)]);
        assert!(a.items.iter().all(|i| i.location_id.is_none() && !i.hinted));
    }

    #[test]
    fn junk_left_behind_does_not_count_and_the_next_sphere_takes_over() {
        // sphere 1's progression is done; its junk (loc 11) is not; the frontier moves to sphere 2
        let a = index().stuck_advice(&known(&[(1, &[10]), (2, &[20])]), &HashMap::new(), 8);
        assert_eq!((a.sphere, a.open_checks), (2, 1));
        assert_eq!(a.games, vec![super::GameNeed { slot: 1, checks: 1 }]);
        assert_eq!((a.items[0].receiver, a.items[0].item_id), (2, 101));
    }

    #[test]
    fn says_done_when_no_progression_is_left_and_unavailable_without_spheres() {
        let all = known(&[(1, &[10, 11, 12]), (2, &[20, 21, 22])]);
        assert_eq!(index().stuck_advice(&all, &HashMap::new(), 8).status, "done");
        let bare = PlacementIndex::from_placements("s", vec![p(1, 10, 2, 100, 1)]);
        assert_eq!(bare.stuck_advice(&all, &HashMap::new(), 8).status, "unavailable");
    }

    #[test]
    fn hinted_items_reveal_their_location_and_sort_last() {
        let a = index().stuck_advice(&known(&[(1, &[]), (2, &[])]), &known(&[(1, &[10])]), 8);
        assert_eq!(a.items.len(), 2);
        assert!(!a.items[0].hinted && a.items[0].location_id.is_none());
        assert!(a.items[1].hinted && a.items[1].location_id == Some(10));
    }

    #[test]
    fn a_slot_we_know_nothing_about_is_left_out_instead_of_guessed() {
        let a = index().stuck_advice(&known(&[(1, &[10])]), &HashMap::new(), 8);
        // slot 2 is unknown, so its sphere-1 check (loc 20) is not advised; slot 1's sphere-2 check is
        assert_eq!((a.sphere, a.open_checks), (2, 1));
    }

    #[test]
    fn never_returns_more_items_than_asked() {
        let a = index().stuck_advice(&known(&[(1, &[]), (2, &[])]), &HashMap::new(), 1);
        assert_eq!(a.items.len(), 1);
    }
}
