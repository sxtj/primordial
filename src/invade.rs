//! Competitive assays that run the real dynamics, not isolated duels (which did not predict
//! spread: RESEARCH.md experiments 3-4).
//!
//! Invasion: drop C copies of a source genotype into a forked copy of the present population and
//! follow their descendants by lineage. A paired control arm marks the same C cells without
//! changing them, so `w = ln(invader descendants / control descendants)` is the invader's
//! competitive fitness relative to the residents it displaced. Forks and invasions are
//! interventions: their histories are not replays of the snapshot.
//!
//! Profile: what each common genotype does alone (copy itself into an empty cell, at what cost)
//! and which of its instructions that depends on.

use crate::detect;
use crate::ecology::{Player, players};
use crate::machine::Exec;
use crate::metrics;
use crate::universe::Universe;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Lineage label of marked cells: above any founder index, so no unmarked cell carries it.
pub const MARK: u32 = u32::MAX - 1;

pub const HEADER: &str = "present_epoch,source_epoch,arm,rank,source_count,rep,t,marked,exact";

pub struct Opts {
    /// Source genotypes to test: the `top` most common.
    pub top: usize,
    /// Cells marked / overwritten per run; default max(4, cells / 100).
    pub copies: Option<usize>,
    pub epochs: u64,
    pub reps: usize,
    /// Record every this many epochs (and at 0 and `epochs`).
    pub every: u64,
    pub threads: usize,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { top: 3, copies: None, epochs: 300, reps: 8, every: 25, threads: 1 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub present_epoch: u64,
    pub source_epoch: u64,
    /// Source genotype rank of the invader; `None` for the control arm.
    pub rank: Option<usize>,
    pub source_count: Option<u32>,
    pub rep: usize,
    /// Epochs since the invasion.
    pub t: u64,
    /// Cells marked at t = 0 (fewer than asked if the present has fewer live cells).
    pub copies: usize,
    /// Cells whose lineage is [`MARK`]: descendants of the marked cells, mutated ones included.
    pub marked: usize,
    /// Live cells holding exactly the invader's program; for the control arm, one count per source
    /// rank's program (the paired baseline: residents may already hold it).
    pub exact: Vec<usize>,
}

impl Row {
    pub fn csv(&self) -> String {
        let opt = |x: Option<usize>| x.map_or(String::new(), |v| v.to_string());
        format!(
            "{},{},{},{},{},{},{},{:.6},{}",
            self.present_epoch,
            self.source_epoch,
            if self.rank.is_some() { "invader" } else { "control" },
            opt(self.rank),
            opt(self.source_count.map(|c| c as usize)),
            self.rep,
            self.t,
            self.marked as f64 / self.copies.max(1) as f64,
            self.exact.iter().map(usize::to_string).collect::<Vec<_>>().join(";")
        )
    }
}

/// Invade the `present` snapshot with the `top` genotypes of `source` (both snapshot bytes).
/// Rows come out arm by arm (control first), then by rep and time; the result does not depend
/// on `threads`. Each rep `r` forks with salt `r` and marks the same cells in every arm (paired).
pub fn run(present: &[u8], source: &[u8], o: &Opts) -> Result<Vec<Row>, String> {
    let load = || Universe::load(&mut &present[..]);
    let u = load()?;
    let src = Universe::load(&mut &source[..])?;
    if src.cell(0).len() != u.cell(0).len() {
        return Err(format!("cell_len differs: source {}, present {}", src.cell(0).len(), u.cell(0).len()));
    }
    let inv = players(&src, o.top);
    let c = o.copies.unwrap_or((u.cells() / 100).max(4));
    let jobs = o.reps * (inv.len() + 1);
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Vec<Row>>> = Mutex::new(vec![Vec::new(); jobs]);
    std::thread::scope(|s| {
        for _ in 0..o.threads.clamp(1, jobs.max(1)) {
            s.spawn(|| {
                loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= jobs {
                        break;
                    }
                    let arm = (j / o.reps).checked_sub(1).map(|k| (k, &inv[k]));
                    let rows = invasion(load().expect("loaded above"), j % o.reps, arm, &inv, c, src.epoch(), o);
                    out.lock().unwrap()[j] = rows;
                }
            });
        }
    });
    Ok(out.into_inner().unwrap().concat())
}

/// One run: fork, mark (and for an invader, overwrite) `c` live cells, step and record.
/// Never calls `metrics::measure`: it indexes per-lineage tables and [`MARK`] is out of range.
fn invasion(mut u: Universe, rep: usize, arm: Option<(usize, &Player)>, inv: &[Player], c: usize, source_epoch: u64, o: &Opts) -> Vec<Row> {
    let class = detect::classes(u.machine());
    u.fork(rep as u64);
    // chosen from the forked rng before any arm-specific change: the same cells in every arm
    let mut cells = live(&u);
    u.rng_mut().shuffle(&mut cells);
    cells.truncate(c);
    for &i in &cells {
        if let Some((_, p)) = arm {
            u.set_cell(i, &p.code);
        }
        u.set_lineage(i, MARK, 0);
    }
    let (start, every) = (u.epoch(), o.every.max(1));
    let mut rows = Vec::new();
    loop {
        let t = u.epoch() - start;
        if t % every == 0 || t == o.epochs {
            rows.push(Row {
                present_epoch: start,
                source_epoch,
                rank: arm.map(|(k, _)| k),
                source_count: arm.map(|(_, p)| p.count),
                rep,
                t,
                copies: cells.len(),
                marked: u.lineage().iter().filter(|&&l| l == MARK).count(),
                exact: {
                    let alive = live(&u);
                    let n = |p: &Player| alive.iter().filter(|&&i| detect::same_program(&class, u.cell(i), &p.code)).count();
                    arm.map_or_else(|| inv.iter().map(n).collect(), |(_, p)| vec![n(p)])
                },
            });
        }
        if t >= o.epochs {
            return rows;
        }
        u.step(1);
    }
}

/// Indices of live cells: the cells `metrics::genotypes` counts.
fn live(u: &Universe) -> Vec<usize> {
    metrics::genotype_ids(u).iter().enumerate().filter_map(|(i, g)| g.map(|_| i)).collect()
}

/// Per invader rank: mean over reps of the paired log fitness
/// `w = ln((m_inv(E)+0.5)/(C+0.5)) - ln((m_ctl(E)+0.5)/(C+0.5))`, its standard error and the share
/// of reps in which the invader's lineage survives to E; and the control's mean log ratio.
/// `programs[k]` is shown for rank k.
pub fn summary(rows: &[Row], programs: &[String]) -> String {
    use std::collections::BTreeMap;
    // rows of a run are in time order, so the last one written per (rank, rep) is at E
    let fin: BTreeMap<(Option<usize>, usize), &Row> = rows.iter().map(|r| ((r.rank, r.rep), r)).collect();
    let lr = |r: &Row| ((r.marked as f64 + 0.5) / (r.copies as f64 + 0.5)).ln();
    let stats = |xs: &[f64]| {
        let n = xs.len() as f64;
        let mean = xs.iter().sum::<f64>() / n;
        let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
        (mean, (var / n).sqrt())
    };
    let ctl: BTreeMap<usize, &Row> = fin.iter().filter(|(k, _)| k.0.is_none()).map(|(k, r)| (k.1, *r)).collect();
    let ctl_lr: Vec<f64> = ctl.values().map(|r| lr(r)).collect();
    let mut s = format!(
        "# invasion: {} reps; control mean ln((marked+0.5)/(C+0.5)) at E = {:+.3}\n# rank, source cells, w (mean +- se), lineage survives, |program|\n",
        ctl.len(),
        stats(&ctl_lr).0
    );
    let ranks: std::collections::BTreeSet<usize> = rows.iter().filter_map(|r| r.rank).collect();
    for k in ranks {
        let runs: Vec<&Row> = fin.iter().filter(|(key, _)| key.0 == Some(k)).map(|(_, r)| *r).collect();
        let w: Vec<f64> = runs.iter().filter_map(|r| ctl.get(&r.rep).map(|c| lr(r) - lr(c))).collect();
        let (mean, se) = stats(&w);
        let alive = runs.iter().filter(|r| r.marked > 0).count();
        let prog = programs.get(k).map_or("", String::as_str);
        let n = runs[0].source_count.unwrap_or(0);
        s += &format!("{k:>3} {n:>6} {mean:+.3} +- {se:.3} {alive}/{} |{prog}|\n", runs.len());
    }
    s
}

/// What a genotype does alone, under the universe's machine and time law (not its energy law).
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// Instruction bytes in the cell.
    pub ops: usize,
    /// Copied itself into an all-zero partner when run first / second.
    pub solo: [bool; 2],
    /// Energy spent in those two collisions.
    pub cost: [u32; 2],
    /// Instructions whose knockout (byte set to 0) destroys self-copying in both orders; `None`
    /// if the original cannot self-copy.
    /// shortcut: a zeroed byte also ends any copy loop that runs until it reads a zero, so this
    /// counts strays as essential in such programs; use `core` there.
    pub essential: Option<usize>,
    /// The program with its zero bytes filled in and every instruction it can do without turned into data: greedily, left to
    /// right, while it and its mirror image (its offspring, when it copies backwards) still copy
    /// themselves in both orders at no more than 1.1x the original cost. Solo behaviour only.
    /// `None` if the original does not do that.
    pub core: Option<Vec<u8>>,
}

pub fn profile(u: &Universe, code: &[u8]) -> Profile {
    let class = detect::classes(u.machine());
    let alone = |x: &[u8]| -> [(bool, Exec); 2] {
        let z = vec![0u8; x.len()];
        [[x, &z[..]], [&z[..], x]].map(|halves| {
            let mut tape = halves.concat();
            let e = u.machine().run(&mut tape, u.config().time.max_steps, None);
            let (a, b) = tape.split_at(x.len());
            (detect::same_program(&class, a, x) && detect::same_program(&class, b, x), e)
        })
    };
    let [f, s] = alone(code);
    let ops: Vec<usize> = (0..code.len()).filter(|&i| class[code[i] as usize] != 0).collect();
    let essential = (f.0 || s.0).then(|| {
        ops.iter()
            .filter(|&&i| {
                let mut m = code.to_vec();
                m[i] = 0;
                alone(&m).iter().all(|r| !r.0)
            })
            .count()
    });
    // data that is not zero: it changes what the program does, not where its copy loop ends
    let filler = (1..=255u8).find(|&b| class[b as usize] == 0);
    let filled: Vec<u8> = code.iter().map(|&b| if b == 0 { filler.unwrap_or(0) } else { b }).collect();
    let limit = alone(&filled).iter().map(|r| r.1.steps as u64).max().unwrap_or(0) * 11 / 10;
    let works = |x: &[u8]| {
        let mirror: Vec<u8> = x.iter().rev().copied().collect();
        [x, &mirror].iter().all(|x| alone(x).iter().all(|r| r.0 && r.1.steps as u64 <= limit))
    };
    let core = filler.filter(|_| works(&filled)).map(|fill| {
        let mut m = filled.clone();
        for &i in &ops {
            let op = std::mem::replace(&mut m[i], fill);
            if !works(&m) {
                m[i] = op;
            }
        }
        m
    });
    Profile { ops: ops.len(), solo: [f.0, s.0], cost: [f.1.steps, s.1.steps], essential, core }
}
