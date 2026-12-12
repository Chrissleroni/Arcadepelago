//! Minesweeper engine. Mines are placed after the first reveal, so the first click is always safe.

use crate::rng::Rng;
use std::collections::VecDeque;

pub const CELL_HIDDEN: u8 = 9;
pub const CELL_FLAGGED: u8 = 10;
pub const CELL_MINE: u8 = 11;
pub const CELL_EXPLODED: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
    Lost = 2,
}

/// (width, height, mines) for tier 0, 1, 2.
pub fn preset(tier: u8) -> (usize, usize, usize) {
    match tier {
        0 => (9, 9, 10),
        1 => (16, 16, 40),
        2 => (30, 16, 99),
        _ => (30, 24, 150),
    }
}

#[derive(Debug, Clone)]
pub struct Board {
    w: usize,
    h: usize,
    mine_count: usize,
    mine: Vec<bool>,
    revealed: Vec<bool>,
    flagged: Vec<bool>,
    placed: bool,
    status: Status,
    exploded: Option<usize>,
    rng: Rng,
}

impl Board {
    pub fn new(tier: u8, seed: u32) -> Self {
        let (w, h, mines) = preset(tier);
        Self::with_size(w, h, mines, seed)
    }

    pub fn with_size(w: usize, h: usize, mines: usize, seed: u32) -> Self {
        let mine_count = mines.min(w * h - 1);
        Board {
            w,
            h,
            mine_count,
            mine: vec![false; w * h],
            revealed: vec![false; w * h],
            flagged: vec![false; w * h],
            placed: false,
            status: Status::Playing,
            exploded: None,
            rng: Rng::new(seed as u64),
        }
    }

    pub fn width(&self) -> usize {
        self.w
    }
    pub fn height(&self) -> usize {
        self.h
    }
    pub fn status(&self) -> Status {
        self.status
    }

    /// Every mine, or nothing before the first reveal (they are placed then, so the first click is safe).
    /// Debug use: this is what the console command `arcade.answer()` shows.
    pub fn mine_cells(&self) -> Vec<usize> {
        (0..self.w * self.h).filter(|i| self.mine[*i]).collect()
    }

    pub fn flags_left(&self) -> i32 {
        self.mine_count as i32 - self.flagged.iter().filter(|f| **f).count() as i32
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }

    fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (w, h) = (self.w as i64, self.h as i64);
        let (x, y) = ((i % self.w) as i64, (i / self.w) as i64);
        (-1i64..=1).flat_map(move |dy| (-1i64..=1).map(move |dx| (dx, dy))).filter_map(move |(dx, dy)| {
            if dx == 0 && dy == 0 {
                return None;
            }
            let (nx, ny) = (x + dx, y + dy);
            (nx >= 0 && ny >= 0 && nx < w && ny < h).then(|| (ny * w + nx) as usize)
        })
    }

    fn adjacent_mines(&self, i: usize) -> u8 {
        self.neighbours(i).filter(|n| self.mine[*n]).count() as u8
    }

    fn place_mines(&mut self, first: usize) {
        let mut safe: Vec<usize> = self.neighbours(first).collect();
        safe.push(first);
        let mut candidates: Vec<usize> = (0..self.w * self.h).filter(|i| !safe.contains(i)).collect();
        // Too small a board to keep the whole neighbourhood safe: protect only the clicked cell.
        if candidates.len() < self.mine_count {
            candidates = (0..self.w * self.h).filter(|i| *i != first).collect();
        }
        self.rng.shuffle(&mut candidates);
        for i in candidates.into_iter().take(self.mine_count) {
            self.mine[i] = true;
        }
        self.placed = true;
    }

    fn check_win(&mut self) {
        if self.status == Status::Playing && (0..self.w * self.h).all(|i| self.mine[i] || self.revealed[i]) {
            self.status = Status::Won;
        }
    }

    fn lose(&mut self, at: usize) {
        self.status = Status::Lost;
        self.exploded = Some(at);
    }

    pub fn reveal(&mut self, x: usize, y: usize) {
        if self.status != Status::Playing || x >= self.w || y >= self.h {
            return;
        }
        let i = self.idx(x, y);
        if self.flagged[i] || self.revealed[i] {
            return;
        }
        if !self.placed {
            self.place_mines(i);
        }
        self.flood(i);
        self.check_win();
    }

    /// Reveal `start`, spreading through cells with no neighbouring mines. Iterative, so the
    /// WASM stack stays small.
    fn flood(&mut self, start: usize) {
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            if self.revealed[i] || self.flagged[i] {
                continue;
            }
            if self.mine[i] {
                self.revealed[i] = true;
                self.lose(i);
                return;
            }
            self.revealed[i] = true;
            if self.adjacent_mines(i) == 0 {
                queue.extend(self.neighbours(i).filter(|n| !self.revealed[*n] && !self.flagged[*n]));
            }
        }
    }

    pub fn toggle_flag(&mut self, x: usize, y: usize) {
        if self.status != Status::Playing || x >= self.w || y >= self.h {
            return;
        }
        let i = self.idx(x, y);
        if !self.revealed[i] {
            self.flagged[i] = !self.flagged[i];
        }
    }

    /// On a revealed number whose flags match it, reveal all other neighbours.
    pub fn chord(&mut self, x: usize, y: usize) {
        if self.status != Status::Playing || x >= self.w || y >= self.h {
            return;
        }
        let i = self.idx(x, y);
        if !self.revealed[i] {
            return;
        }
        let n = self.adjacent_mines(i);
        if n == 0 || self.neighbours(i).filter(|k| self.flagged[*k]).count() as u8 != n {
            return;
        }
        let targets: Vec<usize> = self.neighbours(i).filter(|k| !self.flagged[*k] && !self.revealed[*k]).collect();
        for k in targets {
            if self.status != Status::Playing {
                break;
            }
            self.flood(k);
        }
        self.check_win();
    }

    /// One byte per cell, row by row: 0 to 8 revealed with that many mines around it,
    /// 9 hidden, 10 flagged, 11 mine (shown after a loss), 12 the mine that exploded.
    pub fn cells(&self) -> Vec<u8> {
        (0..self.w * self.h)
            .map(|i| match self.status {
                Status::Lost if self.exploded == Some(i) => CELL_EXPLODED,
                Status::Lost if self.mine[i] && !self.flagged[i] => CELL_MINE,
                Status::Won if self.mine[i] => CELL_FLAGGED,
                _ if self.revealed[i] => self.adjacent_mines(i),
                _ if self.flagged[i] => CELL_FLAGGED,
                _ => CELL_HIDDEN,
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn is_mine(&self, x: usize, y: usize) -> bool {
        self.mine[self.idx(x, y)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_mines(b: &Board) -> usize {
        b.mine.iter().filter(|m| **m).count()
    }

    #[test]
    fn first_reveal_is_always_safe_with_its_neighbours() {
        for seed in 0..200 {
            let mut b = Board::new(0, seed);
            b.reveal(4, 4);
            assert_eq!(b.status(), Status::Playing, "seed {seed}");
            for (x, y) in [(3, 3), (4, 3), (5, 3), (3, 4), (4, 4), (5, 4), (3, 5), (4, 5), (5, 5)] {
                assert!(!b.is_mine(x, y), "seed {seed} mine near first click");
            }
            assert_eq!(count_mines(&b), 10);
        }
    }

    #[test]
    fn corner_first_click_is_safe_too() {
        for seed in 0..100 {
            let mut b = Board::new(1, seed);
            b.reveal(0, 0);
            assert_eq!(b.status(), Status::Playing);
            assert_eq!(count_mines(&b), 40);
        }
    }

    #[test]
    fn same_seed_same_board() {
        let mut a = Board::new(2, 77);
        let mut b = Board::new(2, 77);
        a.reveal(10, 8);
        b.reveal(10, 8);
        assert_eq!(a.cells(), b.cells());
        let mut c = Board::new(2, 78);
        c.reveal(10, 8);
        assert_ne!(a.cells(), c.cells());
    }

    #[test]
    fn flood_fill_opens_an_empty_region() {
        let mut b = Board::with_size(9, 9, 1, 5);
        b.reveal(4, 4);
        let opened = b.cells().iter().filter(|c| **c <= 8).count();
        assert!(opened > 30, "only {opened} cells opened");
    }

    #[test]
    fn revealing_a_mine_loses_and_shows_the_board() {
        let mut b = Board::new(0, 3);
        b.reveal(4, 4);
        let (mx, my) = (0..81).map(|i| (i % 9, i / 9)).find(|(x, y)| b.is_mine(*x, *y)).unwrap();
        b.reveal(mx, my);
        assert_eq!(b.status(), Status::Lost);
        let cells = b.cells();
        assert_eq!(cells[my * 9 + mx], CELL_EXPLODED);
        assert!(cells.iter().filter(|c| **c == CELL_MINE).count() >= 9);
        // No more input is accepted.
        b.toggle_flag(0, 0);
        assert!(!b.flagged[0]);
    }

    #[test]
    fn revealing_every_safe_cell_wins() {
        let mut b = Board::new(0, 11);
        b.reveal(4, 4);
        for i in 0..81 {
            let (x, y) = (i % 9, i / 9);
            if !b.is_mine(x, y) {
                b.reveal(x, y);
            }
        }
        assert_eq!(b.status(), Status::Won);
        assert!(b.cells().iter().all(|c| *c <= 8 || *c == CELL_FLAGGED));
    }

    #[test]
    fn flags_block_reveal_and_count_down() {
        let mut b = Board::new(0, 2);
        assert_eq!(b.flags_left(), 10);
        b.toggle_flag(0, 0);
        assert_eq!(b.flags_left(), 9);
        b.reveal(0, 0);
        assert_eq!(b.cells()[0], CELL_FLAGGED);
        b.toggle_flag(0, 0);
        assert_eq!(b.flags_left(), 10);
    }

    #[test]
    fn chord_reveals_neighbours_when_flags_match() {
        // Find a revealed number cell next to exactly one mine, flag the mine, then chord.
        let mut b = Board::new(0, 21);
        b.reveal(4, 4);
        let cell = (0..81)
            .map(|i| (i % 9, i / 9))
            .find(|(x, y)| {
                let i = y * 9 + x;
                b.revealed[i] && b.adjacent_mines(i) == 1 && b.neighbours(i).any(|n| !b.revealed[n])
            })
            .expect("a number cell");
        let i = cell.1 * 9 + cell.0;
        let mine = b.neighbours(i).find(|n| b.mine[*n]).unwrap();
        b.toggle_flag(mine % 9, mine / 9);
        b.chord(cell.0, cell.1);
        assert!(b.neighbours(i).all(|n| b.revealed[n] || n == mine));
        assert_eq!(b.status(), Status::Playing);
    }

    #[test]
    fn chord_with_wrong_flag_can_lose() {
        let mut b = Board::new(0, 21);
        b.reveal(4, 4);
        let cell = (0..81)
            .map(|i| (i % 9, i / 9))
            .find(|(x, y)| {
                let i = y * 9 + x;
                b.revealed[i] && b.adjacent_mines(i) == 1 && b.neighbours(i).filter(|n| !b.revealed[*n] && !b.mine[*n]).count() >= 1
            })
            .expect("a number cell");
        let i = cell.1 * 9 + cell.0;
        let wrong = b.neighbours(i).find(|n| !b.revealed[*n] && !b.mine[*n]).unwrap();
        b.toggle_flag(wrong % 9, wrong / 9);
        b.chord(cell.0, cell.1);
        assert_eq!(b.status(), Status::Lost);
    }

    #[test]
    fn presets_match_the_plan() {
        assert_eq!(preset(0), (9, 9, 10));
        assert_eq!(preset(1), (16, 16, 40));
        assert_eq!(preset(2), (30, 16, 99));
    }
}
