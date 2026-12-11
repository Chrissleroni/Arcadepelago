//! Minigame engines. Each is pure rules and state; it uses only `rng` from the rest of the crate
//! and never reads the clock. Timers and drawing live in the web view.

pub mod minesweeper;
