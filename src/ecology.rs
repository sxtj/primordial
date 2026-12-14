//! Interaction assays: what the most common genotypes of a universe do to each other.
//!
//! Observation only. Each assay replays a collision in isolation on the universe's own machine
//! and time law, with the budget a typical collision has (see [`budget`]), then reads off which
//! program each half of the tape holds afterwards. This measures ecology directly instead of
//! inferring it from abundances: who can replicate alone, who overwrites whom, who needs a host.

use crate::detect;
use crate::metrics;
use crate::universe::Universe;

pub struct Player {
    pub count: u32,
    /// One cell holding this genotype (for `compute trace`).
    pub cell: u32,
    pub code: Vec<u8>,
}

/// The `k` most common live genotypes of `u`, each with one representative cell.
pub fn players(u: &Universe, k: usize) -> Vec<Player> {
    let (_, groups) = metrics::genotypes(u);
    groups.iter().take(k).map(|g| Player { count: g.0, cell: g.2, code: u.cell(g.2 as usize).to_vec() }).collect()
}

/// Step budget of an assay collision: `time.max_steps`, or with an energy law the pooled energy of
/// two cells holding the mean energy of occupied cells (empty slots fill up with energy and would
/// skew it), whichever is less.
/// shortcut: one typical budget for every pair; real budgets vary with each pair's energy.
pub fn budget(u: &Universe) -> u32 {
    let e = u.energy();
    let max = u.config().time.max_steps;
    if e.is_empty() {
        return max;
    }
    let occ: Vec<u64> = (0..u.cells()).filter(|&i| u.cell(i).iter().any(|&b| b != 0)).map(|i| e[i] as u64).collect();
    let mean = occ.iter().sum::<u64>() / occ.len().max(1) as u64;
    max.min((2 * mean).min(u32::MAX as u64) as u32).max(1)
}

/// Run `first` and `second` as one collision; return the two halves afterwards.
fn collide(u: &Universe, first: &[u8], second: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut tape = [first, second].concat();
    u.machine().run(&mut tape, budget(u), None);
    let b = tape.split_off(first.len());
    (tape, b)
}

/// Can `x` copy itself into an empty partner? Fraction of the two orders (x first, x second) in
/// which afterwards both halves hold x's program.
pub fn solo(u: &Universe, x: &Player) -> f64 {
    let class = detect::classes(u.machine());
    let empty = vec![0u8; x.code.len()];
    let ok = |a: &[u8], b: &[u8]| detect::same_program(&class, a, &x.code) && detect::same_program(&class, b, &x.code);
    let (a, b) = collide(u, &x.code, &empty);
    let (c, d) = collide(u, &empty, &x.code);
    (ok(&a, &b) as u8 + ok(&c, &d) as u8) as f64 / 2.0
}

/// Payoff of `x` against `y`: cells holding x's program (see [`detect::same_program`]) after the
/// collision minus before (1), averaged over both orders. +1: x took both cells; -1: x lost its
/// own cell (to y, to a hybrid or to debris). Only faithful copies count, so winning a duel by
/// wrecking the partner without copying into it scores no better than a draw.
pub fn payoff(u: &Universe, x: &Player, y: &Player) -> f64 {
    let class = detect::classes(u.machine());
    let is_x = |h: &[u8]| detect::same_program(&class, h, &x.code);
    let (a, b) = collide(u, &x.code, &y.code);
    let (c, d) = collide(u, &y.code, &x.code);
    let held = [is_x(&a), is_x(&b), is_x(&c), is_x(&d)].iter().filter(|&&h| h).count();
    (held as f64 - 2.0) / 2.0
}

/// Dominance cycles among the players: triads x > y > z > x, where x > y means
/// payoff(x, y) > payoff(y, x). Returns (cyclic triads, triads with a strict order on all 3 pairs).
pub fn cycles(m: &[Vec<f64>]) -> (usize, usize) {
    let n = m.len();
    let beats = |i: usize, j: usize| m[i][j] > m[j][i];
    let decided = |i: usize, j: usize| m[i][j].is_finite() && m[j][i].is_finite() && m[i][j] != m[j][i];
    let (mut cyc, mut all) = (0, 0);
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                if decided(i, j) && decided(j, k) && decided(i, k) {
                    all += 1;
                    let w = beats(i, j) as u8 + beats(j, k) as u8 + beats(k, i) as u8;
                    cyc += (w == 0 || w == 3) as usize;
                }
            }
        }
    }
    (cyc, all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rock_paper_scissors_is_one_cycle() {
        let n = f64::NAN;
        let rps = vec![vec![n, 1.0, -1.0], vec![-1.0, n, 1.0], vec![1.0, -1.0, n]];
        assert_eq!(cycles(&rps), (1, 1));
        let ladder = vec![vec![n, 1.0, 1.0], vec![-1.0, n, 1.0], vec![-1.0, -1.0, n]];
        assert_eq!(cycles(&ladder), (0, 1));
    }
}
