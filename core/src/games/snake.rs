//! Snake: steer a snake around a walled grid, eat the target number of apples, never hit a wall or yourself.
//! The engine only advances when `tick` is called, so the web view owns the speed.

use crate::rng::Rng;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
    Lost = 2,
}

/// (width, height, apples to eat) per level 0..=3.
pub fn preset(level: u8) -> (usize, usize, u32) {
    match level {
        0 => (15, 13, 8),
        1 => (17, 15, 15),
        2 => (19, 15, 25),
        _ => (21, 17, 40),
    }
}

/// 0 up, 1 right, 2 down, 3 left.
const STEPS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

pub const EMPTY: u8 = 0;
pub const BODY: u8 = 1;
pub const HEAD: u8 = 2;
pub const APPLE: u8 = 3;

#[derive(Debug, Clone)]
pub struct Snake {
    w: usize,
    h: usize,
    body: VecDeque<usize>, // front = head
    dir: u8,
    queued: VecDeque<u8>, // turns wait for a tick each (at most two), so quick taps can neither skip a step nor reverse
    apple: usize,
    eaten: u32,
    target: u32,
    rng: Rng,
    status: Status,
}

impl Snake {
    pub fn new(level: u8, seed: u32) -> Self {
        let (w, h, target) = preset(level);
        let mut body = VecDeque::new();
        let (cx, cy) = (w / 2, h / 2);
        // three long, heading right
        for i in 0..3 {
            body.push_back(cy * w + cx - i);
        }
        let mut s = Snake { w, h, body, dir: 1, queued: VecDeque::new(), apple: 0, eaten: 0, target, rng: Rng::new(seed as u64 ^ 0x534e_414b), status: Status::Playing };
        s.place_apple();
        s
    }

    fn place_apple(&mut self) {
        let free: Vec<usize> = (0..self.w * self.h).filter(|i| !self.body.contains(i)).collect();
        if let Some(&i) = self.rng.pick(&free) {
            self.apple = i;
        }
    }

    pub fn status(&self) -> Status { self.status }
    pub fn width(&self) -> usize { self.w }
    pub fn height(&self) -> usize { self.h }
    pub fn score(&self) -> u32 { self.eaten }
    pub fn target(&self) -> u32 { self.target }

    /// Queue a turn. Each queued turn is checked against the heading it follows, so the snake can never
    /// turn back onto its neck, even with two quick presses between ticks.
    pub fn turn(&mut self, dir: u8) {
        if dir > 3 || self.queued.len() >= 2 {
            return;
        }
        let last = self.queued.back().copied().unwrap_or(self.dir);
        if dir == last || (dir + 2) % 4 == last {
            return;
        }
        self.queued.push_back(dir);
    }

    /// Advance one step.
    pub fn tick(&mut self) {
        if self.status != Status::Playing {
            return;
        }
        if let Some(d) = self.queued.pop_front() {
            self.dir = d;
        }
        let head = *self.body.front().expect("snake is never empty");
        let (dx, dy) = STEPS[self.dir as usize];
        let (x, y) = ((head % self.w) as i32 + dx, (head / self.w) as i32 + dy);
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            self.status = Status::Lost;
            return;
        }
        let next = y as usize * self.w + x as usize;
        let grows = next == self.apple;
        // the tail moves away this tick unless we grow, so stepping onto it is fine
        let tail = *self.body.back().expect("snake is never empty");
        if self.body.contains(&next) && !(next == tail && !grows) {
            self.status = Status::Lost;
            return;
        }
        self.body.push_front(next);
        if grows {
            self.eaten += 1;
            if self.eaten >= self.target {
                self.status = Status::Won;
                return;
            }
            self.place_apple();
        } else {
            self.body.pop_back();
        }
    }

    pub fn cells(&self) -> Vec<u8> {
        let mut c = vec![EMPTY; self.w * self.h];
        for &i in &self.body {
            c[i] = BODY;
        }
        c[*self.body.front().expect("snake is never empty")] = HEAD;
        if self.status != Status::Won {
            c[self.apple] = APPLE;
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(s: &Snake) -> usize { *s.body.front().unwrap() }

    #[test]
    fn moves_one_cell_per_tick() {
        let mut s = Snake::new(0, 1);
        let h = head(&s);
        s.tick();
        assert_eq!(head(&s), h + 1);
        assert_eq!(s.body.len(), 3);
    }

    #[test]
    fn walls_kill() {
        let mut s = Snake::new(0, 1);
        for _ in 0..40 {
            s.tick();
        }
        assert_eq!(s.status(), Status::Lost);
    }

    #[test]
    fn a_turn_straight_back_is_ignored() {
        let mut s = Snake::new(0, 1); // heading right
        s.turn(3);
        s.tick();
        assert_eq!(s.dir, 1);
        assert_eq!(s.status(), Status::Playing);
    }

    #[test]
    fn two_quick_turns_are_taken_one_per_tick_and_never_reverse() {
        let mut s = Snake::new(0, 1); // heading right
        s.turn(0); // up
        s.turn(3); // left, legal after up
        s.turn(1); // ignored: the queue is full
        s.tick();
        assert_eq!(s.dir, 0);
        s.tick();
        assert_eq!(s.dir, 3);
        assert_eq!(s.status(), Status::Playing);
        // up then straight down is rejected
        let mut t = Snake::new(0, 1);
        t.turn(0);
        t.turn(2);
        assert_eq!(t.queued.len(), 1);
    }

    #[test]
    fn eating_grows_and_scores() {
        let mut s = Snake::new(0, 1);
        s.apple = head(&s) + 1;
        s.tick();
        assert_eq!(s.score(), 1);
        assert_eq!(s.body.len(), 4);
        assert_ne!(s.apple, head(&s));
        assert!(!s.body.contains(&s.apple));
    }

    #[test]
    fn hitting_yourself_loses() {
        let mut s = Snake::new(0, 1);
        s.body = VecDeque::from(vec![10 * s.w + 5, 10 * s.w + 4, 11 * s.w + 4, 11 * s.w + 5, 11 * s.w + 6, 10 * s.w + 6]);
        s.dir = 1; // head at (5,10) moving right to (6,10), which is the tail end: the tail leaves, so safe
        s.apple = 0;
        s.tick();
        assert_eq!(s.status(), Status::Playing);
        // now turn down into the body
        let mut t = Snake::new(0, 1);
        t.body = VecDeque::from(vec![10 * t.w + 5, 10 * t.w + 4, 11 * t.w + 4, 11 * t.w + 5, 12 * t.w + 5, 12 * t.w + 6]);
        t.dir = 1;
        t.apple = 0;
        t.turn(2);
        t.tick();
        assert_eq!(t.status(), Status::Lost);
    }

    #[test]
    fn reaching_the_target_wins() {
        let mut s = Snake::new(0, 1);
        s.target = 1;
        s.apple = head(&s) + 1;
        s.tick();
        assert_eq!(s.status(), Status::Won);
        s.tick(); // ignored after the end
        assert_eq!(s.status(), Status::Won);
    }

    #[test]
    fn apples_never_spawn_on_the_snake_and_cells_show_the_head() {
        let mut s = Snake::new(2, 99);
        for _ in 0..50 {
            s.place_apple();
            assert!(!s.body.contains(&s.apple));
        }
        let c = s.cells();
        assert_eq!(c[head(&s)], HEAD);
        assert_eq!(c.iter().filter(|&&v| v == APPLE).count(), 1);
    }
}
