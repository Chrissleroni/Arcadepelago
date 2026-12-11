//! The WebAssembly surface: thin wrappers only. All logic lives in the modules above.
//!
//! Boundary rules:
//! - Ids can exceed 32 bits, and wasm-bindgen turns `i64` into BigInt. So single ids cross as `f64`
//!   (exact up to 2^53) and lists cross as `JsValue` arrays of numbers.
//! - Structured values are serialised with `json_compatible()`, so maps are plain objects.
//! - No function here returns more than one placement. Spoilers stay inside the `Index`.

use crate::datapackage::DataPackageStore;
use crate::games::minesweeper::Board;
use crate::hints::HintRequest;
use crate::partylock::PartyState;
use crate::pick::PickContext;
use crate::placements::PlacementIndex;
use crate::protocol;
use crate::room::RoomState;
use crate::spoiler::{self, SlotRef};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::{HashMap, HashSet};
use wasm_bindgen::prelude::*;

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    value.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(|e| JsError::new(&e.to_string()))
}

fn from_js<T: DeserializeOwned>(value: JsValue) -> Result<T, JsError> {
    serde_wasm_bindgen::from_value(value).map_err(|e| JsError::new(&e.to_string()))
}

fn err(msg: String) -> JsError {
    JsError::new(&msg)
}

#[wasm_bindgen(js_name = initPanicHook)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen(js_name = coreVersion)]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// ---- packet builders -------------------------------------------------------------------------

#[wasm_bindgen(js_name = connectPacket)]
#[allow(clippy::too_many_arguments)]
pub fn connect_packet(name: &str, password: Option<String>, uuid: &str, major: u32, minor: u32, tags: Vec<String>, items_handling: u32, slot_data: bool) -> String {
    let tag_refs: Vec<&str> = tags.iter().map(String::as_str).collect();
    protocol::connect_packet(name, password.as_deref(), uuid, major, minor, &tag_refs, items_handling, slot_data)
}

#[wasm_bindgen(js_name = getDataPackagePacket)]
pub fn get_datapackage_packet(games: Vec<String>) -> String {
    protocol::get_datapackage_packet(&games)
}

#[wasm_bindgen(js_name = scoutsPacket)]
pub fn scouts_packet(ids: JsValue, create_as_hint: u32) -> Result<String, JsError> {
    Ok(protocol::scouts_packet(&from_js::<Vec<i64>>(ids)?, create_as_hint))
}

#[wasm_bindgen(js_name = scoutBatchCount)]
pub fn scout_batch_count(id_count: u32) -> u32 {
    protocol::scout_batch_count(id_count as usize) as u32
}

#[wasm_bindgen(js_name = getPacket)]
pub fn get_packet(keys: Vec<String>) -> String {
    protocol::get_packet(&keys)
}

#[wasm_bindgen(js_name = setNotifyPacket)]
pub fn set_notify_packet(keys: Vec<String>) -> String {
    protocol::set_notify_packet(&keys)
}

#[wasm_bindgen(js_name = locationChecksPacket)]
pub fn location_checks_packet(ids: JsValue) -> Result<String, JsError> {
    Ok(protocol::location_checks_packet(&from_js::<Vec<i64>>(ids)?))
}

#[wasm_bindgen(js_name = statusUpdatePacket)]
pub fn status_update_packet(status: u32) -> String {
    protocol::status_update_packet(status)
}

#[wasm_bindgen(js_name = sayPacket)]
pub fn say_packet(text: &str) -> String {
    protocol::say_packet(text)
}

#[wasm_bindgen(js_name = hintsKey)]
pub fn hints_key(team: u32, slot: u32) -> String {
    protocol::hints_key(team, slot)
}

// ---- data package ----------------------------------------------------------------------------

/// One search result. The web app reads `{id, name}`; a bare tuple would arrive as `[id, name]`.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Hit {
    pub id: i64,
    pub name: String,
}

pub fn hits(v: Vec<(i64, String)>) -> Vec<Hit> {
    v.into_iter().map(|(id, name)| Hit { id, name }).collect()
}

#[wasm_bindgen]
pub struct Store {
    inner: DataPackageStore,
}

#[wasm_bindgen]
impl Store {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Store {
        Store { inner: DataPackageStore::new() }
    }

    #[wasm_bindgen(js_name = missingGames)]
    pub fn missing_games(&self, games: Vec<String>, checksums: JsValue) -> Result<Vec<String>, JsError> {
        let sums: HashMap<String, String> = from_js(checksums)?;
        Ok(self.inner.missing_games(&games, &sums))
    }

    #[wasm_bindgen(js_name = addGame)]
    pub fn add_game(&mut self, game: &str, checksum: &str, json: &str) -> Result<(), JsError> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(|e| err(e.to_string()))?;
        self.inner.add_game(game, checksum, &value).map_err(err)
    }

    #[wasm_bindgen(js_name = hasGame)]
    pub fn has_game(&self, game: &str) -> bool {
        self.inner.has_game(game)
    }

    #[wasm_bindgen(js_name = itemName)]
    pub fn item_name(&self, game: &str, id: f64) -> Option<String> {
        self.inner.item_name(game, id as i64).map(str::to_string)
    }

    #[wasm_bindgen(js_name = locationName)]
    pub fn location_name(&self, game: &str, id: f64) -> Option<String> {
        self.inner.location_name(game, id as i64).map(str::to_string)
    }

    /// `allowed`: an array of ids to restrict to, or null for all. Returns `[{id, name}, ...]`.
    #[wasm_bindgen(js_name = searchItems)]
    pub fn search_items(&self, game: &str, query: &str, allowed: JsValue, limit: u32) -> Result<JsValue, JsError> {
        let allowed: Option<HashSet<i64>> = from_js::<Option<Vec<i64>>>(allowed)?.map(|v| v.into_iter().collect());
        to_js(&hits(self.inner.search_items(game, query, allowed.as_ref(), limit as usize)))
    }

    #[wasm_bindgen(js_name = searchLocations)]
    pub fn search_locations(&self, game: &str, query: &str, allowed: JsValue, limit: u32) -> Result<JsValue, JsError> {
        let allowed: Option<HashSet<i64>> = from_js::<Option<Vec<i64>>>(allowed)?.map(|v| v.into_iter().collect());
        to_js(&hits(self.inner.search_locations(game, query, allowed.as_ref(), limit as usize)))
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

// ---- room state ------------------------------------------------------------------------------

#[wasm_bindgen]
pub struct Room {
    inner: RoomState,
}

#[wasm_bindgen]
impl Room {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Room {
        Room { inner: RoomState::new() }
    }

    /// Feed one raw socket message; returns an array of events.
    pub fn apply(&mut self, raw: &str) -> Result<JsValue, JsError> {
        to_js(&self.inner.apply(raw).map_err(err)?)
    }

    pub fn summary(&self) -> Result<JsValue, JsError> {
        to_js(&self.inner.summary())
    }

    #[wasm_bindgen(js_name = isChecked)]
    pub fn is_checked(&self, id: f64) -> bool {
        self.inner.is_checked(id as i64)
    }

    #[wasm_bindgen(js_name = isHinted)]
    pub fn is_hinted(&self, finding_slot: u32, location: f64) -> bool {
        self.inner.is_hinted(finding_slot, location as i64)
    }

    #[wasm_bindgen(js_name = checkedIds)]
    pub fn checked_ids(&self) -> Result<JsValue, JsError> {
        let mut v: Vec<i64> = self.inner.checked.iter().copied().collect();
        v.sort();
        to_js(&v)
    }

    #[wasm_bindgen(js_name = missingIds)]
    pub fn missing_ids(&self) -> Result<JsValue, JsError> {
        let mut v: Vec<i64> = self.inner.missing.iter().copied().collect();
        v.sort();
        to_js(&v)
    }

    #[wasm_bindgen(js_name = hintedLocations)]
    pub fn hinted_locations(&self, finding_slot: u32) -> Result<JsValue, JsError> {
        let mut v: Vec<i64> = self.inner.hinted_locations(finding_slot).into_iter().collect();
        v.sort();
        to_js(&v)
    }

    #[wasm_bindgen(js_name = gameOf)]
    pub fn game_of(&self, slot: u32) -> Option<String> {
        self.inner.game_of(slot).map(str::to_string)
    }

    /// The `slot_data` object from `Connected`, as JSON text, if it was requested.
    #[wasm_bindgen(js_name = slotDataJson)]
    pub fn slot_data_json(&self) -> Option<String> {
        self.inner.slot_data.as_ref().map(|v| v.to_string())
    }
}

impl Default for Room {
    fn default() -> Self {
        Self::new()
    }
}

// ---- placement index (spoiler data; never leaves WASM memory) ---------------------------------

#[wasm_bindgen]
pub struct Index {
    inner: PlacementIndex,
}

#[wasm_bindgen]
impl Index {
    #[wasm_bindgen(js_name = fromZip)]
    pub fn from_zip(bytes: &[u8]) -> Result<Index, JsError> {
        crate::multidata::index_from_zip(bytes).map(|inner| Index { inner }).map_err(err)
    }

    /// Fallback when the multidata cannot be read. `slots` is `[{slot, name, game}, ...]`.
    #[wasm_bindgen(js_name = fromZipSpoiler)]
    pub fn from_zip_spoiler(bytes: &[u8], seed_name: &str, store: &Store, slots: JsValue) -> Result<Index, JsError> {
        #[derive(serde::Deserialize)]
        struct S {
            slot: u32,
            name: String,
            game: String,
        }
        let slots: Vec<SlotRef> = from_js::<Vec<S>>(slots)?.into_iter().map(|s| SlotRef { slot: s.slot, name: s.name, game: s.game }).collect();
        let text = crate::zipfile::read_zip(bytes).map_err(err)?.spoiler.ok_or_else(|| err("This seed has no spoiler log and its data file could not be read.".into()))?;
        spoiler::index_from_spoiler(&text, seed_name, &store.inner, &slots).map(|inner| Index { inner }).map_err(err)
    }

    #[wasm_bindgen(js_name = seedName)]
    pub fn seed_name(&self) -> String {
        self.inner.seed_name().to_string()
    }

    pub fn count(&self) -> u32 {
        self.inner.count() as u32
    }

    /// Item ids a slot will receive. Ids only, never locations.
    #[wasm_bindgen(js_name = itemIdsFor)]
    pub fn item_ids_for(&self, receiving_slot: u32) -> Result<JsValue, JsError> {
        to_js(&self.inner.item_ids_for(receiving_slot))
    }
}

// ---- target picking --------------------------------------------------------------------------

#[wasm_bindgen]
pub struct Picker {
    inner: PickContext,
}

#[wasm_bindgen]
impl Picker {
    #[wasm_bindgen(constructor)]
    pub fn new(connected_slot: u32) -> Picker {
        Picker { inner: PickContext::new(connected_slot) }
    }

    #[wasm_bindgen(js_name = setName)]
    pub fn set_name(&mut self, slot: u32, name: &str) {
        self.inner.set_name(slot, name);
    }

    /// `missing` may be null when unknown.
    #[wasm_bindgen(js_name = setSlotStatus)]
    pub fn set_slot_status(&mut self, slot: u32, checked: JsValue, missing: JsValue, hinted: JsValue) -> Result<(), JsError> {
        self.inner.set_slot_status(slot, from_js(checked)?, from_js::<Option<Vec<i64>>>(missing)?, from_js(hinted)?);
        Ok(())
    }

    #[wasm_bindgen(js_name = markUnverified)]
    pub fn mark_unverified(&mut self, slot: u32) {
        self.inner.mark_unverified(slot);
    }

    #[wasm_bindgen(js_name = setScoutResults)]
    pub fn set_scout_results(&mut self, items: JsValue) -> Result<(), JsError> {
        self.inner.set_scout_results(from_js(items)?);
        Ok(())
    }

    pub fn plan(&self, request: JsValue) -> Result<JsValue, JsError> {
        to_js(&self.inner.plan(&from_js::<HintRequest>(request)?, None))
    }

    #[wasm_bindgen(js_name = planWithIndex)]
    pub fn plan_with_index(&self, request: JsValue, index: &Index) -> Result<JsValue, JsError> {
        to_js(&self.inner.plan(&from_js::<HintRequest>(request)?, Some(&index.inner)))
    }

    #[wasm_bindgen(js_name = scoutPlan)]
    pub fn scout_plan(&self, request: JsValue) -> Result<JsValue, JsError> {
        to_js(&self.inner.scout_plan(&from_js::<HintRequest>(request)?))
    }

    /// `seed` comes from `crypto.getRandomValues`.
    pub fn pick(&self, request: JsValue, seed: f64) -> Result<JsValue, JsError> {
        to_js(&self.inner.pick(&from_js::<HintRequest>(request)?, None, seed as u64))
    }

    #[wasm_bindgen(js_name = pickWithIndex)]
    pub fn pick_with_index(&self, request: JsValue, index: &Index, seed: f64) -> Result<JsValue, JsError> {
        to_js(&self.inner.pick(&from_js::<HintRequest>(request)?, Some(&index.inner), seed as u64))
    }
}

// ---- minigame engine -------------------------------------------------------------------------

#[wasm_bindgen]
pub struct Minesweeper {
    inner: Board,
}

#[wasm_bindgen]
impl Minesweeper {
    /// `tier`: 0 random, 1 random progression, 2 selected.
    #[wasm_bindgen(constructor)]
    pub fn new(tier: u8, seed: u32) -> Minesweeper {
        Minesweeper { inner: Board::new(tier, seed) }
    }

    pub fn reveal(&mut self, x: u32, y: u32) {
        self.inner.reveal(x as usize, y as usize);
    }

    #[wasm_bindgen(js_name = toggleFlag)]
    pub fn toggle_flag(&mut self, x: u32, y: u32) {
        self.inner.toggle_flag(x as usize, y as usize);
    }

    pub fn chord(&mut self, x: u32, y: u32) {
        self.inner.chord(x as usize, y as usize);
    }

    /// 0 playing, 1 won, 2 lost.
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }

    pub fn cells(&self) -> Vec<u8> {
        self.inner.cells()
    }

    pub fn width(&self) -> u32 {
        self.inner.width() as u32
    }

    pub fn height(&self) -> u32 {
        self.inner.height() as u32
    }

    #[wasm_bindgen(js_name = flagsLeft)]
    pub fn flags_left(&self) -> i32 {
        self.inner.flags_left()
    }
}

// ---- PartyLock dashboard ---------------------------------------------------------------------

#[wasm_bindgen]
pub struct Party {
    inner: PartyState,
}

#[wasm_bindgen]
impl Party {
    #[wasm_bindgen(js_name = fromSlotData)]
    pub fn from_slot_data(json: &str) -> Result<Party, JsError> {
        PartyState::from_slot_data(json).map(|inner| Party { inner }).map_err(err)
    }

    /// Returns the slots that newly opened.
    #[wasm_bindgen(js_name = applyReceived)]
    pub fn apply_received(&mut self, item_ids: JsValue) -> Result<JsValue, JsError> {
        to_js(&self.inner.apply_received(&from_js::<Vec<i64>>(item_ids)?))
    }

    #[wasm_bindgen(js_name = isOpen)]
    pub fn is_open(&self, slot: u32) -> bool {
        self.inner.is_open(slot)
    }

    pub fn view(&self) -> Result<JsValue, JsError> {
        to_js(&self.inner.view())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_hits_serialize_as_id_and_name_objects() {
        let json = serde_json::to_string(&hits(vec![(7, "Sword".into())])).unwrap();
        assert_eq!(json, r#"[{"id":7,"name":"Sword"}]"#);
    }
}
