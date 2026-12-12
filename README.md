# Hint Arcade

A static browser arcade for friends playing an Archipelago multiworld. Win a minigame, earn a hint:
random, random progression, or a hint you choose (an item for a friend, or a location). Plus **PartyLock**,
an apworld that locks whole slots behind unlock items, balanced per player if you have more than one game so nobody sits idle.

* `core/`: Rust (`arcade-core`, compiled to WASM): protocol, room state, spoiler/multidata parsing, target picking, minesweeper, PartyLock state. No I/O.
* `web/`: Vite + Preact + TypeScript. Moves strings between the WebSocket and the core and draws the UI.
* `apworld/partylock/`: the PartyLock world (Python), with `apworld/tests/`.

## Run it
```
cargo test --manifest-path core/Cargo.toml
cargo install wasm-pack --locked
wasm-pack build core --release --target web --out-dir ../web/pkg --out-name arcade_core
cd web && npm ci && npm test && npm run dev
```
Push to GitHub with Pages set to "GitHub Actions"; `.github/workflows/ci.yml` tests, builds and deploys.
Nothing server-side: the site only talks to your Archipelago server from the visitor's browser.

## Things to know
* **https needs wss.** A github.io page cannot open `ws://` to a plain server (mixed content). `archipelago.gg` works. For a self-hosted `ws://` server, open the page from `http://localhost`, or put TLS in front.
* **Honor system.** Hints are real server hints (created with `LocationScouts` `create_as_hint=2`, free of hint points), but nothing stops anyone reading the spoiler.
* **Spoiler zip.** Optional. Loaded in the browser and parsed by the Rust core (multidata first, spoiler log as fallback); it never leaves the page. It enables "choose an item".
* **PartyLock side tab.** Optional, minimised by default; open it, enter the PartyLock slot name and connect. It shows who has what unlocked, lets you claim the gift locations, and report goal complete (`StatusUpdate` 30, still to be verified on a live server).
* Hints for another player's location are created through a short connection as that slot; if that fails you get a local-only result and a "Copy for Discord" line.

## PartyLock YAML
```yaml
name: Party
game: PartyLock
PartyLock:
  slot_owners:
    Alex: [Alex_Checks, Alex_Yacht]
    Sam: [Sam_Bump, Sam_Quest]
  starting_unlocked_per_owner: 1
  multiple_unlock_copies: false   # true places several copies in different worlds
  unlock_item_copies: 2
  key_depth_min_percent: 0        # how early unlock items may sit in a world
  key_depth_max_percent: 40       # lower = earlier, evener unlocks
  max_keys_per_world: 2
  placement_attempts: 300
```
Install: zip `apworld/partylock` as `partylock.apworld` (CI does it) into Archipelago's `custom_worlds`.
Every non-PartyLock slot must be listed under exactly one owner. Only one PartyLock slot per multiworld.

## Credits
PartyLock is inspired by SlotLock (gjgfuj/SlotLock). No SlotLock code was copied and its license was not checked; if you
reuse any of its code, check its license and credit it.


## Games and levels

Pick a game on the home screen (choice is remembered). Each game has four levels: easy = one random hint, medium = one random progression hint, hard = a chosen item or location, expert = three random hints for one win.

| Game | Easy | Medium | Hard | Expert |
|---|---|---|---|---|
| Minesweeper | 9x9 | 16x16 | 30x16 | 30x24 |
| Memory match | 4x4 | 6x6 | 8x6 | 8x8 |
| Lights Out | 4x4 | 5x5 | 6x6 | 7x7 |
| Sliding puzzle | 3x3 | 4x4 | 5x5 | 6x6 |
| Simon | 5 | 8 | 12 | 16 |
| Solitaire (Klondike) | draw 1 | draw 3 | draw 1, 3 redeals | draw 3, 3 redeals |
| Snake | 8 apples | 15 | 25 | 40 |
| Knight's tour | 6x6 | 8x8 | 10x10 | 12x12 |
| Mate in one | easy | medium | hard | expert |
| Chess vs bot | under 400 | 400-800 | up to 1200 | above 1200 |

Grid games keep one cell size (the 9x9 Minesweeper size). Use the -/+ buttons (or Ctrl + mouse wheel) to zoom; big boards scroll.

To add a game: engine in `core/src/games/`, binding in `core/src/wasm.rs`, view in `web/src/ui/games/`, one line in `registry.ts`.

## PartyLock completion checks

Finishing a game gives one check per unlock copy (5 copies = 5 checks), claimed from the PartyLock panel with "Mark complete" (honor system, only offered for unlocked games). "Claim gifts" leaves these alone. Items in these locations are non-progression; the matching "Completion Token" filler items are added to the item pool so the counts balance.

Solitaire deals are random, so a few cannot be won; use New board. The knight's tour boards are even-sided, where a tour exists from every start, so a dead end is always fixable with Undo.

## Chess

Mate in one puzzles are generated from random games (so no puzzle database is shipped); difficulty is judged from the kind of mating move (queen and rook mates are easy, quiet knight and pawn mates and discovered checks are hard). Any move that checkmates solves it, and you have a limited number of wrong tries (5, 4, 3, 2).

Chess vs bot is a full game as white with no clock, against Stockfish.js (the lite single-threaded build, 1.7 MB, loaded only when a chess game starts, run in a Web Worker). The rules and game state stay in the Rust core; Stockfish only picks the bot's move. If Stockfish cannot start, the built-in engine answers instead and the game says so.

Four levels, weakened with recipes measured by `tools/calibrate_sf.py` (gaps are Elo on Stockfish's own scale, not human ratings):

| Level | Recipe | Measured |
|---|---|---|
| Beginner | 3 moves in 4 random, rest Stockfish at skill 0, 1 node | far below Casual (at least about 600 Elo) |
| Casual | 1 move in 4 random, rest Stockfish at skill 0, 1 node | about 300 to 500 below Club |
| Club | Stockfish UCI_Elo 1320 (its lowest rated setting), 1000 nodes | the reference |
| Strong | Stockfish UCI_Elo 1800, 3000 nodes | about 400 to 700 above Club |

Stockfish cannot be limited below 1320, so the two lower levels mix in random moves; how those compare with human rating bands is not known. Stockfish is GPL-3.0, so the site that ships it has to be published under a GPL-compatible licence (the repo is public, which provides the source). The engine files are copied from the `stockfish` npm package into `web/public/stockfish` by `npm run stockfish`, which `npm run dev` and `npm run build` run for you.

## Sound and drag and drop

All sounds are synthesised with the Web Audio API (no audio files, nothing to license); the speaker button in the header mutes them and the choice is remembered. Solitaire cards and chess pieces can be dragged with mouse, finger or pen, and tapping a piece or card and then its destination still works.