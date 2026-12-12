//! Minigame engines. Each is pure rules and state; it uses only `rng` from the rest of the crate
//! and never reads the clock. Timers and drawing live in the web view.
//!
//! Every engine takes a `level` 0..=3: 0 easy (random hint), 1 medium (random progression hint),
//! 2 hard (chosen hint), 3 expert (three random hints).

pub mod chess;
pub mod chess_bot;
pub mod chess_play;
pub mod chess_puzzle;
pub mod klondike;
pub mod knight;
pub mod lightsout;
pub mod memory;
pub mod minesweeper;
pub mod simon;
pub mod snake;
pub mod sliding;
