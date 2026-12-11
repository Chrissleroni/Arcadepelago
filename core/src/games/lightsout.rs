//! Lights Out: pressing a cell toggles it and its four neighbours; switch every light off.

use crate::rng::Rng;

/// Board edge per level 0..=3.
pub fn size(level: u8) -> usize {
    match level {
        0 => 4,
        1 => 5,
        2 => 6,
        _ => 7,
    }
}

#[derive(Debug, Clone)]
pub struct LightsOut {
    n: usize,
    on: Vec<bool>,
    presses: u32,
}

impl LightsOut {
    /// Always solvable: it starts from all-off and applies random presses.
    pub fn new(level: u8, seed: u32) -> Self {
        let n = size(level);
        let mut g = LightsOut { n, on: vec![false; n * n], presses: 0 };
        let mut rng = Rng::new(seed as u64 ^ 0x4c49_4748);
        loop {
            for i in 0..n * n {
                if rng.below(2) == 1 {
                    g.toggle_cross(i);
                }
            }
            if g.on.iter().any(|x| *x) {
                break;
            }
        }
        g
    }

    pub fn size(&self) -> usize { self.n }
    pub fn presses(&self) -> u32 { self.presses }

    fn toggle_cross(&mut self, i: usize) {
        let (x, y) = ((i % self.n) as isize, (i / self.n) as isize);
        for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx >= 0 && ny >= 0 && (nx as usize) < self.n && (ny as usize) < self.n {
                let j = ny as usize * self.n + nx as usize;
                self.on[j] = !self.on[j];
            }
        }
    }

    pub fn press(&mut self, i: usize) {
        if i < self.on.len() && !self.won() {
            self.toggle_cross(i);
            self.presses += 1;
        }
    }

    pub fn won(&self) -> bool {
        self.on.iter().all(|x| !*x)
    }

    /// 1 = light on, 0 = off.
    pub fn cells(&self) -> Vec<u8> {
        self.on.iter().map(|x| *x as u8).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_scrambled() {
        for level in 0..4 {
            assert!(!LightsOut::new(level, 1).won());
        }
    }

    #[test]
    fn a_press_twice_undoes_itself() {
        let mut g = LightsOut::new(1, 4);
        let before = g.cells();
        g.press(12);
        assert_ne!(g.cells(), before);
        g.press(12);
        assert_eq!(g.cells(), before);
    }

    #[test]
    fn corner_press_toggles_three_cells() {
        let mut g = LightsOut { n: 4, on: vec![false; 16], presses: 0 };
        g.on[15] = true; // a light elsewhere so the game is not already won
        g.press(0);
        assert_eq!(g.cells().iter().filter(|c| **c == 1).count(), 4); // 3 from the corner + the far one
    }

    #[test]
    fn always_solvable_by_construction() {
        // Replaying the scramble would solve it; check by brute force on 3x3-sized subproblem via Gaussian-free search:
        // pressing every cell that was toggled an odd number of times in construction solves it. Re-derive with the same rng.
        for seed in 0..20u32 {
            let level = 0;
            let n = size(level);
            let mut rng = Rng::new(seed as u64 ^ 0x4c49_4748);
            let mut presses = vec![false; n * n];
            let mut solver = LightsOut { n, on: vec![false; n * n], presses: 0 };
            loop {
                for (i, press) in presses.iter_mut().enumerate() {
                    if rng.below(2) == 1 {
                        *press = !*press;
                        solver.toggle_cross(i);
                    }
                }
                if solver.on.iter().any(|x| *x) {
                    break;
                }
            }
            let mut g = LightsOut::new(level, seed);
            assert_eq!(g.cells(), solver.cells());
            // `presses` here only covers the final accepted batch; earlier rejected batches left the board all-off, so they cancel.
            for (i, p) in presses.iter().enumerate() {
                if *p {
                    g.press(i);
                }
            }
            assert!(g.won(), "seed {seed}");
        }
    }
}
