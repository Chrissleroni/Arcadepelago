//! Per-socket room state: who is in the room, which locations are checked, which hints exist.
//! Sans-IO: TypeScript hands in raw messages, this returns events describing what changed.

use crate::protocol::{self, Hint, NetworkItem, NetworkPlayer, NetworkSlot, Packet};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DataPackageGame {
    pub game: String,
    pub checksum: String,
    /// The game's data package, re-serialised as JSON so TypeScript can cache it as is.
    pub json: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    RoomInfo { seed_name: String, games: Vec<String>, checksums: HashMap<String, String>, password: bool, version: Value, hint_cost: i64 },
    DataPackage { games: Vec<DataPackageGame> },
    Connected,
    Refused { errors: Vec<String> },
    LocationInfo { items: Vec<NetworkItem> },
    ReceivedItems { index: i64, items: Vec<NetworkItem> },
    CheckedChanged,
    HintsChanged,
    PlayersChanged,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlayerSummary {
    pub slot: u32,
    pub name: String,
    pub alias: String,
    pub game: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Summary {
    pub seed_name: String,
    pub team: u32,
    pub slot: u32,
    pub players: Vec<PlayerSummary>,
    pub hint_points: i64,
    pub checked_count: usize,
    pub missing_count: usize,
    pub hint_count: usize,
    pub connected: bool,
}

#[derive(Debug, Default, Clone)]
pub struct RoomState {
    pub seed_name: String,
    pub team: u32,
    pub slot: u32,
    pub connected: bool,
    pub players: Vec<NetworkPlayer>,
    pub slot_info: BTreeMap<u32, NetworkSlot>,
    pub hint_points: i64,
    pub checked: HashSet<i64>,
    pub missing: HashSet<i64>,
    pub hints: Vec<Hint>,
    pub slot_data: Option<Value>,
}

impl RoomState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one raw socket message. Returns the events it caused, in order.
    pub fn apply(&mut self, raw: &str) -> Result<Vec<Event>, String> {
        let mut events = Vec::new();
        for packet in protocol::parse_message(raw)? {
            self.apply_packet(packet, &mut events);
        }
        Ok(events)
    }

    fn apply_packet(&mut self, packet: Packet, events: &mut Vec<Event>) {
        match packet {
            Packet::RoomInfo(info) => {
                self.seed_name = info.seed_name.clone();
                events.push(Event::RoomInfo {
                    seed_name: info.seed_name,
                    games: info.games,
                    checksums: info.datapackage_checksums,
                    password: info.password,
                    version: info.version,
                    hint_cost: info.hint_cost,
                });
            }
            Packet::DataPackage { data } => {
                let mut games: Vec<DataPackageGame> = data
                    .games
                    .into_iter()
                    .map(|(game, value)| DataPackageGame {
                        checksum: value.get("checksum").and_then(Value::as_str).unwrap_or("").to_string(),
                        json: value.to_string(),
                        game,
                    })
                    .collect();
                games.sort_by(|a, b| a.game.cmp(&b.game));
                events.push(Event::DataPackage { games });
            }
            Packet::Connected(c) => {
                self.connected = true;
                self.team = c.team;
                self.slot = c.slot;
                self.players = c.players;
                self.slot_info = c.slot_info.into_iter().filter_map(|(k, v)| k.parse::<u32>().ok().map(|n| (n, v))).collect();
                self.hint_points = c.hint_points;
                self.checked = c.checked_locations.into_iter().collect();
                self.missing = c.missing_locations.into_iter().collect();
                self.slot_data = c.slot_data;
                events.push(Event::Connected);
            }
            Packet::ConnectionRefused { errors } => events.push(Event::Refused { errors }),
            Packet::RoomUpdate(u) => {
                if let Some(checked) = u.checked_locations {
                    // A partial list of NEW checks: merge, never replace.
                    for id in checked {
                        self.missing.remove(&id);
                        self.checked.insert(id);
                    }
                    events.push(Event::CheckedChanged);
                }
                if let Some(players) = u.players {
                    self.players = players;
                    events.push(Event::PlayersChanged);
                }
                if let Some(points) = u.hint_points {
                    self.hint_points = points;
                }
            }
            Packet::LocationInfo { locations } => events.push(Event::LocationInfo { items: locations }),
            Packet::ReceivedItems { index, items } => events.push(Event::ReceivedItems { index, items }),
            Packet::Retrieved { keys } => {
                let key = protocol::hints_key(self.team, self.slot);
                if let Some(v) = keys.get(&key) {
                    self.set_hints(v, events);
                }
            }
            Packet::SetReply { key, value } => {
                if key == protocol::hints_key(self.team, self.slot) {
                    self.set_hints(&value, events);
                }
            }
            Packet::Unknown => {}
        }
    }

    fn set_hints(&mut self, value: &Value, events: &mut Vec<Event>) {
        if let Ok(hints) = serde_json::from_value::<Vec<Hint>>(value.clone()) {
            self.hints = hints;
            events.push(Event::HintsChanged);
        }
    }

    pub fn is_checked(&self, id: i64) -> bool {
        self.checked.contains(&id)
    }

    /// True if any hint already points at this location in `finding_slot`'s world.
    pub fn is_hinted(&self, finding_slot: u32, location: i64) -> bool {
        self.hints.iter().any(|h| h.finding_player == finding_slot && h.location == location)
    }

    pub fn hinted_locations(&self, finding_slot: u32) -> HashSet<i64> {
        self.hints.iter().filter(|h| h.finding_player == finding_slot).map(|h| h.location).collect()
    }

    pub fn game_of(&self, slot: u32) -> Option<&str> {
        self.slot_info.get(&slot).map(|s| s.game.as_str())
    }

    pub fn summary(&self) -> Summary {
        let players = self
            .slot_info
            .iter()
            .filter(|(_, s)| s.slot_type == 1)
            .map(|(slot, s)| {
                let alias = self.players.iter().find(|p| p.slot == *slot).map(|p| p.display_name().to_string()).unwrap_or_default();
                PlayerSummary { slot: *slot, name: s.name.clone(), alias: if alias.is_empty() { s.name.clone() } else { alias }, game: s.game.clone() }
            })
            .collect();
        Summary {
            seed_name: self.seed_name.clone(),
            team: self.team,
            slot: self.slot,
            players,
            hint_points: self.hint_points,
            checked_count: self.checked.len(),
            missing_count: self.missing.len(),
            hint_count: self.hints.len(),
            connected: self.connected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONNECTED: &str = r#"[{"cmd":"Connected","team":0,"slot":1,
        "players":[{"team":0,"slot":1,"alias":"Al","name":"Alex"},{"team":0,"slot":2,"alias":"Sam","name":"Sam"}],
        "missing_locations":[10,11,12],"checked_locations":[9],
        "slot_info":{"1":{"name":"Alex","game":"G","type":1,"group_members":[]},
                     "2":{"name":"Sam","game":"H","type":1,"group_members":[]},
                     "3":{"name":"Links","game":"Item Link","type":2,"group_members":[1,2]}},
        "hint_points":4}]"#;

    fn connected() -> RoomState {
        let mut r = RoomState::new();
        let ev = r.apply(CONNECTED).unwrap();
        assert_eq!(ev, vec![Event::Connected]);
        r
    }

    #[test]
    fn connected_fills_state() {
        let r = connected();
        assert_eq!(r.slot, 1);
        assert_eq!(r.missing.len(), 3);
        assert!(r.is_checked(9));
        assert_eq!(r.game_of(2), Some("H"));
    }

    #[test]
    fn summary_lists_only_player_slots_with_aliases() {
        let s = connected().summary();
        assert_eq!(s.players.len(), 2);
        assert_eq!(s.players[0].alias, "Al");
        assert_eq!(s.players[1].alias, "Sam");
        assert_eq!(s.checked_count, 1);
        assert_eq!(s.missing_count, 3);
    }

    #[test]
    fn room_update_merges_partial_checks() {
        let mut r = connected();
        r.apply(r#"[{"cmd":"RoomUpdate","checked_locations":[10]}]"#).unwrap();
        r.apply(r#"[{"cmd":"RoomUpdate","checked_locations":[11]}]"#).unwrap();
        assert!(r.is_checked(9) && r.is_checked(10) && r.is_checked(11));
        assert!(!r.missing.contains(&10) && r.missing.contains(&12));
        assert_eq!(r.checked.len(), 3);
    }

    #[test]
    fn hints_come_from_retrieved_and_set_reply() {
        let mut r = connected();
        let hint = r#"{"receiving_player":2,"finding_player":1,"location":10,"item":55,"found":false,"entrance":"","item_flags":1,"status":0}"#;
        let ev = r.apply(&format!(r#"[{{"cmd":"Retrieved","keys":{{"_read_hints_0_1":[{hint}]}}}}]"#)).unwrap();
        assert_eq!(ev, vec![Event::HintsChanged]);
        assert!(r.is_hinted(1, 10));
        assert!(!r.is_hinted(2, 10));
        assert_eq!(r.hinted_locations(1).len(), 1);
        r.apply(r#"[{"cmd":"SetReply","key":"_read_hints_0_1","value":[]}]"#).unwrap();
        assert!(!r.is_hinted(1, 10));
        // Other slots' keys are ignored.
        r.apply(&format!(r#"[{{"cmd":"SetReply","key":"_read_hints_0_2","value":[{hint}]}}]"#)).unwrap();
        assert!(r.hints.is_empty());
    }

    #[test]
    fn data_package_event_carries_raw_json_per_game() {
        let mut r = RoomState::new();
        let ev = r
            .apply(r#"[{"cmd":"DataPackage","data":{"games":{"G":{"checksum":"c1","item_name_to_id":{},"location_name_to_id":{}}}}}]"#)
            .unwrap();
        match &ev[0] {
            Event::DataPackage { games } => {
                assert_eq!(games[0].game, "G");
                assert_eq!(games[0].checksum, "c1");
                assert!(games[0].json.contains("item_name_to_id"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn refused_and_location_info_events() {
        let mut r = RoomState::new();
        let ev = r.apply(r#"[{"cmd":"ConnectionRefused","errors":["InvalidPassword"]}]"#).unwrap();
        assert_eq!(ev, vec![Event::Refused { errors: vec!["InvalidPassword".into()] }]);
        let ev = r.apply(r#"[{"cmd":"LocationInfo","locations":[{"item":1,"location":2,"player":3,"flags":1}]}]"#).unwrap();
        match &ev[0] {
            Event::LocationInfo { items } => assert_eq!(items[0].player, 3),
            other => panic!("unexpected {other:?}"),
        }
    }
}
