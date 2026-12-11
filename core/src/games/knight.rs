//! Knight's tour: visit every square of the board exactly once with chess knight moves.
//! Boards are even-sided (6, 8, 10, 12), where a tour exists from every starting square, so a stuck
//! position is always a mistake that `undo` can fix.

use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
}

pub fn size(level: u8) -> usize {
    match level {
        0 => 6,
        1 => 8,
        2 => 10,
        _ => 12,
    }
}

const JUMPS: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];

#[derive(Debug, Clone)]
pub struct Knight {
    n: usize,
    path: Vec<usize>, // squares in visiting order; the last one holds the knight
    order: Vec<u16>,  // 0 = unvisited, otherwise the step number (1 = start)
}

impl Knight {
    pub fn new(level: u8, seed: u32) -> Self {
        let n = size(level);
        let mut rng = Rng::new(seed as u64 ^ 0x4b4e_4947);
        let start = rng.below((n * n) as u64) as usize;
        let mut order = vec![0u16; n * n];
        order[start] = 1;
        Knight { n, path: vec![start], order }
    }

    pub fn size(&self) -> usize { self.n }
    pub fn steps(&self) -> usize { self.path.len() }
    pub fn current(&self) -> usize { *self.path.last().expect("path is never empty") }
    pub fn order(&self) -> &[u16] { &self.order }

    pub fn status(&self) -> Status {
        if self.path.len() == self.n * self.n { Status::Won } else { Status::Playing }
    }

    /// Unvisited squares the knight can jump to now.
    pub fn legal(&self) -> Vec<usize> {
        if self.status() == Status::Won {
            return Vec::new();
        }
        let cur = self.current();
        let (x, y) = ((cur % self.n) as i32, (cur / self.n) as i32);
        JUMPS
            .iter()
            .filter_map(|(dx, dy)| {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= self.n as i32 || ny >= self.n as i32 {
                    return None;
                }
                let i = ny as usize * self.n + nx as usize;
                (self.order[i] == 0).then_some(i)
            })
            .collect()
    }

    /// True when the knight is on a square with no way out and the board is not full.
    pub fn stuck(&self) -> bool {
        self.status() == Status::Playing && self.legal().is_empty()
    }

    pub fn jump(&mut self, to: usize) -> bool {
        if !self.legal().contains(&to) {
            return false;
        }
        self.path.push(to);
        self.order[to] = self.path.len() as u16;
        true
    }

    /// Take back the last jump. The starting square cannot be undone.
    pub fn undo(&mut self) -> bool {
        if self.path.len() <= 1 {
            return false;
        }
        let last = self.path.pop().expect("checked above");
        self.order[last] = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_moves_are_knight_shaped_and_unvisited() {
        let mut k = Knight::new(0, 3);
        for &m in &k.legal() {
            let (a, b) = (k.current(), m);
            let (dx, dy) = ((a % 6) as i32 - (b % 6) as i32, (a / 6) as i32 - (b / 6) as i32);
            assert_eq!(dx.abs() * dy.abs(), 2);
        }
        let first = k.legal()[0];
        assert!(k.jump(first));
        assert!(!k.legal().contains(&k.path[0])); // cannot go back to a visited square
        assert!(!k.jump(k.current())); // not a knight move
    }

    #[test]
    fn undo_restores_the_square() {
        let mut k = Knight::new(1, 9);
        let before = k.legal();
        let m = before[0];
        k.jump(m);
        assert_eq!(k.order()[m], 2);
        assert!(k.undo());
        assert_eq!(k.order()[m], 0);
        assert_eq!(k.legal(), before);
        assert!(!k.undo()); // start stays
    }

    /// Warnsdorff's rule finds a tour on 6x6 from most starts; walking one proves the win condition.
    #[test]
    fn a_full_tour_wins() {
        for seed in 0..40 {
            let mut k = Knight::new(0, seed);
            loop {
                let mut moves = k.legal();
                if moves.is_empty() {
                    break;
                }
                // fewest onward moves first
                moves.sort_by_key(|&m| {
                    let mut c = k.clone();
                    c.jump(m);
                    c.legal().len()
                });
                k.jump(moves[0]);
            }
            if k.status() == Status::Won {
                assert_eq!(k.steps(), 36);
                assert!(k.legal().is_empty());
                assert!(!k.stuck());
                return;
            }
        }
        panic!("Warnsdorff should complete a 6x6 tour from at least one of 40 starts");
    }

    #[test]
    fn a_dead_end_is_reported_as_stuck() {
        let mut k = Knight::new(0, 5);
        // walk greedily the wrong way (most onward moves first) until stuck or won
        loop {
            let mut moves = k.legal();
            if moves.is_empty() {
                break;
            }
            moves.sort_by_key(|&m| {
                let mut c = k.clone();
                c.jump(m);
                std::cmp::Reverse(c.legal().len())
            });
            k.jump(moves[0]);
        }
        if k.status() == Status::Playing {
            assert!(k.stuck());
            assert!(k.undo());
            assert!(!k.stuck() || k.steps() > 1);
        }
    }

    #[test]
    fn sizes_are_even() {
        for l in 0..4 {
            assert_eq!(size(l) % 2, 0);
        }
    }
}
