// Hand-written mirror of the Rust core's JSON shapes (core/src/*.rs). Keep in sync with the tests in core/.
export type Tier = "random" | "random_progression" | "selected";

export type HintRequest =
  | { kind: "random"; slot: number }
  | { kind: "random_progression"; slot: number }
  | { kind: "selected_location"; slot: number; location_id: number }
  | { kind: "selected_item"; receiving_slot: number; item_id: number };

export interface LockedTarget {
  tier: Tier;
  finding_slot: number;
  location_id: number;
  receiving_slot: number | null;
  item_id: number | null;
  item_flags: number | null;
}

export type PickResult =
  | { kind: "locked"; target: LockedTarget }
  | { kind: "no_candidates"; reason: string };

export interface PickPlan { use_connected: boolean; probe_slots: number[]; needs_scout: boolean }
export interface ScoutPlan { slot: number; location_ids: number[] }
export interface NetworkItem { item: number; location: number; player: number; flags: number }
export interface DataPackageGame { game: string; checksum: string; json: string }

export type CoreEvent =
  | { kind: "room_info"; seed_name: string; games: string[]; checksums: Record<string, string>; password: boolean; hint_cost: number }
  | { kind: "data_package"; games: DataPackageGame[] }
  | { kind: "connected" }
  | { kind: "refused"; errors: string[] }
  | { kind: "location_info"; items: NetworkItem[] }
  | { kind: "received_items"; index: number; items: NetworkItem[] }
  | { kind: "checked_changed" }
  | { kind: "hints_changed" }
  | { kind: "players_changed" };

export interface PlayerSummary { slot: number; name: string; alias: string; game: string }
export interface RoomSummary {
  seed_name: string; team: number; slot: number; players: PlayerSummary[];
  hint_points: number; checked_count: number; missing_count: number; hint_count: number; connected: boolean;
}

export interface PartySlotView { slot: number; open: boolean; weight: number; complete_ids: number[] }
export interface PartyOwnerView {
  owner: string; slots: PartySlotView[]; open_count: number; total_count: number; open_weight: number; total_weight: number;
}
export interface PartyView { owners: PartyOwnerView[]; copies: number; all_open: boolean }

export interface SearchHit { id: number; name: string }

// Class shapes exported by wasm-bindgen (see core/src/wasm.rs). Ids cross the boundary as plain numbers.
export interface StoreApi {
  missingGames(games: string[], checksums: Record<string, string>): string[];
  addGame(game: string, checksum: string, json: string): void;
  hasGame(game: string): boolean;
  itemName(game: string, id: number): string | undefined;
  locationName(game: string, id: number): string | undefined;
  searchItems(game: string, query: string, allowed: number[] | null, limit: number): SearchHit[];
  searchLocations(game: string, query: string, allowed: number[] | null, limit: number): SearchHit[];
}
export interface RoomApi {
  apply(raw: string): CoreEvent[];
  summary(): RoomSummary;
  isChecked(id: number): boolean;
  isHinted(findingSlot: number, location: number): boolean;
  checkedIds(): number[];
  missingIds(): number[];
  hintedLocations(findingSlot: number): number[];
  gameOf(slot: number): string | undefined;
  slotDataJson(): string | undefined;
}
export interface IndexApi {
  seedName(): string;
  count(): number;
  itemIdsFor(receivingSlot: number): number[];
  /** Spoiler: the earliest logic sphere that still has progression unchecked. Inputs are `[slot, location ids][]`. */
  stuckAdvice(checked: Array<[number, number[]]>, hinted: Array<[number, number[]]>): StuckAdvice;
}
export interface StuckAdvice {
  status: "ok" | "done" | "unavailable";
  sphere: number; total_spheres: number; open_checks: number;
  games: Array<{ slot: number; checks: number }>;
  items: Array<{ finder: number; receiver: number; item_id: number; hinted: boolean; location_id: number | null }>;
}
export interface PickerApi {
  setName(slot: number, name: string): void;
  setSlotStatus(slot: number, checked: number[], missing: number[] | null, hinted: number[]): void;
  markUnverified(slot: number): void;
  setScoutResults(items: NetworkItem[]): void;
  plan(request: HintRequest): PickPlan;
  planWithIndex(request: HintRequest, index: IndexApi): PickPlan;
  scoutPlan(request: HintRequest): ScoutPlan | null;
  pick(request: HintRequest, seed: number): PickResult;
  pickWithIndex(request: HintRequest, index: IndexApi, seed: number): PickResult;
}
export interface MinesweeperApi {
  reveal(x: number, y: number): void;
  toggleFlag(x: number, y: number): void;
  chord(x: number, y: number): void;
  status(): number; // 0 playing, 1 won, 2 lost
  cells(): Uint8Array;
  width(): number;
  height(): number;
  flagsLeft(): number;
  /** Debug: every mine, empty until the first reveal places them. */
  mines(): Uint32Array;
}
export interface MemoryApi {
  flip(i: number): void; resolve(): void; needsResolve(): boolean;
  cells(): Uint8Array; face(i: number): number; cols(): number; rows(): number;
  misses(): number; maxMisses(): number; status(): number;
  /** Debug: every face, hidden or not. */
  allFaces(): Uint8Array;
}
export interface LightsOutApi {
  press(i: number): void; cells(): Uint8Array; size(): number; presses(): number; status(): number;
  /** Debug: the fewest cells to press. */
  solution(): Uint32Array;
}
export interface SlidingApi {
  slide(i: number): boolean; cells(): Uint8Array; size(): number; moves(): number; status(): number;
  /** Debug: tile numbers to slide, in order (valid, not the shortest). */
  solution(): Uint8Array;
}
export interface SimonApi {
  pattern(): Uint8Array; input(pad: number): number; round(): number; target(): number; status(): number;
  /** Debug: the whole pattern. */
  full(): Uint8Array;
  /** Debug: the pad that is correct next, or -1 once the game is over. */
  nextPad(): number;
}

export interface KlondikeApi {
  draw(): boolean; moveCards(from: number, to: number, count: number): boolean; canMove(from: number, to: number, count: number): boolean;
  toFoundation(from: number): number; pile(id: number): Uint8Array; hidden(id: number): number;
  stockLen(): number; drawCount(): number; passesLeft(): number; moves(): number; status(): number;
}
export interface SnakeApi {
  turn(dir: number): void; tick(): void; cells(): Uint8Array; width(): number; height(): number;
  score(): number; target(): number; status(): number;
}
export interface KnightApi {
  jump(to: number): boolean; undo(): boolean; order(): Uint16Array; legal(): Uint32Array;
  current(): number; stuck(): boolean; size(): number; steps(): number; status(): number;
  /** Debug: a full tour that starts with as much of your path as can be finished. */
  tour(): Uint32Array;
}

export interface ChessPuzzleApi {
  board(): Uint8Array; whiteToMove(): boolean; legalTargets(from: number): Uint32Array;
  tryMove(from: number, to: number, promo: number): number; triesLeft(): number; inCheck(): boolean;
  lastFrom(): number; lastTo(): number; status(): number;
  fen(): string;
  /** Debug: every mating move as flat (from, to, promo) triples. */
  solutions(): Uint32Array;
}
export interface ChessGameApi {
  board(): Uint8Array; legalTargets(from: number): Uint32Array; play(from: number, to: number, promo: number): number;
  bot(): number; resign(): void; playerToMove(): boolean; inCheck(): boolean;
  fen(): string; botMove(from: number, to: number, promo: number): number; legalMoves(): Uint32Array;
  lastFrom(): number; lastTo(): number; status(): number;
}

export interface PartyApi {
  applyReceived(itemIds: number[]): number[];
  isOpen(slot: number): boolean;
  view(): PartyView;
}

export interface CoreModule {
  coreVersion(): string;
  connectPacket(name: string, password: string | undefined, uuid: string, major: number, minor: number, tags: string[], itemsHandling: number, slotData: boolean): string;
  getDataPackagePacket(games: string[]): string;
  scoutsPacket(ids: number[], createAsHint: number): string;
  scoutBatchCount(idCount: number): number;
  getPacket(keys: string[]): string;
  setNotifyPacket(keys: string[]): string;
  locationChecksPacket(ids: number[]): string;
  statusUpdatePacket(status: number): string;
  sayPacket(text: string): string;
  hintsKey(team: number, slot: number): string;
  Store: new () => StoreApi;
  Room: new () => RoomApi;
  Index: {
    fromZip(bytes: Uint8Array): IndexApi;
    fromZipSpoiler(bytes: Uint8Array, seedName: string, store: StoreApi, slots: unknown): IndexApi;
  };
  Picker: new (connectedSlot: number) => PickerApi;
  Minesweeper: new (level: number, seed: number) => MinesweeperApi;
  Memory: new (level: number, seed: number) => MemoryApi;
  LightsOut: new (level: number, seed: number) => LightsOutApi;
  Sliding: new (level: number, seed: number) => SlidingApi;
  Simon: new (level: number, seed: number) => SimonApi;
  Klondike: new (level: number, seed: number) => KlondikeApi;
  Snake: new (level: number, seed: number) => SnakeApi;
  Knight: new (level: number, seed: number) => KnightApi;
  ChessPuzzle: new (level: number, seed: number) => ChessPuzzleApi;
  ChessGame: new (level: number, seed: number) => ChessGameApi;
  Party: { fromSlotData(json: string): PartyApi };
}
