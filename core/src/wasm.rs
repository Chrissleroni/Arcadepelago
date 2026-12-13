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

    /// "I feel stuck": the earliest logic sphere that still has progression unchecked, as which games to play and which
    /// items to hint for. `checked` and `hinted` are `[[slot, [location ids]], ...]`; a slot left out is treated as
    /// unknown. This is the one call that hands a few placements to JavaScript, and the page only makes it after the
    /// player confirms.
    #[wasm_bindgen(js_name = stuckAdvice)]
    pub fn stuck_advice(&self, checked: JsValue, hinted: JsValue) -> Result<JsValue, JsError> {
        fn table(pairs: Vec<(u32, Vec<i64>)>) -> std::collections::HashMap<u32, std::collections::HashSet<i64>> {
            pairs.into_iter().map(|(s, ids)| (s, ids.into_iter().collect())).collect()
        }
        let (checked, hinted) = (table(from_js(checked)?), table(from_js(hinted)?));
        to_js(&self.inner.stuck_advice(&checked, &hinted, 8))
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

    /// Debug: every mine (empty until the first reveal places them).
    pub fn mines(&self) -> Vec<u32> {
        self.inner.mine_cells().into_iter().map(|i| i as u32).collect()
    }

    #[wasm_bindgen(js_name = flagsLeft)]
    pub fn flags_left(&self) -> i32 {
        self.inner.flags_left()
    }
}

// ---- more minigame engines -------------------------------------------------------------------
// `level`: 0 easy, 1 medium, 2 hard, 3 expert (see games/mod.rs). Status: 0 playing, 1 won, 2 lost.

#[wasm_bindgen]
pub struct Memory {
    inner: crate::games::memory::Memory,
}

#[wasm_bindgen]
impl Memory {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> Memory {
        Memory { inner: crate::games::memory::Memory::new(level, seed) }
    }
    pub fn flip(&mut self, i: u32) {
        self.inner.flip(i as usize);
    }
    /// Turn a showing mismatch face down; the view calls this after a short pause.
    pub fn resolve(&mut self) {
        self.inner.resolve();
    }
    #[wasm_bindgen(js_name = needsResolve)]
    pub fn needs_resolve(&self) -> bool {
        self.inner.needs_resolve()
    }
    /// Per card: 0 face down, 1 face up, 2 matched.
    pub fn cells(&self) -> Vec<u8> {
        self.inner.cells()
    }
    /// Symbol number of a card, or 255 while it is face down.
    pub fn face(&self, i: u32) -> u8 {
        self.inner.face(i as usize)
    }
    pub fn cols(&self) -> u32 {
        self.inner.cols() as u32
    }
    pub fn rows(&self) -> u32 {
        self.inner.rows() as u32
    }
    /// Debug: every face, hidden or not.
    #[wasm_bindgen(js_name = allFaces)]
    pub fn all_faces(&self) -> Vec<u8> {
        self.inner.all_faces()
    }
    pub fn misses(&self) -> u32 {
        self.inner.misses()
    }
    #[wasm_bindgen(js_name = maxMisses)]
    pub fn max_misses(&self) -> u32 {
        self.inner.max_misses()
    }
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }
}

#[wasm_bindgen]
pub struct LightsOut {
    inner: crate::games::lightsout::LightsOut,
}

#[wasm_bindgen]
impl LightsOut {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> LightsOut {
        LightsOut { inner: crate::games::lightsout::LightsOut::new(level, seed) }
    }
    pub fn press(&mut self, i: u32) {
        self.inner.press(i as usize);
    }
    /// 1 = light on.
    pub fn cells(&self) -> Vec<u8> {
        self.inner.cells()
    }
    pub fn size(&self) -> u32 {
        self.inner.size() as u32
    }
    pub fn presses(&self) -> u32 {
        self.inner.presses()
    }
    /// Debug: the fewest cells to press to win from here.
    pub fn solution(&self) -> Vec<u32> {
        self.inner.solution().into_iter().map(|i| i as u32).collect()
    }
    pub fn status(&self) -> u8 {
        self.inner.won() as u8
    }
}

#[wasm_bindgen]
pub struct Sliding {
    inner: crate::games::sliding::Sliding,
}

#[wasm_bindgen]
impl Sliding {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> Sliding {
        Sliding { inner: crate::games::sliding::Sliding::new(level, seed) }
    }
    pub fn slide(&mut self, i: u32) -> bool {
        self.inner.slide(i as usize)
    }
    /// Tile numbers row by row; 0 is the blank.
    pub fn cells(&self) -> Vec<u8> {
        self.inner.cells()
    }
    pub fn size(&self) -> u32 {
        self.inner.size() as u32
    }
    pub fn moves(&self) -> u32 {
        self.inner.moves()
    }
    /// Debug: tile numbers to slide, in order (valid, not the shortest).
    pub fn solution(&self) -> Vec<u8> {
        self.inner.solution()
    }
    pub fn status(&self) -> u8 {
        self.inner.won() as u8
    }
}

#[wasm_bindgen]
pub struct Simon {
    inner: crate::games::simon::Simon,
}

#[wasm_bindgen]
impl Simon {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> Simon {
        Simon { inner: crate::games::simon::Simon::new(level, seed) }
    }
    /// The pads to play back this round.
    pub fn pattern(&self) -> Vec<u8> {
        self.inner.pattern()
    }
    /// 0 correct so far, 1 round finished, 2 wrong, 3 ignored.
    pub fn input(&mut self, pad: u8) -> u8 {
        self.inner.input(pad) as u8
    }
    /// Debug: the whole pattern, including rounds not shown yet.
    pub fn full(&self) -> Vec<u8> {
        self.inner.full()
    }
    /// Debug: the pad that is correct next, or -1 when the game is over.
    #[wasm_bindgen(js_name = nextPad)]
    pub fn next_pad(&self) -> i32 {
        self.inner.next_pad().map_or(-1, i32::from)
    }
    pub fn round(&self) -> u32 {
        self.inner.round() as u32
    }
    pub fn target(&self) -> u32 {
        self.inner.target() as u32
    }
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }
}

#[wasm_bindgen]
pub struct Klondike {
    inner: crate::games::klondike::Klondike,
}

#[wasm_bindgen]
impl Klondike {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> Klondike {
        Klondike { inner: crate::games::klondike::Klondike::new(level, seed) }
    }
    /// Turn over from the stock, or recycle the waste when the stock is empty.
    pub fn draw(&mut self) -> bool {
        self.inner.draw()
    }
    /// Pile ids: 0 waste, 1..=4 foundations, 5..=11 tableau columns.
    #[wasm_bindgen(js_name = moveCards)]
    pub fn move_cards(&mut self, from: u32, to: u32, count: u32) -> bool {
        self.inner.move_cards(from as usize, to as usize, count as usize)
    }
    #[wasm_bindgen(js_name = canMove)]
    pub fn can_move(&self, from: u32, to: u32, count: u32) -> bool {
        self.inner.can_move(from as usize, to as usize, count as usize)
    }
    /// Sends the top card to its foundation. Returns the foundation id, or 0 when it does not fit.
    #[wasm_bindgen(js_name = toFoundation)]
    pub fn to_foundation(&mut self, from: u32) -> u32 {
        self.inner.to_foundation(from as usize).unwrap_or(0) as u32
    }
    /// Face-up cards, bottom to top. Card = suit * 13 + rank.
    pub fn pile(&self, id: u32) -> Vec<u8> {
        self.inner.pile(id as usize)
    }
    pub fn hidden(&self, id: u32) -> u32 {
        self.inner.hidden(id as usize) as u32
    }
    #[wasm_bindgen(js_name = stockLen)]
    pub fn stock_len(&self) -> u32 {
        self.inner.stock_len() as u32
    }
    #[wasm_bindgen(js_name = drawCount)]
    pub fn draw_count(&self) -> u32 {
        self.inner.draw_count() as u32
    }
    /// Redeals left, or -1 when unlimited.
    #[wasm_bindgen(js_name = passesLeft)]
    pub fn passes_left(&self) -> i32 {
        self.inner.passes_left().map_or(-1, |p| p as i32)
    }
    pub fn moves(&self) -> u32 {
        self.inner.moves()
    }
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }
}

#[wasm_bindgen]
pub struct Snake {
    inner: crate::games::snake::Snake,
}

#[wasm_bindgen]
impl Snake {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> Snake {
        Snake { inner: crate::games::snake::Snake::new(level, seed) }
    }
    /// 0 up, 1 right, 2 down, 3 left.
    pub fn turn(&mut self, dir: u8) {
        self.inner.turn(dir);
    }
    pub fn tick(&mut self) {
        self.inner.tick();
    }
    /// 0 empty, 1 body, 2 head, 3 apple.
    pub fn cells(&self) -> Vec<u8> {
        self.inner.cells()
    }
    pub fn width(&self) -> u32 {
        self.inner.width() as u32
    }
    pub fn height(&self) -> u32 {
        self.inner.height() as u32
    }
    pub fn score(&self) -> u32 {
        self.inner.score()
    }
    pub fn target(&self) -> u32 {
        self.inner.target()
    }
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }
}

#[wasm_bindgen]
pub struct Knight {
    inner: crate::games::knight::Knight,
}

#[wasm_bindgen]
impl Knight {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> Knight {
        Knight { inner: crate::games::knight::Knight::new(level, seed) }
    }
    pub fn jump(&mut self, to: u32) -> bool {
        self.inner.jump(to as usize)
    }
    pub fn undo(&mut self) -> bool {
        self.inner.undo()
    }
    /// Step number of each square (0 = not visited yet).
    pub fn order(&self) -> Vec<u16> {
        self.inner.order().to_vec()
    }
    /// Squares the knight can jump to now.
    pub fn legal(&self) -> Vec<u32> {
        self.inner.legal().into_iter().map(|i| i as u32).collect()
    }
    pub fn current(&self) -> u32 {
        self.inner.current() as u32
    }
    pub fn stuck(&self) -> bool {
        self.inner.stuck()
    }
    /// Debug: a full tour that starts with as much of your path as can be finished.
    pub fn tour(&self) -> Vec<u32> {
        self.inner.tour().into_iter().map(|i| i as u32).collect()
    }
    pub fn size(&self) -> u32 {
        self.inner.size() as u32
    }
    pub fn steps(&self) -> u32 {
        self.inner.steps() as u32
    }
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }
}

fn legal_targets(pos: &crate::games::chess::Position, from: u32) -> Vec<u32> {
    let mut v: Vec<u32> = pos.legal_moves().into_iter().filter(|m| m.from as u32 == from).map(|m| m.to as u32).collect();
    v.dedup();
    v
}

fn square_or_minus_one(sq: Option<u8>) -> i32 {
    sq.map_or(-1, |s| s as i32)
}

/// Mate in one. Squares are 0..64 with a1 = 0; pieces are 1..=6 white PNBRQK and 9..=14 black.
#[wasm_bindgen]
pub struct ChessPuzzle {
    inner: crate::games::chess_puzzle::Puzzle,
}

#[wasm_bindgen]
impl ChessPuzzle {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> ChessPuzzle {
        ChessPuzzle { inner: crate::games::chess_puzzle::Puzzle::new(level, seed) }
    }
    pub fn board(&self) -> Vec<u8> {
        self.inner.position().b.to_vec()
    }
    /// True when white is the side to move (and so the side to mate).
    #[wasm_bindgen(js_name = whiteToMove)]
    pub fn white_to_move(&self) -> bool {
        self.inner.position().white
    }
    #[wasm_bindgen(js_name = legalTargets)]
    pub fn legal_targets(&self, from: u32) -> Vec<u32> {
        legal_targets(self.inner.position(), from)
    }
    /// 0 illegal (nothing happens), 1 legal but not mate (costs a try), 2 mate (played).
    #[wasm_bindgen(js_name = tryMove)]
    pub fn try_move(&mut self, from: u32, to: u32, promo: u8) -> u8 {
        self.inner.try_move(from as u8, to as u8, promo) as u8
    }
    #[wasm_bindgen(js_name = triesLeft)]
    pub fn tries_left(&self) -> u32 {
        self.inner.tries_left() as u32
    }
    pub fn fen(&self) -> String {
        self.inner.position().to_fen()
    }
    /// Debug: every mating move as flat (from, to, promo) triples.
    pub fn solutions(&self) -> Vec<u32> {
        self.inner.solutions().into_iter().flat_map(|m| [m.from as u32, m.to as u32, m.promo as u32]).collect()
    }
    #[wasm_bindgen(js_name = inCheck)]
    pub fn in_check(&self) -> bool {
        self.inner.position().in_check()
    }
    #[wasm_bindgen(js_name = lastFrom)]
    pub fn last_from(&self) -> i32 {
        square_or_minus_one(self.inner.last().map(|l| l.0))
    }
    #[wasm_bindgen(js_name = lastTo)]
    pub fn last_to(&self) -> i32 {
        square_or_minus_one(self.inner.last().map(|l| l.1))
    }
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
    }
}

/// A full game against the arcade bot; the player is white.
#[wasm_bindgen]
pub struct ChessGame {
    inner: crate::games::chess_play::ChessGame,
}

#[wasm_bindgen]
impl ChessGame {
    #[wasm_bindgen(constructor)]
    pub fn new(level: u8, seed: u32) -> ChessGame {
        ChessGame { inner: crate::games::chess_play::ChessGame::new(level, seed) }
    }
    pub fn board(&self) -> Vec<u8> {
        self.inner.position().b.to_vec()
    }
    #[wasm_bindgen(js_name = legalTargets)]
    pub fn legal_targets(&self, from: u32) -> Vec<u32> {
        if self.inner.player_to_move() { legal_targets(self.inner.position(), from) } else { Vec::new() }
    }
    /// Flags: 0 not legal, else 1 | 2 capture | 4 check | 8 mate.
    pub fn play(&mut self, from: u32, to: u32, promo: u8) -> u8 {
        self.inner.play(from as u8, to as u8, promo)
    }
    /// The bot's reply (same flags). Call it after the player's move; it can take a moment.
    pub fn bot(&mut self) -> u8 {
        self.inner.bot()
    }
    pub fn resign(&mut self) {
        self.inner.resign();
    }
    /// The position as FEN, for an outside engine.
    pub fn fen(&self) -> String {
        self.inner.position().to_fen()
    }
    /// Plays the bot's move chosen elsewhere (same flags as `play`; 0 = refused).
    #[wasm_bindgen(js_name = botMove)]
    pub fn bot_move(&mut self, from: u32, to: u32, promo: u8) -> u8 {
        self.inner.bot_move(from as u8, to as u8, promo)
    }
    /// Legal moves of the side to move as a flat list: from0, to0, from1, to1, ...
    #[wasm_bindgen(js_name = legalMoves)]
    pub fn legal_moves(&self) -> Vec<u32> {
        self.inner.legal_pairs().into_iter().flat_map(|(f, t)| [f as u32, t as u32]).collect()
    }
    #[wasm_bindgen(js_name = playerToMove)]
    pub fn player_to_move(&self) -> bool {
        self.inner.player_to_move()
    }
    #[wasm_bindgen(js_name = inCheck)]
    pub fn in_check(&self) -> bool {
        self.inner.position().in_check()
    }
    #[wasm_bindgen(js_name = lastFrom)]
    pub fn last_from(&self) -> i32 {
        square_or_minus_one(self.inner.last().map(|l| l.0))
    }
    #[wasm_bindgen(js_name = lastTo)]
    pub fn last_to(&self) -> i32 {
        square_or_minus_one(self.inner.last().map(|l| l.1))
    }
    /// 0 playing, 1 won, 2 lost, 3 draw.
    pub fn status(&self) -> u8 {
        self.inner.status() as u8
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
