# Notes

## Verified here
* Multidata (AP 0.6.9): byte 0 version (3), rest zlib, pickle dict with `locations`, `spheres`, `slot_info`, `connect_names`, `seed_name`, ... Parsed by `serde-pickle` with `replace_unresolved_globals()`; matches Python on a real seed (core/tests/fixture.rs).
* PartyLock generated and checked on real seeds: 6 slots, copies off / 2 / 3, early keys, determinism (`apworld/tests/gen_check.py`, needs an Archipelago checkout; set `AP_DIR`).
* Cross-player gating needs `World.collect/remove` overrides that mark the gated players' state stale; without them AP leaves those worlds unreachable.
* `Choice` options cannot be named `random`; PartyLock uses `shuffled`.

## Not verified / blocked
* **wasm32 build**: `static.rust-lang.org` was unreachable (HTTP 403), so the wasm target could not be installed. Core is tested natively; CI builds the wasm. `web` was type-checked and tested against a JS fake of the core, and bundled with a stub (`CORE_STUB=1`). The wasm-bindgen glue (`core/src/wasm.rs`) compiles natively only.
* Not run against a live Archipelago server in a browser: probe connections, hint creation, StatusUpdate 30.
* With fewer open worlds than copies, PartyLock reuses a world for an extra copy.

## Decisions
* Ids are i64 in Rust and plain numbers at the wasm boundary (some ids exceed 2^32; all stay below 2^53).
* No tsify; TS types are hand-written in `web/src/core/types.ts`.
* Unlock items belong to the PartyLock slot, so its gift locations reject progression items.
