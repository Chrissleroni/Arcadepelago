//! Klondike solitaire. Cards are 0..52: rank = c % 13 (0 = ace .. 12 = king), suit = c / 13.
//! Suits 0 and 2 are black, 1 and 3 are red. Deals are random, so a few cannot be won.
//!
//! Piles are addressed by id: 0 waste, 1..=4 foundations (foundation i holds suit i - 1),
//! 5..=11 tableau columns. Face-down cards never leave the engine: `pile` returns face-up cards only.

use crate::rng::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing = 0,
    Won = 1,
}

/// (cards per draw, passes through the stock; None = unlimited) per level 0..=3.
pub fn rules(level: u8) -> (usize, Option<u32>) {
    match level {
        0 => (1, None),
        1 => (3, None),
        2 => (1, Some(3)),
        _ => (3, Some(3)),
    }
}

pub const WASTE: usize = 0;
pub const FOUNDATION_0: usize = 1;
pub const TABLEAU_0: usize = 5;
pub const PILES: usize = 12;

pub fn rank(c: u8) -> u8 { c % 13 }
pub fn suit(c: u8) -> u8 { c / 13 }
fn red(c: u8) -> bool { suit(c) % 2 == 1 }

#[derive(Debug, Clone)]
pub struct Klondike {
    stock: Vec<u8>, // draw from the end
    waste: Vec<u8>, // top is the last
    found: [Vec<u8>; 4],
    tab: [Vec<u8>; 7],
    down: [usize; 7], // how many cards at the bottom of each column are face down
    draw: usize,
    passes: Option<u32>,
    passes_used: u32,
    moves: u32,
}

impl Klondike {
    pub fn new(level: u8, seed: u32) -> Self {
        let mut deck: Vec<u8> = (0..52).collect();
        Rng::new(seed as u64 ^ 0x4b4c_4f4e).shuffle(&mut deck);
        let mut tab: [Vec<u8>; 7] = Default::default();
        let mut down = [0usize; 7];
        for (i, col) in tab.iter_mut().enumerate() {
            for _ in 0..=i {
                col.push(deck.pop().expect("52 cards cover the deal"));
            }
            down[i] = i;
        }
        let (draw, passes) = rules(level);
        Klondike { stock: deck, waste: Vec::new(), found: Default::default(), tab, down, draw, passes, passes_used: 0, moves: 0 }
    }

    pub fn status(&self) -> Status {
        if self.found.iter().all(|f| f.len() == 13) { Status::Won } else { Status::Playing }
    }
    pub fn moves(&self) -> u32 { self.moves }
    pub fn stock_len(&self) -> usize { self.stock.len() }
    pub fn draw_count(&self) -> usize { self.draw }
    /// Redeals still allowed; None when unlimited.
    pub fn passes_left(&self) -> Option<u32> { self.passes.map(|p| p.saturating_sub(self.passes_used)) }

    /// Face-up cards of a pile, bottom to top.
    pub fn pile(&self, id: usize) -> Vec<u8> {
        match id {
            WASTE => self.waste.clone(),
            1..=4 => self.found[id - 1].clone(),
            5..=11 => self.tab[id - TABLEAU_0][self.down[id - TABLEAU_0]..].to_vec(),
            _ => Vec::new(),
        }
    }

    /// Number of face-down cards in a pile (only tableau columns have any).
    pub fn hidden(&self, id: usize) -> usize {
        if (5..=11).contains(&id) { self.down[id - TABLEAU_0] } else { 0 }
    }

    /// Turn over the next cards from the stock; with an empty stock, flip the waste back (if passes allow).
    pub fn draw(&mut self) -> bool {
        if self.status() == Status::Won {
            return false;
        }
        if self.stock.is_empty() {
            if self.waste.is_empty() || self.passes_left() == Some(0) {
                return false;
            }
            self.stock = self.waste.drain(..).rev().collect();
            self.passes_used += 1;
        } else {
            for _ in 0..self.draw {
                match self.stock.pop() {
                    Some(c) => self.waste.push(c),
                    None => break,
                }
            }
        }
        self.moves += 1;
        true
    }

    fn top(&self, id: usize) -> Option<u8> {
        match id {
            WASTE => self.waste.last().copied(),
            1..=4 => self.found[id - 1].last().copied(),
            5..=11 => {
                let col = &self.tab[id - TABLEAU_0];
                (col.len() > self.down[id - TABLEAU_0]).then(|| *col.last().expect("non-empty"))
            }
            _ => None,
        }
    }

    /// The face-up run that would move if `count` cards were taken from `from`.
    fn run(&self, from: usize, count: usize) -> Option<&[u8]> {
        if count == 0 {
            return None;
        }
        match from {
            WASTE | 1..=4 if count == 1 => {
                let v = if from == WASTE { &self.waste } else { &self.found[from - 1] };
                v.last().map(std::slice::from_ref)
            }
            5..=11 => {
                let i = from - TABLEAU_0;
                let up = self.tab[i].len() - self.down[i];
                (count <= up).then(|| &self.tab[i][self.tab[i].len() - count..])
            }
            _ => None,
        }
    }

    pub fn can_move(&self, from: usize, to: usize, count: usize) -> bool {
        if self.status() == Status::Won || from == to {
            return false;
        }
        let Some(run) = self.run(from, count) else { return false };
        let lead = run[0];
        match to {
            1..=4 => count == 1 && suit(lead) as usize == to - 1 && rank(lead) as usize == self.found[to - 1].len(),
            5..=11 => match self.top(to) {
                None => self.tab[to - TABLEAU_0].is_empty() && rank(lead) == 12,
                Some(t) => rank(t) == rank(lead) + 1 && red(t) != red(lead),
            },
            _ => false,
        }
    }

    pub fn move_cards(&mut self, from: usize, to: usize, count: usize) -> bool {
        if !self.can_move(from, to, count) {
            return false;
        }
        let cards: Vec<u8> = match from {
            WASTE => vec![self.waste.pop().expect("checked")],
            1..=4 => vec![self.found[from - 1].pop().expect("checked")],
            _ => {
                let col = &mut self.tab[from - TABLEAU_0];
                let at = col.len() - count;
                col.split_off(at)
            }
        };
        if to <= 4 {
            self.found[to - 1].extend(cards);
        } else {
            self.tab[to - TABLEAU_0].extend(cards);
        }
        if (5..=11).contains(&from) {
            let i = from - TABLEAU_0;
            if !self.tab[i].is_empty() && self.down[i] == self.tab[i].len() {
                self.down[i] -= 1; // the card that was under the run turns face up
            }
        }
        self.moves += 1;
        true
    }

    /// Send the top card of a pile to its foundation if it fits. Returns the foundation id used.
    pub fn to_foundation(&mut self, from: usize) -> Option<usize> {
        let c = self.top(from)?;
        if from == suit(c) as usize + 1 {
            return None; // already on its own foundation
        }
        let to = suit(c) as usize + 1;
        self.move_cards(from, to, 1).then_some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// c(rank, suit)
    fn c(r: u8, s: u8) -> u8 { s * 13 + r }

    fn empty() -> Klondike {
        let mut k = Klondike::new(0, 1);
        k.stock.clear();
        k.waste.clear();
        k.found = Default::default();
        k.tab = Default::default();
        k.down = [0; 7];
        k
    }

    #[test]
    fn deal_is_a_full_deck_with_the_classic_shape() {
        let k = Klondike::new(0, 7);
        let mut all: Vec<u8> = k.stock.clone();
        for (i, col) in k.tab.iter().enumerate() {
            assert_eq!(col.len(), i + 1);
            assert_eq!(k.hidden(5 + i), i);
            assert_eq!(k.pile(5 + i).len(), 1);
            all.extend(col);
        }
        assert_eq!(k.stock.len(), 24);
        all.sort();
        assert_eq!(all, (0..52).collect::<Vec<u8>>());
    }

    #[test]
    fn pile_never_shows_face_down_cards() {
        let k = Klondike::new(0, 7);
        for i in 0..7 {
            assert_eq!(k.pile(5 + i), vec![*k.tab[i].last().unwrap()]);
        }
    }

    #[test]
    fn draw_one_and_three() {
        let mut a = Klondike::new(0, 2);
        a.draw();
        assert_eq!((a.waste.len(), a.stock.len()), (1, 23));
        let mut b = Klondike::new(1, 2);
        b.draw();
        assert_eq!((b.waste.len(), b.stock.len()), (3, 21));
    }

    #[test]
    fn recycling_and_limited_passes() {
        let mut k = Klondike::new(2, 3); // draw 1, 3 passes
        for _ in 0..24 {
            assert!(k.draw());
        }
        assert!(k.stock.is_empty());
        for pass in 1..=3 {
            assert!(k.draw(), "recycle {pass}"); // flips the waste back
            assert_eq!(k.stock.len(), 24);
            for _ in 0..24 {
                k.draw();
            }
        }
        assert_eq!(k.passes_left(), Some(0));
        assert!(!k.draw());
        let mut u = Klondike::new(0, 3);
        for _ in 0..200 {
            u.draw();
        }
        assert_eq!(u.passes_left(), None);
    }

    #[test]
    fn recycling_keeps_the_original_draw_order() {
        let mut k = Klondike::new(0, 4);
        let first = *k.stock.last().unwrap();
        for _ in 0..24 {
            k.draw();
        }
        assert_eq!(k.waste.len(), 24);
        assert!(k.draw()); // the recycle
        assert_eq!(*k.stock.last().unwrap(), first);
    }

    #[test]
    fn tableau_needs_alternating_colour_and_descending_rank() {
        let mut k = empty();
        k.tab[0] = vec![c(6, 0)]; // 7 of spades (black)
        k.tab[1] = vec![c(5, 1)]; // 6 of hearts (red) fits
        k.tab[2] = vec![c(5, 2)]; // 6 of clubs (black) does not
        assert!(k.can_move(6, 5, 1));
        assert!(!k.can_move(7, 5, 1));
        assert!(k.move_cards(6, 5, 1));
        assert_eq!(k.pile(5), vec![c(6, 0), c(5, 1)]);
        assert!(k.tab[1].is_empty());
    }

    #[test]
    fn only_kings_fill_an_empty_column() {
        let mut k = empty();
        k.tab[0] = vec![c(11, 0)];
        k.tab[1] = vec![c(12, 1)];
        assert!(!k.can_move(5, 6 + 1, 1)); // queen to the empty column 3
        assert!(k.can_move(6, 5 + 2, 1)); // king is fine
    }

    #[test]
    fn runs_move_together_and_the_card_below_flips() {
        let mut k = empty();
        k.tab[0] = vec![c(0, 3), c(7, 0), c(6, 1), c(5, 2)]; // 1 hidden ace, then 8s,7h,6c face up
        k.down[0] = 1;
        k.tab[1] = vec![c(8, 1)]; // 9 of hearts
        assert!(!k.can_move(5, 6, 4)); // 4 cards includes a face-down one
        assert!(k.can_move(5, 6, 3)); // 8s on 9h
        assert!(k.move_cards(5, 6, 3));
        assert_eq!(k.pile(6).len(), 4);
        assert_eq!(k.hidden(5), 0);
        assert_eq!(k.pile(5), vec![c(0, 3)]); // the ace flipped
    }

    #[test]
    fn foundations_build_by_suit_from_the_ace() {
        let mut k = empty();
        k.waste = vec![c(1, 1), c(0, 1)]; // top is the ace of hearts
        k.tab[0] = vec![c(1, 0)];
        assert!(!k.can_move(WASTE, 1, 1)); // hearts do not go on the spades foundation
        assert!(!k.can_move(5, 1, 1)); // 2 of spades needs the ace first
        assert_eq!(k.to_foundation(WASTE), Some(2));
        assert_eq!(k.to_foundation(WASTE), Some(2)); // the 2 of hearts follows
        assert_eq!(k.found[1], vec![c(0, 1), c(1, 1)]);
    }

    #[test]
    fn cards_can_come_back_from_a_foundation() {
        let mut k = empty();
        k.found[0] = vec![c(0, 0), c(1, 0)];
        k.tab[0] = vec![c(2, 1)]; // 3 of hearts
        assert!(k.move_cards(1, 5, 1)); // 2 of spades onto it
        assert_eq!(k.found[0].len(), 1);
    }

    #[test]
    fn winning_needs_all_four_suits() {
        let mut k = empty();
        for s in 0..4u8 {
            k.found[s as usize] = (0..13).map(|r| c(r, s)).collect();
        }
        assert_eq!(k.status(), Status::Won);
        assert!(!k.draw());
        assert!(!k.move_cards(1, 5, 1));
    }
}
