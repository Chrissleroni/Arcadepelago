# Hint Arcade

A static browser arcade for friends playing an Archipelago multiworld. Win a minigame, earn a hint:
random, random progression, or a hint you choose (an item for a friend, or a location). Plus **PartyLock**,
an apworld that locks whole slots behind unlock items, balanced per human so nobody sits idle.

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

Grid games keep one cell size (the 9x9 Minesweeper size). Use the -/+ buttons (or Ctrl + mouse wheel) to zoom; big boards scroll.

To add a game: engine in `core/src/games/`, binding in `core/src/wasm.rs`, view in `web/src/ui/games/`, one line in `registry.ts`.

## PartyLock completion checks

Finishing a game gives one check per unlock copy (5 copies = 5 checks), claimed from the PartyLock panel with "Mark complete" (honor system, only offered for unlocked games). "Claim gifts" leaves these alone. Items in these locations are non-progression; the matching "Completion Token" filler items are added to the item pool so the counts balance.

Solitaire deals are random, so a few cannot be won; use New board. The knight's tour boards are even-sided, where a tour exists from every start, so a dead end is always fixable with Undo.