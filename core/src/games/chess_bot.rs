//! A small chess engine for the arcade's opponent: alpha-beta search over `chess`, with its strength
//! turned down by shallow depth, a softmax over move scores, and an occasional plain random move.
//!
//! The four levels are tuned to feel like the rating bands the arcade names (under 400, 400-800,
//! up to 1200, above 1200). They are approximate and have not been calibrated against real ratings.

use super::chess::*;
use crate::rng::Rng;

const MATE: i32 = 30_000;
const INF: i32 = 100_000;

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// Plies searched after the bot's own move is chosen (1 = look at nothing beyond the move itself).
    pub depth: u32,
    /// Resolve captures at the end of the search (stops it hanging pieces to simple recaptures).
    pub quiesce: bool,
    /// Softmax temperature in centipawns: higher = sloppier choice among the moves.
    pub temp: f64,
    /// Percent of moves played completely at random.
    pub random_pct: u64,
    pub node_limit: u64,
}

pub fn settings(level: u8) -> Settings {
    match level {
        0 => Settings { depth: 1, quiesce: false, temp: 220.0, random_pct: 35, node_limit: 5_000 },
        1 => Settings { depth: 2, quiesce: false, temp: 110.0, random_pct: 12, node_limit: 20_000 },
        2 => Settings { depth: 3, quiesce: true, temp: 45.0, random_pct: 3, node_limit: 60_000 },
        _ => Settings { depth: 4, quiesce: true, temp: 12.0, random_pct: 0, node_limit: 120_000 },
    }
}

fn value(k: u8) -> i32 {
    match k {
        PAWN => 100,
        KNIGHT => 320,
        BISHOP => 330,
        ROOK => 500,
        QUEEN => 900,
        _ => 0,
    }
}

/// Small positional bonuses, from the point of view of the piece's own colour.
fn pst(k: u8, sq: usize, white: bool) -> i32 {
    let (f, r) = ((sq % 8) as i32, (sq / 8) as i32);
    let r = if white { r } else { 7 - r };
    let centre = 3 - ((2 * f - 7).abs() / 2).min(3) + 3 - ((2 * r - 7).abs() / 2).min(3); // 0..=6
    match k {
        PAWN => r * 6 + if (2..=5).contains(&f) { 4 } else { 0 },
        KNIGHT | BISHOP => centre * 6,
        QUEEN => centre * 2,
        ROOK => if r == 6 { 15 } else { 0 },
        KING => if r == 0 { 10 } else { -centre * 4 },
        _ => 0,
    }
}

/// Score for the side to move, in centipawns.
pub fn eval(pos: &Position) -> i32 {
    let mut s = 0;
    for (sq, &p) in pos.b.iter().enumerate() {
        if p == EMPTY {
            continue;
        }
        let white = is_white(p);
        let v = value(kind(p)) + pst(kind(p), sq, white);
        s += if white { v } else { -v };
    }
    if pos.white { s } else { -s }
}

struct Ctx {
    nodes: u64,
    limit: u64,
    quiesce: bool,
}

fn order(pos: &Position, moves: &mut [Move]) {
    moves.sort_by_key(|m| {
        let victim = value(kind(pos.b[m.to as usize])) + if pos.is_capture(*m) && pos.b[m.to as usize] == EMPTY { 100 } else { 0 };
        let attacker = value(kind(pos.b[m.from as usize]));
        -(victim * 10 - attacker / 10 + if m.promo != 0 { 800 } else { 0 })
    });
}

fn qsearch(pos: &Position, mut alpha: i32, beta: i32, depth: u32, ctx: &mut Ctx) -> i32 {
    ctx.nodes += 1;
    let stand = eval(pos);
    if depth >= 5 || ctx.nodes > ctx.limit || stand >= beta {
        return stand.max(if stand >= beta { stand } else { -INF });
    }
    alpha = alpha.max(stand);
    let mut caps: Vec<Move> = pos.legal_moves().into_iter().filter(|&m| pos.is_capture(m) || m.promo != 0).collect();
    order(pos, &mut caps);
    for m in caps {
        let mut c = pos.clone();
        c.make(m);
        let score = -qsearch(&c, -beta, -alpha, depth + 1, ctx);
        if score >= beta {
            return score;
        }
        alpha = alpha.max(score);
    }
    alpha
}

fn search(pos: &Position, depth: u32, mut alpha: i32, beta: i32, ply: i32, ctx: &mut Ctx) -> i32 {
    ctx.nodes += 1;
    if ctx.nodes > ctx.limit {
        return eval(pos);
    }
    if depth == 0 {
        return if ctx.quiesce { qsearch(pos, alpha, beta, 0, ctx) } else { eval(pos) };
    }
    let mut moves = pos.legal_moves();
    if moves.is_empty() {
        return if pos.in_check() { -MATE + ply } else { 0 };
    }
    order(pos, &mut moves);
    let mut best = -INF;
    for m in moves {
        let mut c = pos.clone();
        c.make(m);
        let score = -search(&c, depth - 1, -beta, -alpha, ply + 1, ctx);
        best = best.max(score);
        alpha = alpha.max(score);
        if alpha >= beta {
            break;
        }
    }
    best
}

/// Scores every legal move for the side to move (higher is better for it).
pub fn score_moves(pos: &Position, level: u8) -> Vec<(Move, i32)> {
    let s = settings(level);
    let mut ctx = Ctx { nodes: 0, limit: s.node_limit, quiesce: s.quiesce };
    pos.legal_moves()
        .into_iter()
        .map(|m| {
            let mut c = pos.clone();
            c.make(m);
            let score = if s.depth == 1 {
                // Without any look-ahead the bot still notices when its move ends the game.
                if c.legal_moves().is_empty() { if c.in_check() { MATE } else { 0 } } else { -eval(&c) }
            } else {
                -search(&c, s.depth - 1, -INF, INF, 1, &mut ctx)
            };
            (m, score)
        })
        .collect()
}

pub fn choose(pos: &Position, level: u8, rng: &mut Rng) -> Option<Move> {
    let s = settings(level);
    let scored = score_moves(pos, level);
    if scored.is_empty() {
        return None;
    }
    if rng.below(100) < s.random_pct {
        return rng.pick(&scored).map(|&(m, _)| m);
    }
    let best = scored.iter().map(|&(_, v)| v).max().expect("non-empty");
    let weights: Vec<f64> = scored.iter().map(|&(_, v)| (((v - best) as f64) / s.temp).exp()).collect();
    let total: f64 = weights.iter().sum();
    let mut x = (rng.below(1_000_000) as f64 / 1_000_000.0) * total;
    for (i, w) in weights.iter().enumerate() {
        x -= w;
        if x <= 0.0 {
            return Some(scored[i].0);
        }
    }
    scored.last().map(|&(m, _)| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_position_is_balanced_and_material_counts() {
        assert_eq!(eval(&Position::start()), 0);
        let up_a_queen = Position::from_fen("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap();
        assert!(eval(&up_a_queen) > 800);
        let same_for_black = Position::from_fen("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1").unwrap();
        assert!(eval(&same_for_black) < -800);
    }

    #[test]
    fn every_level_takes_a_free_queen_when_it_does_not_blunder_at_random() {
        // white queen can take an undefended black queen
        let p = Position::from_fen("4k3/8/8/3q4/8/8/8/3QK3 w - - 0 1").unwrap();
        for level in 1..4u8 {
            let scored = score_moves(&p, level);
            let (best, _) = scored.iter().max_by_key(|&&(_, v)| v).unwrap();
            assert_eq!((best.from, best.to), (3, 35), "level {level}"); // d1xd5
        }
    }

    #[test]
    fn levels_two_and_up_play_mate_in_one_with_a_clear_edge() {
        // Qh5# style: white to move, back-rank mate with the rook
        let p = Position::from_fen("6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        for level in 1..4u8 {
            let scored = score_moves(&p, level);
            let (best, v) = scored.iter().max_by_key(|&&(_, v)| v).unwrap();
            assert_eq!((best.from, best.to), (0, 56), "level {level}");
            assert!(*v > 20_000, "mate should score far above everything else");
        }
    }

    #[test]
    fn choose_always_returns_a_legal_move_and_none_when_there_is_none() {
        let mut rng = Rng::new(5);
        let p = Position::start();
        for level in 0..4u8 {
            let m = choose(&p, level, &mut rng).unwrap();
            assert!(p.legal_moves().contains(&m));
        }
        let mated = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert!(choose(&mated, 3, &mut rng).is_none());
    }

    #[test]
    fn stronger_levels_hang_fewer_pieces() {
        // Black's queen is attacked by a pawn; count how often each level moves it or captures instead of ignoring the threat.
        let p = Position::from_fen("4k3/8/8/3q4/2P5/8/8/4K3 b - - 0 1").unwrap();
        let mut ok = [0u32; 4];
        for seed in 0..60u64 {
            for level in 0..4u8 {
                let m = choose(&p, level, &mut Rng::new(seed * 7 + level as u64)).unwrap();
                let mut c = p.clone();
                c.make(m);
                if !c.legal_moves().iter().any(|r| r.to == m.to && c.b[r.to as usize] == QUEEN + 8) {
                    ok[level as usize] += 1;
                }
            }
        }
        assert!(ok[3] >= ok[0], "expert should save its queen at least as often as the weakest level: {ok:?}");
        assert!(ok[3] >= 55, "expert almost always saves the queen: {ok:?}");
    }

    #[test]
    fn expert_answers_in_a_bounded_number_of_nodes() {
        let p = Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1").unwrap();
        let s = settings(3);
        let mut ctx = Ctx { nodes: 0, limit: s.node_limit, quiesce: true };
        for m in p.legal_moves() {
            let mut c = p.clone();
            c.make(m);
            search(&c, 3, -INF, INF, 1, &mut ctx);
        }
        // the shared budget is what keeps the bot from stalling the page
        assert!(ctx.nodes < s.node_limit + 10_000, "{}", ctx.nodes);
    }
}
