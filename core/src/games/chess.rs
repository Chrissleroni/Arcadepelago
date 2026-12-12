//! Chess rules: positions, legal moves, check / mate / draw detection. No search here (see `chess_bot`).
//!
//! Squares are 0..64 with a1 = 0, b1 = 1 .. h1 = 7, a2 = 8 .. h8 = 63 (square = rank * 8 + file).
//! Pieces are bytes: 0 empty, 1..=6 white P N B R Q K, 9..=14 black P N B R Q K
//! (kind = p & 7, colour = p >> 3 with 0 = white).

pub const EMPTY: u8 = 0;
pub const PAWN: u8 = 1;
pub const KNIGHT: u8 = 2;
pub const BISHOP: u8 = 3;
pub const ROOK: u8 = 4;
pub const QUEEN: u8 = 5;
pub const KING: u8 = 6;

pub fn kind(p: u8) -> u8 { p & 7 }
pub fn is_white(p: u8) -> bool { p != EMPTY && p < 8 }
pub fn is_black(p: u8) -> bool { p > 8 }

const WK: u8 = 1;
const WQ: u8 = 2;
const BK: u8 = 4;
const BQ: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    /// 0, or the kind a pawn promotes to (2..=5).
    pub promo: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub b: [u8; 64],
    pub white: bool,
    pub castle: u8,
    pub ep: i8, // the square a pawn may capture onto en passant, or -1
    pub half: u16,
    pub full: u16,
}

const KNIGHT_JUMPS: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const KING_STEPS: [(i8, i8); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const DIAGONALS: [(i8, i8); 4] = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
const STRAIGHTS: [(i8, i8); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

fn step(sq: u8, df: i8, dr: i8) -> Option<u8> {
    let (f, r) = ((sq % 8) as i8 + df, (sq / 8) as i8 + dr);
    ((0..8).contains(&f) && (0..8).contains(&r)).then(|| (r * 8 + f) as u8)
}

impl Position {
    pub fn start() -> Self {
        Self::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").expect("valid start fen")
    }

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("fen needs at least four fields".into());
        }
        let mut b = [EMPTY; 64];
        let ranks: Vec<&str> = parts[0].split('/').collect();
        if ranks.len() != 8 {
            return Err("fen needs eight ranks".into());
        }
        for (i, row) in ranks.iter().enumerate() {
            let rank = 7 - i;
            let mut file = 0usize;
            for ch in row.chars() {
                if let Some(d) = ch.to_digit(10) {
                    file += d as usize;
                } else {
                    let p = match ch.to_ascii_lowercase() {
                        'p' => PAWN,
                        'n' => KNIGHT,
                        'b' => BISHOP,
                        'r' => ROOK,
                        'q' => QUEEN,
                        'k' => KING,
                        _ => return Err(format!("bad piece {ch}")),
                    };
                    if file > 7 {
                        return Err("rank too long".into());
                    }
                    b[rank * 8 + file] = if ch.is_ascii_uppercase() { p } else { p + 8 };
                    file += 1;
                }
            }
            if file != 8 {
                return Err("rank must have eight files".into());
            }
        }
        let white = match parts[1] {
            "w" => true,
            "b" => false,
            _ => return Err("side to move must be w or b".into()),
        };
        let mut castle = 0;
        for ch in parts[2].chars() {
            castle |= match ch {
                'K' => WK,
                'Q' => WQ,
                'k' => BK,
                'q' => BQ,
                _ => 0,
            };
        }
        let ep = if parts[3] == "-" {
            -1
        } else {
            let bytes = parts[3].as_bytes();
            if bytes.len() != 2 {
                return Err("bad en passant square".into());
            }
            ((bytes[1] - b'1') * 8 + (bytes[0] - b'a')) as i8
        };
        let half = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        let full = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
        Ok(Position { b, white, castle, ep, half, full })
    }

    /// Standard FEN, so an outside engine can be asked about this position.
    pub fn to_fen(&self) -> String {
        let mut out = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                let p = self.b[rank * 8 + file];
                if p == EMPTY {
                    empty += 1;
                    continue;
                }
                if empty > 0 {
                    out.push_str(&empty.to_string());
                    empty = 0;
                }
                let c = ['?', 'p', 'n', 'b', 'r', 'q', 'k'][kind(p) as usize];
                out.push(if is_white(p) { c.to_ascii_uppercase() } else { c });
            }
            if empty > 0 {
                out.push_str(&empty.to_string());
            }
            if rank > 0 {
                out.push('/');
            }
        }
        out.push(' ');
        out.push(if self.white { 'w' } else { 'b' });
        out.push(' ');
        let rights: String = [(WK, 'K'), (WQ, 'Q'), (BK, 'k'), (BQ, 'q')].iter().filter(|(bit, _)| self.castle & bit != 0).map(|(_, c)| *c).collect();
        out.push_str(if rights.is_empty() { "-" } else { &rights });
        out.push(' ');
        if self.ep < 0 {
            out.push('-');
        } else {
            out.push((b'a' + (self.ep as u8 % 8)) as char);
            out.push((b'1' + (self.ep as u8 / 8)) as char);
        }
        out.push_str(&format!(" {} {}", self.half, self.full));
        out
    }

    fn king_square(&self, white: bool) -> Option<u8> {
        let k = if white { KING } else { KING + 8 };
        self.b.iter().position(|&p| p == k).map(|i| i as u8)
    }

    /// Is `sq` attacked by any piece of the given colour?
    pub fn attacked(&self, sq: u8, by_white: bool) -> bool {
        let off = if by_white { 0 } else { 8 };
        // pawns: a white pawn attacks up-left and up-right, so it sits down-left / down-right of its target
        let pdr = if by_white { -1 } else { 1 };
        for df in [-1, 1] {
            if let Some(s) = step(sq, df, pdr)
                && self.b[s as usize] == PAWN + off {
                    return true;
                }
        }
        for (df, dr) in KNIGHT_JUMPS {
            if let Some(s) = step(sq, df, dr)
                && self.b[s as usize] == KNIGHT + off {
                    return true;
                }
        }
        for (df, dr) in KING_STEPS {
            if let Some(s) = step(sq, df, dr)
                && self.b[s as usize] == KING + off {
                    return true;
                }
        }
        for (dirs, a, c) in [(DIAGONALS, BISHOP, QUEEN), (STRAIGHTS, ROOK, QUEEN)] {
            for (df, dr) in dirs {
                let mut cur = sq;
                while let Some(s) = step(cur, df, dr) {
                    let p = self.b[s as usize];
                    if p != EMPTY {
                        if p == a + off || p == c + off {
                            return true;
                        }
                        break;
                    }
                    cur = s;
                }
            }
        }
        false
    }

    pub fn in_check(&self) -> bool {
        self.king_square(self.white).is_some_and(|k| self.attacked(k, !self.white))
    }

    fn pseudo_moves(&self, out: &mut Vec<Move>) {
        let me_white = self.white;
        let mine = |p: u8| if me_white { is_white(p) } else { is_black(p) };
        let theirs = |p: u8| if me_white { is_black(p) } else { is_white(p) };
        for from in 0..64u8 {
            let p = self.b[from as usize];
            if !mine(p) {
                continue;
            }
            match kind(p) {
                PAWN => {
                    let dr = if me_white { 1 } else { -1 };
                    let start_rank = if me_white { 1 } else { 6 };
                    let last_rank = if me_white { 7 } else { 0 };
                    let push = |to: u8, out: &mut Vec<Move>| {
                        if to / 8 == last_rank {
                            for promo in [QUEEN, ROOK, BISHOP, KNIGHT] {
                                out.push(Move { from, to, promo });
                            }
                        } else {
                            out.push(Move { from, to, promo: 0 });
                        }
                    };
                    if let Some(one) = step(from, 0, dr)
                        && self.b[one as usize] == EMPTY {
                            push(one, out);
                            if from / 8 == start_rank
                                && let Some(two) = step(one, 0, dr)
                                    && self.b[two as usize] == EMPTY {
                                        out.push(Move { from, to: two, promo: 0 });
                                    }
                        }
                    for df in [-1, 1] {
                        if let Some(to) = step(from, df, dr)
                            && (theirs(self.b[to as usize]) || to as i8 == self.ep) {
                                push(to, out);
                            }
                    }
                }
                KNIGHT => {
                    for (df, dr) in KNIGHT_JUMPS {
                        if let Some(to) = step(from, df, dr)
                            && !mine(self.b[to as usize]) {
                                out.push(Move { from, to, promo: 0 });
                            }
                    }
                }
                KING => {
                    for (df, dr) in KING_STEPS {
                        if let Some(to) = step(from, df, dr)
                            && !mine(self.b[to as usize]) {
                                out.push(Move { from, to, promo: 0 });
                            }
                    }
                    self.castling_moves(from, out);
                }
                k => {
                    let dirs: &[&[(i8, i8)]] = match k {
                        BISHOP => &[&DIAGONALS],
                        ROOK => &[&STRAIGHTS],
                        _ => &[&DIAGONALS, &STRAIGHTS],
                    };
                    for set in dirs {
                        for &(df, dr) in *set {
                            let mut cur = from;
                            while let Some(to) = step(cur, df, dr) {
                                let t = self.b[to as usize];
                                if mine(t) {
                                    break;
                                }
                                out.push(Move { from, to, promo: 0 });
                                if t != EMPTY {
                                    break;
                                }
                                cur = to;
                            }
                        }
                    }
                }
            }
        }
    }

    fn castling_moves(&self, from: u8, out: &mut Vec<Move>) {
        let (home, rights_k, rights_q, rook) = if self.white { (4u8, WK, WQ, ROOK) } else { (60u8, BK, BQ, ROOK + 8) };
        if from != home || self.attacked(home, !self.white) {
            return;
        }
        let empty = |s: u8| self.b[s as usize] == EMPTY;
        if self.castle & rights_k != 0 && self.b[(home + 3) as usize] == rook && empty(home + 1) && empty(home + 2)
            && !self.attacked(home + 1, !self.white) && !self.attacked(home + 2, !self.white)
        {
            out.push(Move { from, to: home + 2, promo: 0 });
        }
        if self.castle & rights_q != 0 && self.b[(home - 4) as usize] == rook && empty(home - 1) && empty(home - 2) && empty(home - 3)
            && !self.attacked(home - 1, !self.white) && !self.attacked(home - 2, !self.white)
        {
            out.push(Move { from, to: home - 2, promo: 0 });
        }
    }

    /// Plays a move without checking it. Callers use `legal_moves` first.
    pub fn make(&mut self, m: Move) {
        let (from, to) = (m.from as usize, m.to as usize);
        let p = self.b[from];
        let captured = self.b[to];
        let mut reset_half = captured != EMPTY || kind(p) == PAWN;
        if kind(p) == PAWN && to as i8 == self.ep && captured == EMPTY && from % 8 != to % 8 {
            let victim = if self.white { to - 8 } else { to + 8 };
            self.b[victim] = EMPTY;
            reset_half = true;
        }
        if kind(p) == KING && (from as i8 - to as i8).abs() == 2 {
            let (rf, rt) = if to > from { (from + 3, from + 1) } else { (from - 4, from - 1) };
            self.b[rt] = self.b[rf];
            self.b[rf] = EMPTY;
        }
        self.b[to] = if m.promo != 0 { m.promo + if self.white { 0 } else { 8 } } else { p };
        self.b[from] = EMPTY;
        self.ep = if kind(p) == PAWN && (from as i8 - to as i8).abs() == 16 { ((from + to) / 2) as i8 } else { -1 };
        for sq in [from, to] {
            self.castle &= match sq {
                0 => !WQ,
                7 => !WK,
                4 => !(WK | WQ),
                56 => !BQ,
                63 => !BK,
                60 => !(BK | BQ),
                _ => 0xff,
            };
        }
        self.half = if reset_half { 0 } else { self.half + 1 };
        if !self.white {
            self.full += 1;
        }
        self.white = !self.white;
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mut pseudo = Vec::with_capacity(48);
        self.pseudo_moves(&mut pseudo);
        let mover_white = self.white;
        pseudo
            .into_iter()
            .filter(|&m| {
                let mut c = self.clone();
                c.make(m);
                c.king_square(mover_white).is_none_or(|k| !c.attacked(k, !mover_white))
            })
            .collect()
    }

    pub fn is_capture(&self, m: Move) -> bool {
        self.b[m.to as usize] != EMPTY || (kind(self.b[m.from as usize]) == PAWN && m.to as i8 == self.ep && m.from % 8 != m.to % 8)
    }

    pub fn is_checkmate(&self) -> bool { self.in_check() && self.legal_moves().is_empty() }
    pub fn is_stalemate(&self) -> bool { !self.in_check() && self.legal_moves().is_empty() }

    pub fn insufficient_material(&self) -> bool {
        let mut minors = 0;
        for &p in &self.b {
            match kind(p) {
                PAWN | ROOK | QUEEN => return false,
                KNIGHT | BISHOP => minors += 1,
                _ => {}
            }
        }
        minors <= 1
    }

    /// A cheap hash of everything that decides repetition.
    pub fn key(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &p in &self.b {
            h = (h ^ p as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        for v in [self.white as u64, self.castle as u64, (self.ep + 1) as u64] {
            h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    /// Finds the legal move for a from/to pair (promotion defaults to a queen).
    pub fn find(&self, from: u8, to: u8, promo: u8) -> Option<Move> {
        let want = if promo == 0 { QUEEN } else { promo };
        self.legal_moves().into_iter().find(|m| m.from == from && m.to == to && (m.promo == 0 || m.promo == want))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(p: &Position, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = p.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .into_iter()
            .map(|m| {
                let mut c = p.clone();
                c.make(m);
                perft(&c, depth - 1)
            })
            .sum()
    }

    // Known node counts from the chess programming wiki's perft results.
    #[test]
    fn perft_start_position() {
        let p = Position::start();
        assert_eq!(perft(&p, 1), 20);
        assert_eq!(perft(&p, 2), 400);
        assert_eq!(perft(&p, 3), 8_902);
        assert_eq!(perft(&p, 4), 197_281);
    }

    #[test]
    fn perft_kiwipete_covers_castling_ep_and_promotion_tangles() {
        let p = Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1").unwrap();
        assert_eq!(perft(&p, 1), 48);
        assert_eq!(perft(&p, 2), 2_039);
        assert_eq!(perft(&p, 3), 97_862);
    }

    #[test]
    fn perft_endgame_with_en_passant_pins() {
        let p = Position::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").unwrap();
        assert_eq!(perft(&p, 1), 14);
        assert_eq!(perft(&p, 2), 191);
        assert_eq!(perft(&p, 3), 2_812);
        assert_eq!(perft(&p, 4), 43_238);
    }

    #[test]
    fn perft_promotions_position() {
        let p = Position::from_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1").unwrap();
        assert_eq!(perft(&p, 1), 6);
        assert_eq!(perft(&p, 2), 264);
        assert_eq!(perft(&p, 3), 9_467);
    }

    #[test]
    fn fools_mate_is_checkmate() {
        let mut p = Position::start();
        for (f, t) in [(13u8, 21u8), (52, 36), (14, 30), (59, 31)] {
            let m = p.find(f, t, 0).unwrap_or_else(|| panic!("move {f}->{t} should be legal"));
            p.make(m);
        }
        assert!(p.is_checkmate());
        assert!(p.legal_moves().is_empty());
    }

    #[test]
    fn stalemate_is_not_checkmate() {
        let p = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert!(p.is_stalemate());
        assert!(!p.is_checkmate());
    }

    #[test]
    fn find_defaults_to_a_queen_promotion() {
        let p = Position::from_fen("8/P6k/8/8/8/8/8/K7 w - - 0 1").unwrap();
        assert_eq!(p.find(48, 56, 0).unwrap().promo, QUEEN);
        assert_eq!(p.find(48, 56, KNIGHT).unwrap().promo, KNIGHT);
    }

    #[test]
    fn illegal_moves_are_not_found() {
        let p = Position::start();
        assert!(p.find(12, 28 + 8, 0).is_none()); // pawn cannot jump three
        assert!(p.find(4, 12, 0).is_none()); // king blocked by its own pawn
    }

    #[test]
    fn insufficient_material() {
        assert!(Position::from_fen("8/8/8/4k3/8/8/8/K7 w - - 0 1").unwrap().insufficient_material());
        assert!(Position::from_fen("8/8/8/4k3/8/8/8/KN6 w - - 0 1").unwrap().insufficient_material());
        assert!(!Position::from_fen("8/8/8/4k3/8/8/P7/K7 w - - 0 1").unwrap().insufficient_material());
    }

    #[test]
    fn fen_round_trips() {
        for fen in [
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 b - - 3 40",
        ] {
            assert_eq!(Position::from_fen(fen).unwrap().to_fen(), fen);
        }
    }

    #[test]
    fn bad_fen_is_an_error() {
        assert!(Position::from_fen("nonsense").is_err());
        assert!(Position::from_fen("8/8/8/8/8/8/8 w - - 0 1").is_err());
    }
}
