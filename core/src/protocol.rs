//! Archipelago network protocol: packet types, parsing and packet builders.
//! Every message on the socket is a JSON array of packets, each with a `cmd` field.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Item flag bits.
pub const FLAG_PROGRESSION: u32 = 0b001;
pub const FLAG_USEFUL: u32 = 0b010;
pub const FLAG_TRAP: u32 = 0b100;

/// Most location ids to put in one `LocationScouts` packet.
pub const SCOUT_BATCH: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NetworkItem {
    pub item: i64,
    pub location: i64,
    /// In `LocationInfo` this is the slot that RECEIVES the item.
    pub player: u32,
    #[serde(default)]
    pub flags: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NetworkPlayer {
    #[serde(default)]
    pub team: u32,
    pub slot: u32,
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub name: String,
}

impl NetworkPlayer {
    pub fn display_name(&self) -> &str {
        if self.alias.is_empty() { &self.name } else { &self.alias }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NetworkSlot {
    pub name: String,
    #[serde(default)]
    pub game: String,
    /// 0 spectator, 1 player, 2 group.
    #[serde(rename = "type", default)]
    pub slot_type: u32,
    #[serde(default)]
    pub group_members: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hint {
    pub receiving_player: u32,
    pub finding_player: u32,
    pub location: i64,
    pub item: i64,
    #[serde(default)]
    pub found: bool,
    #[serde(default)]
    pub entrance: String,
    #[serde(default)]
    pub item_flags: u32,
    #[serde(default)]
    pub status: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomInfo {
    #[serde(default)]
    pub version: Value,
    #[serde(default)]
    pub password: bool,
    #[serde(default)]
    pub games: Vec<String>,
    #[serde(default)]
    pub datapackage_checksums: HashMap<String, String>,
    #[serde(default)]
    pub seed_name: String,
    #[serde(default)]
    pub hint_cost: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Connected {
    #[serde(default)]
    pub team: u32,
    pub slot: u32,
    #[serde(default)]
    pub players: Vec<NetworkPlayer>,
    #[serde(default)]
    pub missing_locations: Vec<i64>,
    #[serde(default)]
    pub checked_locations: Vec<i64>,
    #[serde(default)]
    pub slot_data: Option<Value>,
    /// JSON object keys are strings, so slot numbers arrive as strings.
    #[serde(default)]
    pub slot_info: HashMap<String, NetworkSlot>,
    #[serde(default)]
    pub hint_points: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct RoomUpdate {
    #[serde(default)]
    pub checked_locations: Option<Vec<i64>>,
    #[serde(default)]
    pub players: Option<Vec<NetworkPlayer>>,
    #[serde(default)]
    pub hint_points: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DataPackageData {
    #[serde(default)]
    pub games: HashMap<String, Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "cmd")]
pub enum Packet {
    RoomInfo(RoomInfo),
    DataPackage {
        data: DataPackageData,
    },
    Connected(Connected),
    ConnectionRefused {
        #[serde(default)]
        errors: Vec<String>,
    },
    RoomUpdate(RoomUpdate),
    LocationInfo {
        locations: Vec<NetworkItem>,
    },
    ReceivedItems {
        #[serde(default)]
        index: i64,
        items: Vec<NetworkItem>,
    },
    Retrieved {
        #[serde(default)]
        keys: HashMap<String, Value>,
    },
    SetReply {
        key: String,
        #[serde(default)]
        value: Value,
    },
    /// Any packet this site does not use (PrintJSON, Bounced, ...). Never an error.
    #[serde(other)]
    Unknown,
}

/// Parse one socket message (a JSON array of packets). Unknown packets become `Packet::Unknown`.
/// A packet that is known but malformed becomes `Packet::Unknown` too, so one odd packet never
/// drops the rest of the message; a message that is not a JSON array is an error.
pub fn parse_message(raw: &str) -> Result<Vec<Packet>, String> {
    let values: Vec<Value> = serde_json::from_str(raw).map_err(|e| format!("bad message: {e}"))?;
    Ok(values
        .into_iter()
        .map(|v| serde_json::from_value::<Packet>(v).unwrap_or(Packet::Unknown))
        .collect())
}

fn to_message(packets: Vec<Value>) -> String {
    Value::Array(packets).to_string()
}

pub fn version_value(major: u32, minor: u32, build: u32) -> Value {
    json!({"major": major, "minor": minor, "build": build, "class": "Version"})
}

/// Build a `Connect` packet. `tags` decide behaviour: `HintGame` and `Tracker` allow an empty game.
#[allow(clippy::too_many_arguments)]
pub fn connect_packet(
    name: &str,
    password: Option<&str>,
    uuid: &str,
    major: u32,
    minor: u32,
    tags: &[&str],
    items_handling: u32,
    slot_data: bool,
) -> String {
    to_message(vec![json!({
        "cmd": "Connect",
        "password": password.unwrap_or(""),
        "game": "",
        "name": name,
        "uuid": uuid,
        "version": version_value(major, minor, 0),
        "items_handling": items_handling,
        "tags": tags,
        "slot_data": slot_data,
    })])
}

pub fn get_datapackage_packet(games: &[String]) -> String {
    to_message(vec![json!({"cmd": "GetDataPackage", "games": games})])
}

/// One message holding one `LocationScouts` packet per batch of at most `SCOUT_BATCH` ids.
pub fn scouts_packet(ids: &[i64], create_as_hint: u32) -> String {
    let packets = ids
        .chunks(SCOUT_BATCH)
        .map(|chunk| json!({"cmd": "LocationScouts", "locations": chunk, "create_as_hint": create_as_hint}))
        .collect();
    to_message(packets)
}

/// How many `LocationInfo` replies `scouts_packet(ids, ..)` will produce.
pub fn scout_batch_count(id_count: usize) -> usize {
    id_count.div_ceil(SCOUT_BATCH)
}

pub fn get_packet(keys: &[String]) -> String {
    to_message(vec![json!({"cmd": "Get", "keys": keys})])
}

pub fn set_notify_packet(keys: &[String]) -> String {
    to_message(vec![json!({"cmd": "SetNotify", "keys": keys})])
}

pub fn location_checks_packet(ids: &[i64]) -> String {
    to_message(vec![json!({"cmd": "LocationChecks", "locations": ids})])
}

pub fn status_update_packet(status: u32) -> String {
    to_message(vec![json!({"cmd": "StatusUpdate", "status": status})])
}

pub fn say_packet(text: &str) -> String {
    to_message(vec![json!({"cmd": "Say", "text": text})])
}

pub fn hints_key(team: u32, slot: u32) -> String {
    format!("_read_hints_{team}_{slot}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_room_info_and_ignores_unknown_packets() {
        let raw = r#"[{"cmd":"RoomInfo","version":{"major":0,"minor":6,"build":0,"class":"Version"},
            "password":false,"games":["A","B"],"datapackage_checksums":{"A":"x","B":"y"},
            "seed_name":"123","hint_cost":10,"tags":[],"permissions":{}},
            {"cmd":"PrintJSON","data":[]},{"cmd":"SomethingNew"}]"#;
        let packets = parse_message(raw).unwrap();
        assert_eq!(packets.len(), 3);
        match &packets[0] {
            Packet::RoomInfo(r) => {
                assert_eq!(r.seed_name, "123");
                assert_eq!(r.games, vec!["A", "B"]);
                assert_eq!(r.datapackage_checksums["B"], "y");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(packets[1], Packet::Unknown));
        assert!(matches!(packets[2], Packet::Unknown));
    }

    #[test]
    fn parses_connected_with_string_slot_info_keys() {
        let raw = r#"[{"cmd":"Connected","team":0,"slot":2,
            "players":[{"team":0,"slot":1,"alias":"Al","name":"Alex"},{"team":0,"slot":2,"alias":"","name":"Sam"}],
            "missing_locations":[5,6],"checked_locations":[1],
            "slot_info":{"1":{"name":"Alex","game":"G","type":1,"group_members":[]},
                         "2":{"name":"Sam","game":"H","type":1,"group_members":[]}},
            "hint_points":3}]"#;
        match &parse_message(raw).unwrap()[0] {
            Packet::Connected(c) => {
                assert_eq!(c.slot, 2);
                assert_eq!(c.missing_locations, vec![5, 6]);
                assert_eq!(c.slot_info["2"].game, "H");
                assert_eq!(c.players[0].display_name(), "Al");
                assert_eq!(c.players[1].display_name(), "Sam");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn malformed_known_packet_becomes_unknown_not_an_error() {
        let packets = parse_message(r#"[{"cmd":"Connected"},{"cmd":"ConnectionRefused","errors":["InvalidSlot"]}]"#).unwrap();
        assert!(matches!(packets[0], Packet::Unknown));
        match &packets[1] {
            Packet::ConnectionRefused { errors } => assert_eq!(errors, &vec!["InvalidSlot".to_string()]),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn non_array_message_is_an_error() {
        assert!(parse_message("{}").is_err());
        assert!(parse_message("nope").is_err());
    }

    #[test]
    fn large_ids_survive() {
        let raw = r#"[{"cmd":"LocationInfo","locations":[{"item":16871244003,"location":81000,"player":2,"flags":1}]}]"#;
        match &parse_message(raw).unwrap()[0] {
            Packet::LocationInfo { locations } => assert_eq!(locations[0].item, 16871244003),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn connect_packet_for_hint_game() {
        let msg = connect_packet("Alex", None, "u-1", 0, 6, &["HintGame"], 0, false);
        let v: Value = serde_json::from_str(&msg).unwrap();
        let p = &v[0];
        assert_eq!(p["cmd"], "Connect");
        assert_eq!(p["game"], "");
        assert_eq!(p["password"], "");
        assert_eq!(p["tags"][0], "HintGame");
        assert_eq!(p["items_handling"], 0);
        assert_eq!(p["version"]["class"], "Version");
    }

    #[test]
    fn scouts_split_into_batches_of_500() {
        let ids: Vec<i64> = (0..1201).collect();
        let v: Value = serde_json::from_str(&scouts_packet(&ids, 2)).unwrap();
        let arr = v.as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0]["locations"].as_array().unwrap().len(), 500);
        assert_eq!(arr[2]["locations"].as_array().unwrap().len(), 201);
        assert_eq!(arr[1]["create_as_hint"], 2);
        assert_eq!(scout_batch_count(1201), 3);
        assert_eq!(scout_batch_count(0), 0);
    }

    #[test]
    fn hints_key_format() {
        assert_eq!(hints_key(0, 3), "_read_hints_0_3");
    }
}
