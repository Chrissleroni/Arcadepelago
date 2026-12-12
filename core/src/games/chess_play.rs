//! Play a full game of chess against the arcade bot. The player is always white; there is no clock.

use super::chess::*;
use super::chess_bot;
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
    Lost = 2,
    Draw = 3,
}

/// Bit flags describing a move that was played, for sounds and messages.
pub const CAPTURE: u8 = 2;
pub const CHECK: u8 = 4;
pub const MATE: u8 = 8;
pub const PLAYED: u8 = 1;

#[derive(Debug, Clone)]
pub struct ChessGame {
    pos: Position,
    seen: Vec<u64>,
    level: u8,
    rng: Rng,
    status: Status,
    last: Option<(u8, u8)>,
}

impl ChessGame {
    pub fn new(level: u8, seed: u32) -> Self {
        let pos = Position::start();
        ChessGame { seen: vec![pos.key()], pos, level, rng: Rng::new(seed as u64 ^ 0x4348_4553), status: Status::Playing, last: None }
    }

    pub fn status(&self) -> Status { self.status }
    pub fn position(&self) -> &Position { &self.pos }
    pub fn last(&self) -> Option<(u8, u8)> { self.last }
    pub fn player_to_move(&self) -> bool { self.status == Status::Playing && self.pos.white }

    pub fn resign(&mut self) {
        if self.status == Status::Playing {
            self.status = Status::Lost;
        }
    }

    fn apply(&mut self, m: Move) -> u8 {
        let mover_white = self.pos.white;
        let mut flags = PLAYED;
        if self.pos.is_capture(m) {
            flags |= CAPTURE;
        }
        self.pos.make(m);
        self.last = Some((m.from, m.to));
        self.seen.push(self.pos.key());
        let no_moves = self.pos.legal_moves().is_empty();
        if self.pos.in_check() {
            flags |= CHECK;
        }
        if no_moves {
            if self.pos.in_check() {
                flags |= MATE;
                self.status = if mover_white { Status::Won } else { Status::Lost };
            } else {
                self.status = Status::Draw;
            }
        } else {
            let key = self.pos.key();
            let reps = self.seen.iter().filter(|&&k| k == key).count();
            if self.pos.insufficient_material() || self.pos.half >= 100 || reps >= 3 {
                self.status = Status::Draw;
            }
        }
        flags
    }

    /// The player's move. Returns the flags, or 0 when it is not legal (or not the player's turn).
    pub fn play(&mut self, from: u8, to: u8, promo: u8) -> u8 {
        if !self.player_to_move() {
            return 0;
        }
        match self.pos.find(from, to, promo) {
            Some(m) => self.apply(m),
            None => 0,
        }
    }

    /// Plays a move chosen by an outside engine for the bot side. Returns the flags, or 0 if it is not the bot's turn
    /// or the move is not legal (the caller can then fall back to `bot`).
    pub fn bot_move(&mut self, from: u8, to: u8, promo: u8) -> u8 {
        if self.status != Status::Playing || self.pos.white {
            return 0;
        }
        match self.pos.find(from, to, promo) {
            Some(m) => self.apply(m),
            None => 0,
        }
    }

    /// Every legal move of the side to move as (from, to) pairs, for callers that pick moves themselves.
    pub fn legal_pairs(&self) -> Vec<(u8, u8)> {
        let mut v: Vec<(u8, u8)> = self.pos.legal_moves().into_iter().map(|m| (m.from, m.to)).collect();
        v.dedup();
        v
    }

    /// The bot's reply. Returns the flags, or 0 when it is not the bot's turn.
    pub fn bot(&mut self) -> u8 {
        if self.status != Status::Playing || self.pos.white {
            return 0;
        }
        match chess_bot::choose(&self.pos, self.level, &mut self.rng) {
            Some(m) => self.apply(m),
            None => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_moves_first_and_the_bot_answers() {
        let mut g = ChessGame::new(1, 3);
        assert_eq!(g.bot(), 0, "bot cannot move on white's turn");
        assert_eq!(g.play(12, 28, 0) & PLAYED, PLAYED); // e2e4
        assert!(!g.player_to_move());
        assert_eq!(g.play(11, 27, 0), 0, "not the player's turn");
        assert_eq!(g.bot() & PLAYED, PLAYED);
        assert!(g.player_to_move());
        assert!(g.last().is_some());
    }

    #[test]
    fn an_outside_engines_move_is_applied_only_for_the_bot_and_only_if_legal() {
        let mut g = ChessGame::new(0, 1);
        assert_eq!(g.bot_move(52, 36, 0), 0, "not the bot's turn yet");
        g.play(12, 28, 0);
        assert_eq!(g.bot_move(52, 20, 0), 0, "a pawn cannot jump back");
        assert_eq!(g.bot_move(52, 36, 0) & PLAYED, PLAYED); // e7e5
        assert!(g.player_to_move());
        assert_eq!(g.legal_pairs().len(), 29);
    }

    #[test]
    fn illegal_moves_are_refused_without_changing_anything() {
        let mut g = ChessGame::new(0, 1);
        assert_eq!(g.play(12, 36, 0), 0);
        assert_eq!(g.position(), &Position::start());
    }

    #[test]
    fn scholars_mate_by_the_player_is_a_win() {
        let mut g = ChessGame::new(0, 1);
        g.pos = Position::from_fen("r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 2 3").unwrap();
        let flags = g.play(39, 53, 0); // Qh5xf7#
        assert_eq!(flags & MATE, MATE);
        assert_eq!(flags & CAPTURE, CAPTURE);
        assert_eq!(g.status(), Status::Won);
        assert_eq!(g.play(0, 0, 0), 0);
    }

    #[test]
    fn the_bot_mating_the_player_is_a_loss() {
        let mut g = ChessGame::new(3, 1);
        g.pos = Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR b KQkq - 1 3").unwrap();
        g.pos.white = false;
        let flags = g.bot();
        assert_eq!(flags & MATE, MATE);
        assert_eq!(g.status(), Status::Lost);
    }

    #[test]
    fn stalemate_and_dead_positions_are_draws() {
        let mut g = ChessGame::new(0, 1);
        g.pos = Position::from_fen("7k/8/5K2/6Q1/8/8/8/8 w - - 0 1").unwrap();
        g.play(38, 46, 0); // Qg5-g6 leaves black without a move
        assert_eq!(g.status(), Status::Draw);
        let mut h = ChessGame::new(0, 1);
        h.pos = Position::from_fen("7k/8/8/8/8/8/1q6/K7 w - - 0 1").unwrap();
        h.play(0, 9, 0); // Kxb2 leaves bare kings
        assert_eq!(h.status(), Status::Draw);
    }

    #[test]
    fn resigning_loses_and_threefold_repetition_draws() {
        let mut g = ChessGame::new(0, 1);
        g.resign();
        assert_eq!(g.status(), Status::Lost);
        let mut r = ChessGame::new(0, 1);
        r.pos = Position::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        r.seen = vec![r.pos.key()];
        for _ in 0..2 {
            r.play(4, 5, 0); // Kf1
            r.pos.white = false;
            r.apply(Move { from: 60, to: 61, promo: 0 }); // Kf8
            r.play(5, 4, 0); // Ke1
            r.pos.white = false;
            r.apply(Move { from: 61, to: 60, promo: 0 }); // Ke8
        }
        assert_eq!(r.status(), Status::Draw);
    }

    #[test]
    fn a_whole_bot_game_ends_without_illegal_moves() {
        // Both sides driven by the weakest level to be sure the loop always makes progress and stays legal.
        let mut g = ChessGame::new(0, 11);
        for _ in 0..400 {
            if g.status() != Status::Playing {
                break;
            }
            let ms = g.pos.legal_moves();
            let mv = ms[(g.rng.below(ms.len() as u64)) as usize];
            if g.pos.white {
                assert_ne!(g.play(mv.from, mv.to, mv.promo), 0);
            } else {
                assert_ne!(g.bot(), 0);
            }
        }
    }
}
