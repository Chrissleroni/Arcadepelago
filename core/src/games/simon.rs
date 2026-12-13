//! Simon: watch a growing pattern of coloured pads and repeat it back without a mistake.

use crate::rng::Rng;

pub const PADS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
    Lost = 2,
}

/// Pattern length to reach per level 0..=3.
pub fn target(level: u8) -> usize {
    match level {
        0 => 5,
        1 => 8,
        2 => 12,
        _ => 16,
    }
}

#[derive(Debug, Clone)]
pub struct Simon {
    seq: Vec<u8>,
    round: usize, // how many pads of `seq` the current round shows
    pos: usize,   // how many the player has repeated this round
    status: Status,
}

/// Result of one `input`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Correct = 0,
    RoundDone = 1,
    Wrong = 2,
    Ignored = 3,
}

impl Simon {
    pub fn new(level: u8, seed: u32) -> Self {
        let mut rng = Rng::new(seed as u64 ^ 0x5349_4d4f);
        let seq = (0..target(level)).map(|_| rng.below(PADS as u64) as u8).collect();
        Simon { seq, round: 1, pos: 0, status: Status::Playing }
    }

    pub fn status(&self) -> Status { self.status }
    pub fn round(&self) -> usize { self.round }
    pub fn target(&self) -> usize { self.seq.len() }

    /// The pads to play back for the current round (a prefix only; the rest stays inside).
    pub fn pattern(&self) -> Vec<u8> {
        self.seq[..self.round].to_vec()
    }

    /// The whole pattern, including rounds not shown yet. Debug use only.
    pub fn full(&self) -> Vec<u8> {
        self.seq.clone()
    }

    /// The pad that is correct next, or none once the game is over. Debug use only.
    pub fn next_pad(&self) -> Option<u8> {
        (self.status == Status::Playing).then(|| self.seq[self.pos])
    }

    pub fn input(&mut self, pad: u8) -> Input {
        if self.status != Status::Playing || pad >= PADS {
            return Input::Ignored;
        }
        if self.seq[self.pos] != pad {
            self.status = Status::Lost;
            return Input::Wrong;
        }
        self.pos += 1;
        if self.pos == self.round {
            if self.round == self.seq.len() {
                self.status = Status::Won;
            } else {
                self.round += 1;
                self.pos = 0;
            }
            Input::RoundDone
        } else {
            Input::Correct
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_pad_follows_the_player_through_each_round() {
        let mut g = Simon::new(0, 4);
        let seq = g.full();
        for round in 1..=seq.len() {
            for pad in &seq[..round] {
                assert_eq!(g.next_pad(), Some(*pad));
                g.input(*pad);
            }
        }
        assert_eq!(g.next_pad(), None); // won
    }

    #[test]
    fn pattern_only_reveals_the_current_round() {
        let g = Simon::new(1, 2);
        assert_eq!(g.pattern().len(), 1);
        assert_eq!(g.target(), 8);
    }

    #[test]
    fn playing_it_back_correctly_wins() {
        let mut g = Simon::new(0, 11);
        loop {
            let p = g.pattern();
            let mut last = Input::Correct;
            for pad in p {
                last = g.input(pad);
            }
            assert_eq!(last, Input::RoundDone);
            if g.status() == Status::Won {
                break;
            }
        }
        assert_eq!(g.round(), 5);
    }

    #[test]
    fn a_wrong_pad_loses_and_ends_input() {
        let mut g = Simon::new(0, 4);
        let right = g.pattern()[0];
        assert_eq!(g.input((right + 1) % PADS), Input::Wrong);
        assert_eq!(g.status(), Status::Lost);
        assert_eq!(g.input(right), Input::Ignored);
    }

    #[test]
    fn deterministic_per_seed() {
        assert_eq!(Simon::new(2, 9).seq, Simon::new(2, 9).seq);
        assert_ne!(Simon::new(2, 9).seq, Simon::new(2, 10).seq);
    }
}
