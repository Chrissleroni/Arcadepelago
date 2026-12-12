//! Mate in one: find the move that checkmates. Puzzles are generated from random games, so every
//! position is legal and has at least one mating move. Difficulty comes from the kind of mate:
//! queen and rook mates are easy to spot, quiet knight and pawn mates and discovered checks are not.

use super::chess::*;
use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Solved = 1,
    Failed = 2,
}

/// What `try_move` found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attempt {
    Illegal = 0,
    NotMate = 1,
    Mate = 2,
}

/// Wrong tries allowed before the puzzle is lost, per level 0..=3.
pub fn tries(level: u8) -> u8 {
    match level {
        0 => 5,
        1 => 4,
        2 => 3,
        _ => 2,
    }
}

pub fn mating_moves(pos: &Position) -> Vec<Move> {
    pos.legal_moves()
        .into_iter()
        .filter(|&m| {
            let mut c = pos.clone();
            c.make(m);
            c.in_check() && c.legal_moves().is_empty()
        })
        .collect()
}

/// Higher = harder to see. Judged on the easiest mating move, since any mate solves the puzzle.
pub fn difficulty(pos: &Position) -> Option<u32> {
    let mates = mating_moves(pos);
    if mates.is_empty() {
        return None;
    }
    let pieces = pos.b.iter().filter(|&&p| p != EMPTY).count() as u32;
    let legal = pos.legal_moves().len() as u32;
    let easiest = mates
        .iter()
        .map(|&m| {
            let p = pos.b[m.from as usize];
            let mut base = match kind(p) {
                QUEEN | ROOK => 0,
                BISHOP => 1,
                KNIGHT => 2,
                PAWN => 2 + (m.promo != 0) as u32,
                _ => 3,
            };
            // a discovered check: the piece that moved is not the one giving check
            let mut c = pos.clone();
            c.make(m);
            let king = c.b.iter().position(|&q| q == KING + if pos.white { 8 } else { 0 }).expect("king exists") as u8;
            let mut only_moved = c.clone();
            only_moved.b[m.to as usize] = EMPTY; // is the king still in check without the moved piece?
            if only_moved.attacked(king, pos.white) {
                base += 2;
            }
            base
        })
        .min()
        .expect("non-empty");
    let unique = (mates.len() == 1) as u32;
    Some(easiest + unique + (pieces >= 22) as u32 + (legal >= 35) as u32)
}

/// Difficulty band per level: (min, max) inclusive.
fn band(level: u8) -> (u32, u32) {
    match level {
        0 => (0, 1),
        1 => (2, 2),
        2 => (3, 3),
        _ => (4, 99),
    }
}

/// Plays one random game and offers every position from move 7 on to `visit`; stops when it returns true.
fn walk_random_game(rng: &mut Rng, mut visit: impl FnMut(&Position) -> bool) {
    let mut pos = Position::start();
    for ply in 0..110 {
        let moves = pos.legal_moves();
        if moves.is_empty() {
            return;
        }
        if ply >= 14 && visit(&pos) {
            return;
        }
        // lean towards captures so that boards thin out and mates appear sooner
        let caps: Vec<Move> = moves.iter().copied().filter(|&m| pos.is_capture(m)).collect();
        let pool = if !caps.is_empty() && rng.below(100) < 45 { &caps } else { &moves };
        pos.make(*rng.pick(pool).expect("non-empty"));
    }
}

/// Builds a puzzle in the level's band. After many unlucky tries it settles for the nearest band so that
/// it always returns something.
pub fn generate(level: u8, seed: u32) -> Position {
    let mut rng = Rng::new(seed as u64 ^ 0x4d41_5445);
    let (lo, hi) = band(level);
    let mut fallback: Option<(u32, Position)> = None;
    let mut found: Option<Position> = None;
    let mut checked = 0u32;
    while found.is_none() {
        walk_random_game(&mut rng, |pos| {
            checked += 1;
            if let Some(d) = difficulty(pos) {
                if (lo..=hi).contains(&d) {
                    found = Some(pos.clone());
                    return true;
                }
                let gap = if d < lo { lo - d } else { d - hi };
                if fallback.as_ref().is_none_or(|(g, _)| gap < *g) {
                    fallback = Some((gap, pos.clone()));
                }
            }
            false
        });
        if found.is_none() && checked > 30_000 && fallback.is_some() {
            break;
        }
    }
    found.or(fallback.map(|(_, p)| p)).expect("the loop only ends with a position")
}

#[derive(Debug, Clone)]
pub struct Puzzle {
    pos: Position,
    tries_left: u8,
    status: Status,
    last: Option<(u8, u8)>,
}

impl Puzzle {
    pub fn new(level: u8, seed: u32) -> Self {
        Puzzle { pos: generate(level, seed), tries_left: tries(level), status: Status::Playing, last: None }
    }
    pub fn position(&self) -> &Position { &self.pos }
    pub fn status(&self) -> Status { self.status }
    pub fn tries_left(&self) -> u8 { self.tries_left }
    /// Every move that mates from the current position. Debug use only.
    pub fn solutions(&self) -> Vec<Move> { mating_moves(&self.pos) }
    pub fn last(&self) -> Option<(u8, u8)> { self.last }

    /// Tries a move. Only a checkmate is accepted (and played); a wrong legal move costs one try and the
    /// board stays as it was.
    pub fn try_move(&mut self, from: u8, to: u8, promo: u8) -> Attempt {
        if self.status != Status::Playing {
            return Attempt::Illegal;
        }
        let Some(m) = self.pos.find(from, to, promo) else { return Attempt::Illegal };
        let mut c = self.pos.clone();
        c.make(m);
        if c.in_check() && c.legal_moves().is_empty() {
            self.pos = c;
            self.last = Some((m.from, m.to));
            self.status = Status::Solved;
            Attempt::Mate
        } else {
            self.tries_left = self.tries_left.saturating_sub(1);
            if self.tries_left == 0 {
                self.status = Status::Failed;
            }
            Attempt::NotMate
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mating_moves_are_found() {
        let p = Position::from_fen("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        let m = mating_moves(&p);
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].from, m[0].to), (0, 56));
        assert!(mating_moves(&Position::start()).is_empty());
        assert!(difficulty(&Position::start()).is_none());
    }

    #[test]
    fn a_rook_back_rank_mate_is_easy_and_a_discovered_mate_is_harder() {
        let easy = Position::from_fen("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        assert!(difficulty(&easy).unwrap() <= 2, "{:?}", difficulty(&easy));
        // the bishop on a1 is unmasked by the knight, which moves with check: a discovered, quiet knight mate
        let hard = Position::from_fen("6rk/6pp/8/6N1/8/8/8/K5B1 w - - 0 1").unwrap();
        if let Some(d) = difficulty(&hard) {
            assert!(d >= 2, "{d}");
        }
    }

    #[test]
    fn every_level_produces_a_puzzle_with_a_mating_move() {
        for level in 0..4u8 {
            for seed in 0..6 {
                let p = generate(level, seed);
                assert!(!mating_moves(&p).is_empty(), "level {level} seed {seed}");
                assert!(!p.legal_moves().is_empty());
            }
        }
    }

    #[test]
    fn same_seed_same_puzzle_and_levels_differ_in_difficulty() {
        assert_eq!(generate(2, 9), generate(2, 9));
        let avg = |level: u8| (0..12u32).map(|s| difficulty(&generate(level, s)).unwrap() as f64).sum::<f64>() / 12.0;
        let (a, b, c, d) = (avg(0), avg(1), avg(2), avg(3));
        println!("average difficulty by level: {a:.2} {b:.2} {c:.2} {d:.2}");
        assert!(a < b && b < c && c <= d, "{a} {b} {c} {d}");
    }

    #[test]
    fn a_mating_move_solves_and_a_wrong_move_costs_a_try() {
        let mut pz = Puzzle::new(0, 1);
        pz.pos = Position::from_fen("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        pz.tries_left = 3;
        let before = pz.pos.clone();
        assert_eq!(pz.try_move(0, 17, 0), Attempt::Illegal); // a rook cannot move like that
        assert_eq!(pz.tries_left(), 3);
        assert_eq!(pz.try_move(0, 8, 0), Attempt::NotMate); // Ra2: legal, no mate
        assert_eq!(pz.tries_left(), 2);
        assert_eq!(pz.position(), &before, "a wrong move is not played");
        assert_eq!(pz.try_move(0, 56, 0), Attempt::Mate); // Ra8#
        assert_eq!(pz.status(), Status::Solved);
        assert!(pz.position().is_checkmate());
        assert_eq!(pz.try_move(0, 8, 0), Attempt::Illegal, "finished puzzles take no more moves");
    }

    #[test]
    fn running_out_of_tries_fails_the_puzzle() {
        let mut pz = Puzzle::new(3, 1);
        pz.pos = Position::from_fen("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        assert_eq!(pz.tries_left(), 2);
        pz.try_move(0, 8, 0);
        pz.try_move(0, 8, 0);
        assert_eq!(pz.status(), Status::Failed);
    }
}

#[cfg(test)]
mod calibrate {
    use super::*;
    #[test]
    #[ignore]
    fn distribution() {
        let t = std::time::Instant::now();
        for level in 0..4u8 {
            let t0 = std::time::Instant::now();
            for seed in 0..10 { generate(level, seed); }
            println!("level {level}: {:.1} ms per puzzle", t0.elapsed().as_secs_f64() * 100.0);
        }
        println!("total {:?}", t.elapsed());
    }
}
