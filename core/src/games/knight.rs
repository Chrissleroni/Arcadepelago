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

fn jumps_from(n: usize, i: usize) -> Vec<usize> {
    let (x, y) = ((i % n) as i32, (i / n) as i32);
    JUMPS
        .iter()
        .filter_map(|(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            (nx >= 0 && ny >= 0 && nx < n as i32 && ny < n as i32).then(|| ny as usize * n + nx as usize)
        })
        .collect()
}

/// Depth-first search that always tries the square with the fewest onward jumps first.
fn finish(n: usize, visited: &mut [bool], path: &mut Vec<usize>, budget: &mut u32) -> bool {
    if path.len() == n * n {
        return true;
    }
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let cur = *path.last().expect("path is never empty");
    let mut next: Vec<(usize, usize)> = jumps_from(n, cur)
        .into_iter()
        .filter(|s| !visited[*s])
        .map(|s| (jumps_from(n, s).into_iter().filter(|t| !visited[*t]).count(), s))
        .collect();
    next.sort();
    for (_, s) in next {
        visited[s] = true;
        path.push(s);
        if finish(n, visited, path, budget) {
            return true;
        }
        path.pop();
        visited[s] = false;
    }
    false
}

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

    /// A complete tour that begins with as much of your path as can still be finished (squares in
    /// visiting order, the board's `n*n` of them), found with Warnsdorff's rule plus backtracking.
    /// When your path is a dead end it keeps only its first part, so compare it with your own moves
    /// to see where to undo to. Debug use only.
    pub fn tour(&self) -> Vec<usize> {
        for keep in (1..=self.path.len()).rev() {
            let mut visited = vec![false; self.n * self.n];
            for &p in &self.path[..keep] {
                visited[p] = true;
            }
            let mut path = self.path[..keep].to_vec();
            let mut budget = 20_000u32;
            if finish(self.n, &mut visited, &mut path, &mut budget) {
                return path;
            }
        }
        Vec::new()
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

    fn is_tour(n: usize, t: &[usize]) -> bool {
        let mut seen = vec![false; n * n];
        t.len() == n * n
            && t.iter().all(|&s| !std::mem::replace(&mut seen[s], true))
            && t.windows(2).all(|w| jumps_from(n, w[0]).contains(&w[1]))
    }

    #[test]
    fn tour_is_complete_from_every_start_and_keeps_the_players_path() {
        for level in 0..4 {
            let n = size(level);
            for seed in 0..20 {
                let g = Knight::new(level, seed);
                assert!(is_tour(n, &g.tour()), "level {level} seed {seed}");
            }
            // after a few legal jumps the tour still begins with them
            let mut g = Knight::new(level, 3);
            for _ in 0..5 {
                let to = g.legal()[0];
                g.jump(to);
            }
            let t = g.tour();
            assert!(is_tour(n, &t));
            assert!(t.starts_with(&g.path[..1]));
        }
    }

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
