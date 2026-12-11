//! The shared target model. Every hint, however it is chosen, ends as one location in one
//! slot's world: `(finding_slot, location_id)`. It is picked and locked BEFORE the minigame.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Random,
    RandomProgression,
    Selected,
}

impl Tier {
    /// 0, 1, 2: the number minigame engines take as their difficulty.
    pub fn index(self) -> u8 {
        match self {
            Tier::Random => 0,
            Tier::RandomProgression => 1,
            Tier::Selected => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HintRequest {
    Random { slot: u32 },
    RandomProgression { slot: u32 },
    /// Room-only mode: the player picked a location in this slot's world.
    SelectedLocation { slot: u32, location_id: i64 },
    /// Zip mode: the player picked an item that `receiving_slot` needs.
    SelectedItem { receiving_slot: u32, item_id: i64 },
}

impl HintRequest {
    pub fn tier(&self) -> Tier {
        match self {
            HintRequest::Random { .. } => Tier::Random,
            HintRequest::RandomProgression { .. } => Tier::RandomProgression,
            HintRequest::SelectedLocation { .. } | HintRequest::SelectedItem { .. } => Tier::Selected,
        }
    }
}

/// Fixed before the run. The UI must not show `receiving_slot`, `item_id` or `item_flags` until the win.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LockedTarget {
    pub tier: Tier,
    /// Whose world the location is in.
    pub finding_slot: u32,
    pub location_id: i64,
    pub receiving_slot: Option<u32>,
    pub item_id: Option<i64>,
    pub item_flags: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HintOutcome {
    Synced { target: LockedTarget },
    LocalOnly { target: LockedTarget, reason: String },
    AlreadyFound { target: LockedTarget },
    NoCandidates { reason: String },
}

/// What TypeScript must fetch before a pick: the status (checked, missing, hinted) of some slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickPlan {
    /// True if the connected slot's status is needed (taken from its `RoomState`).
    pub use_connected: bool,
    /// Other slots whose status is needed (fetched with a probe connection).
    pub probe_slots: Vec<u32>,
    /// True if a silent scout of the slot's open locations is needed next (room-only random progression).
    pub needs_scout: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoutPlan {
    pub slot: u32,
    pub location_ids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PickResult {
    Locked { target: LockedTarget },
    NoCandidates { reason: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_round_trip_through_json() {
        let r = HintRequest::SelectedItem { receiving_slot: 2, item_id: 16871244003 };
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.contains("\"kind\":\"selected_item\""));
        assert_eq!(serde_json::from_str::<HintRequest>(&json).unwrap(), r);
        assert_eq!(r.tier(), Tier::Selected);
        assert_eq!(Tier::RandomProgression.index(), 1);
    }
}
