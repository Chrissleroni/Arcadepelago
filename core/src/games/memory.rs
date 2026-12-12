//! Memory match: flip two cards at a time, find every pair before running out of misses.

use crate::rng::Rng;

pub const HIDDEN: u8 = 0;
pub const UP: u8 = 1;
pub const MATCHED: u8 = 2;
pub const NO_FACE: u8 = 255;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
    Lost = 2,
}

/// (columns, rows, allowed misses) per level 0..=3.
pub fn preset(level: u8) -> (usize, usize, u32) {
    match level {
        0 => (4, 4, 12),
        1 => (6, 6, 28),
        2 => (8, 6, 36),
        _ => (8, 8, 48),
    }
}

#[derive(Debug, Clone)]
pub struct Memory {
    cols: usize,
    rows: usize,
    faces: Vec<u8>,
    state: Vec<u8>,
    up: Vec<usize>,
    misses: u32,
    max_misses: u32,
}

impl Memory {
    pub fn new(level: u8, seed: u32) -> Self {
        let (cols, rows, max_misses) = preset(level);
        let pairs = cols * rows / 2;
        let mut faces: Vec<u8> = (0..pairs).flat_map(|f| [f as u8, f as u8]).collect();
        Rng::new(seed as u64 ^ 0x4d45_4d4f).shuffle(&mut faces);
        Memory { cols, rows, faces, state: vec![HIDDEN; cols * rows], up: Vec::new(), misses: 0, max_misses }
    }

    pub fn cols(&self) -> usize { self.cols }
    pub fn rows(&self) -> usize { self.rows }
    pub fn misses(&self) -> u32 { self.misses }
    pub fn max_misses(&self) -> u32 { self.max_misses }

    pub fn status(&self) -> Status {
        if self.state.iter().all(|s| *s == MATCHED) {
            Status::Won
        } else if self.misses > self.max_misses {
            Status::Lost
        } else {
            Status::Playing
        }
    }

    /// True while two unmatched cards are face up and `resolve` must be called (after a short pause in the UI).
    pub fn needs_resolve(&self) -> bool {
        self.up.len() == 2
    }

    /// Flips a card. Ignored while a mismatch is showing, on a matched card, or when the game is over.
    pub fn flip(&mut self, i: usize) {
        if i >= self.state.len() || self.status() != Status::Playing || self.up.len() >= 2 || self.state[i] != HIDDEN {
            return;
        }
        self.state[i] = UP;
        self.up.push(i);
        if self.up.len() == 2 {
            let (a, b) = (self.up[0], self.up[1]);
            if self.faces[a] == self.faces[b] {
                self.state[a] = MATCHED;
                self.state[b] = MATCHED;
                self.up.clear();
            } else {
                self.misses += 1;
            }
        }
    }

    /// Turns a showing mismatch face down again.
    pub fn resolve(&mut self) {
        if self.up.len() == 2 {
            for i in self.up.drain(..) {
                self.state[i] = HIDDEN;
            }
        }
    }

    pub fn cells(&self) -> Vec<u8> {
        self.state.clone()
    }

    /// Every face, hidden or not. Debug use only (the console command `arcade.answer()`).
    pub fn all_faces(&self) -> Vec<u8> {
        self.faces.clone()
    }

    /// The face of a card, or `NO_FACE` while it is face down, so hidden cards cannot be read from outside.
    pub fn face(&self, i: usize) -> u8 {
        match self.state.get(i) {
            Some(&s) if s != HIDDEN => self.faces[i],
            _ => NO_FACE,
        }
    }

    #[cfg(test)]
    fn find_pair(&self) -> (usize, usize) {
        for a in 0..self.faces.len() {
            for b in a + 1..self.faces.len() {
                if self.faces[a] == self.faces[b] {
                    return (a, b);
                }
            }
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_appears_exactly_twice() {
        for level in 0..4 {
            let m = Memory::new(level, 5);
            let mut count = vec![0; m.cols * m.rows / 2];
            for &f in &m.faces {
                count[f as usize] += 1;
            }
            assert!(count.iter().all(|c| *c == 2), "level {level}");
        }
    }

    #[test]
    fn hidden_faces_are_not_exposed() {
        let m = Memory::new(0, 1);
        assert!((0..16).all(|i| m.face(i) == NO_FACE));
    }

    #[test]
    fn a_match_stays_up_and_a_miss_needs_resolve() {
        let mut m = Memory::new(0, 3);
        let (a, b) = m.find_pair();
        m.flip(a);
        m.flip(b);
        assert_eq!(m.cells()[a], MATCHED);
        assert!(!m.needs_resolve());
        let other = (0..16).find(|i| m.state[*i] == HIDDEN).unwrap();
        let other2 = (0..16).find(|i| m.state[*i] == HIDDEN && m.faces[*i] != m.faces[other]).unwrap();
        m.flip(other);
        m.flip(other2);
        assert!(m.needs_resolve());
        assert_eq!(m.misses(), 1);
        let third = (0..16).find(|i| m.state[*i] == HIDDEN).unwrap();
        m.flip(third); // ignored while a mismatch is showing
        assert_eq!(m.state[third], HIDDEN);
        m.resolve();
        assert_eq!(m.state[other], HIDDEN);
    }

    #[test]
    fn solving_every_pair_wins_and_too_many_misses_lose() {
        let mut m = Memory::new(0, 9);
        for f in 0..8u8 {
            let idx: Vec<usize> = (0..16).filter(|i| m.faces[*i] == f).collect();
            m.flip(idx[0]);
            m.flip(idx[1]);
        }
        assert_eq!(m.status(), Status::Won);

        let mut m = Memory::new(0, 9);
        let (a, _) = m.find_pair();
        let b = (0..16).find(|i| m.faces[*i] != m.faces[a]).unwrap();
        for _ in 0..=m.max_misses() {
            m.flip(a);
            m.flip(b);
            m.resolve();
        }
        assert_eq!(m.status(), Status::Lost);
        m.flip(a);
        assert_eq!(m.state[a], HIDDEN, "no moves after losing");
    }
}
