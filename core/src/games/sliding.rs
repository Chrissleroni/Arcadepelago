//! Sliding puzzle: slide tiles into the blank until they read 1..n*n-1 in order.

use crate::rng::Rng;

pub fn size(level: u8) -> usize {
    match level {
        0 => 3,
        1 => 4,
        2 => 5,
        _ => 6,
    }
}

#[derive(Debug, Clone)]
pub struct Sliding {
    n: usize,
    tiles: Vec<u8>, // 0 is the blank
    moves: u32,
    /// Where the blank was before each move still standing (a move that undoes the last one cancels it).
    trail: Vec<usize>,
}

impl Sliding {
    /// Scrambles by random legal moves from the solved board, so it is always solvable.
    pub fn new(level: u8, seed: u32) -> Self {
        let n = size(level);
        let mut tiles: Vec<u8> = (1..(n * n) as u8).collect();
        tiles.push(0);
        let mut g = Sliding { n, tiles, moves: 0, trail: Vec::new() };
        let mut rng = Rng::new(seed as u64 ^ 0x534c_4944);
        let mut last = usize::MAX;
        for _ in 0..(n * n * 40) {
            let blank = g.blank();
            let opts: Vec<usize> = g.neighbours(blank).into_iter().filter(|j| *j != last).collect();
            let j = *rng.pick(&opts).unwrap();
            g.tiles.swap(blank, j);
            g.trail.push(blank);
            last = blank;
        }
        if g.won() {
            let blank = g.blank();
            let j = g.neighbours(blank)[0];
            g.tiles.swap(blank, j);
            g.trail.push(blank);
        }
        g
    }

    pub fn size(&self) -> usize { self.n }
    pub fn moves(&self) -> u32 { self.moves }

    fn blank(&self) -> usize {
        self.tiles.iter().position(|t| *t == 0).unwrap()
    }

    fn neighbours(&self, i: usize) -> Vec<usize> {
        let (x, y) = (i % self.n, i / self.n);
        let mut v = Vec::new();
        if x > 0 { v.push(i - 1); }
        if x + 1 < self.n { v.push(i + 1); }
        if y > 0 { v.push(i - self.n); }
        if y + 1 < self.n { v.push(i + self.n); }
        v
    }

    /// Slides the tile at `i` into the blank if they touch. Returns whether it moved.
    pub fn slide(&mut self, i: usize) -> bool {
        if i >= self.tiles.len() || self.won() {
            return false;
        }
        let blank = self.blank();
        if self.neighbours(blank).contains(&i) {
            self.tiles.swap(blank, i);
            if self.trail.last() == Some(&i) {
                self.trail.pop();
            } else {
                self.trail.push(blank);
            }
            self.moves += 1;
            true
        } else {
            false
        }
    }

    pub fn won(&self) -> bool {
        let last = self.tiles.len() - 1;
        self.tiles[..last].iter().enumerate().all(|(i, t)| *t as usize == i + 1) && self.tiles[last] == 0
    }

    pub fn cells(&self) -> Vec<u8> {
        self.tiles.clone()
    }

    /// Tile numbers to slide, in order, that solve the board from here. It undoes the scramble (and
    /// your own moves), so it always works but is not the shortest. Debug use only.
    pub fn solution(&self) -> Vec<u8> {
        let mut t = self.tiles.clone();
        let mut out = Vec::with_capacity(self.trail.len());
        for &pos in self.trail.iter().rev() {
            let blank = t.iter().position(|x| *x == 0).expect("a blank exists");
            out.push(t[pos]);
            t.swap(blank, pos);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solution_solves_even_after_the_player_wanders() {
        for level in 0..4 {
            let mut g = Sliding::new(level, 11);
            // wander: slide whatever touches the blank, in a fixed pattern, then undo some of it
            for k in 0..30 {
                let blank = g.blank();
                let ns = g.neighbours(blank);
                g.slide(ns[k % ns.len()]);
            }
            let sol = g.solution();
            let mut played = g.clone();
            for tile in sol {
                let at = played.cells().iter().position(|t| *t == tile).unwrap();
                assert!(played.slide(at), "tile {tile} must touch the blank");
            }
            assert!(played.won(), "level {level}");
        }
    }

    #[test]
    fn scrambled_but_a_permutation() {
        for level in 0..4 {
            let g = Sliding::new(level, 7);
            assert!(!g.won());
            let mut t = g.cells();
            t.sort();
            assert_eq!(t, (0..(g.size() * g.size()) as u8).collect::<Vec<_>>());
        }
    }

    #[test]
    fn only_tiles_next_to_the_blank_move() {
        let mut g = Sliding::new(0, 3);
        let blank = g.blank();
        let far = (0..9).find(|i| *i != blank && !g.neighbours(blank).contains(i)).unwrap();
        assert!(!g.slide(far));
        let near = g.neighbours(blank)[0];
        assert!(g.slide(near));
        assert_eq!(g.moves(), 1);
    }

    #[test]
    fn can_be_solved_by_undoing_the_scramble() {
        // Greedy check on 3x3: BFS finds a solution, proving solvability.
        use std::collections::{HashSet, VecDeque};
        for seed in 0..5u32 {
            let g = Sliding::new(0, seed);
            let mut seen = HashSet::new();
            let mut q = VecDeque::new();
            seen.insert(g.tiles.clone());
            q.push_back(g);
            let mut solved = false;
            while let Some(s) = q.pop_front() {
                if s.won() {
                    solved = true;
                    break;
                }
                for j in s.neighbours(s.blank()) {
                    let mut n = s.clone();
                    let b = n.blank();
                    n.tiles.swap(b, j);
                    if seen.insert(n.tiles.clone()) {
                        q.push_back(n);
                    }
                }
            }
            assert!(solved, "seed {seed}");
        }
    }
}
