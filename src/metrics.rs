//! Complexity measures. High-order entropy (paper, §2.1) = Shannon entropy per byte minus
//! compressed bits per byte: ~0 for noise, large when memory is full of copies of a structure.

use crate::detect::{self, Flow};
use crate::method::{self, Method};
use crate::net::Net;
use crate::rng;
use crate::universe::Universe;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub epoch: u64,
    pub high_order_entropy: f64,
    /// Shannon entropy of the byte distribution, bits/byte.
    pub entropy: f64,
    /// Deflate-compressed size, bits/byte (Kolmogorov proxy; the paper used brotli -q2).
    pub compressed: f64,
    /// Fraction of bytes that encode an instruction.
    pub op_frac: f64,
    pub zero_frac: f64,
    /// Number of distinct cell contents, and the count / index of the most common one.
    pub distinct: usize,
    pub top_count: usize,
    pub top_cell: usize,
    /// Mean energy spent per collision in the last epoch.
    pub mean_steps: f64,
    /// Detector, last epoch: copies of a cell's code into its partner (all, and those made by the
    /// source's own code), and moves of code that left the source without it.
    pub copies: usize,
    pub self_copies: usize,
    pub transfers: usize,
    /// Deepest self-replication chain recorded on any cell (sticky: junk keeps the depth of the
    /// content it replaced), lineages present, cells in the largest lineage.
    pub max_depth: u16,
    pub lineages: usize,
    pub top_lineage: usize,
    pub hash: u64,
    /// Ecology (observation only). Cells holding any non-zero byte, and live cells: those carrying
    /// code, either at least 3 informative windows (as the replication detector defines code) or
    /// an instruction count 4 standard deviations above a random cell's (sparse programs). All
    /// genotype and species statistics below count live cells only, so debris does not count.
    pub occupied: usize,
    pub live: usize,
    /// Genotype = a cell's program: its instruction sequence with data removed, read in the
    /// orientation that sorts first (shifted, respaced and mirrored copies are one genotype).
    /// Distinct genotypes among live cells, effective number (exp of Shannon diversity), and
    /// the most common one's count.
    pub genotypes: usize,
    pub eff_genotypes: f64,
    pub top_genotype: usize,
    /// Identity of the most common genotype (a change marks a sweep by a new dominant).
    pub top_gid: u64,
    /// Instruction bytes in the most common genotype (a crude size-of-program measure).
    pub top_ops: usize,
    /// Copies made by the target's machinery rather than the source's: code that got its partner
    /// to copy it (the parasitism signal), and collisions where code was copied both ways.
    pub hijacks: usize,
    pub exchanges: usize,
    /// Copies after which the target holds the source's genotype (heritability).
    pub faithful: usize,
    /// Copies into cells that already held something, and how many of those were faithful:
    /// heredity under contact, as opposed to copies into empty cells.
    pub copies_occupied: usize,
    pub faithful_occupied: usize,
    /// Abundant genotypes (>= `abundant_min` cells) grouped by shared code (single linkage when
    /// they share half of their instruction 4-mers, see [`skeleton`]): species count and effective number.
    pub species: usize,
    pub eff_species: f64,
    /// Cells reclaimed by the death and starvation laws in the last epoch.
    pub deaths: u32,
    /// Cells killed by the disease law in the last epoch (not part of `deaths`).
    pub disease_deaths: usize,
    /// How occupied cells copy (see [`crate::method`]), commonest first: (method, cells that have it,
    /// cells with no method under the law's cap that show this one given the full step budget:
    /// slow copiers, which the method disease cannot see).
    pub methods: Vec<(Method, u32, u32)>,
    /// Occupied cells with no method.
    pub no_method: usize,
    /// Occupied cells by how their copies come out (see [`crate::net`]): mirrored, forward, other, none.
    pub nets: [u32; 4],
    /// Filled in by [`Novelty`]: genotypes abundant for the first time since the last row, and in all.
    pub novel: usize,
    pub established: usize,
    /// Collisions in the last epoch (pairs formed; on a grid not every cell finds a partner).
    pub collisions: usize,
    /// Mean self-replication depth (generations behind the content) over occupied cells.
    pub mean_depth: f64,
    /// Abundant genotypes as (genotype, count, a cell holding it), for [`Novelty`] and `abundant.csv`.
    pub abundant: Vec<(u64, u32, u32)>,
}

/// Genotypes count as abundant when they fill this many cells.
pub fn abundant_min(cells: usize) -> u32 {
    (cells as u32 / 1024).max(3)
}

/// Remembers every genotype that was ever abundant, so each row can report how many are new
/// (evolutionary activity in the sense of Bedau & Packard: innovations that took hold).
#[derive(Default)]
pub struct Novelty(HashSet<u64>);

impl Novelty {
    /// Counts genotypes abundant for the first time; returns them as (genotype, cell holding it).
    pub fn observe(&mut self, s: &mut Stats) -> Vec<(u64, u32)> {
        let new: Vec<(u64, u32)> = s.abundant.iter().filter(|(g, ..)| self.0.insert(*g)).map(|&(g, _, c)| (g, c)).collect();
        s.novel = new.len();
        s.established = self.0.len();
        new
    }
}

pub const CSV_HEADER: &str = "epoch,high_order_entropy,entropy,compressed_bpb,op_frac,zero_frac,distinct_cells,top_count,\
mean_steps,copies,self_copies,transfers,max_depth,lineages,top_lineage,hash,occupied,live,genotypes,eff_genotypes,\
top_genotype,top_ops,hijacks,exchanges,species,eff_species,deaths,novel,established,top_gid,faithful,copies_occupied,faithful_occupied,collisions,mean_depth,disease_deaths,\
methods,top_method_share,no_method_share,net_mirrored,net_forward,net_other,net_none";

impl Stats {
    pub fn csv(&self) -> String {
        format!(
            "{},{:.5},{:.5},{:.5},{:.5},{:.5},{},{},{:.1},{},{},{},{},{},{},{:016x},{},{},{},{:.2},{},{},{},{},{},{:.2},{},{},{},{:016x},{},{},{},{},{:.2},{},{},{:.4},{:.4},{},{},{},{}",
            self.epoch,
            self.high_order_entropy,
            self.entropy,
            self.compressed,
            self.op_frac,
            self.zero_frac,
            self.distinct,
            self.top_count,
            self.mean_steps,
            self.copies,
            self.self_copies,
            self.transfers,
            self.max_depth,
            self.lineages,
            self.top_lineage,
            self.hash,
            self.occupied,
            self.live,
            self.genotypes,
            self.eff_genotypes,
            self.top_genotype,
            self.top_ops,
            self.hijacks,
            self.exchanges,
            self.species,
            self.eff_species,
            self.deaths,
            self.novel,
            self.established,
            self.top_gid,
            self.faithful,
            self.copies_occupied,
            self.faithful_occupied,
            self.collisions,
            self.mean_depth,
            self.disease_deaths,
            self.methods.iter().filter(|m| m.1 > 0).count(),
            self.methods.first().map_or(0, |m| m.1) as f64 / self.occupied.max(1) as f64,
            self.no_method as f64 / self.occupied.max(1) as f64,
            self.nets[0],
            self.nets[1],
            self.nets[2],
            self.nets[3]
        )
    }
}

/// Returns (high-order entropy, Shannon entropy, compressed bits) per byte.
pub fn high_order_entropy(data: &[u8]) -> (f64, f64, f64) {
    let h = entropy(&histogram(data), data.len());
    let c = miniz_oxide::deflate::compress_to_vec(data, 6).len() as f64 * 8.0 / data.len() as f64;
    (h - c, h, c)
}

fn histogram(data: &[u8]) -> [u64; 256] {
    let mut hist = [0u64; 256];
    for &b in data {
        hist[b as usize] += 1;
    }
    hist
}

fn entropy(hist: &[u64; 256], n: usize) -> f64 {
    hist.iter().filter(|&&c| c > 0).map(|&c| c as f64 / n as f64).map(|p| -p * p.log2()).sum()
}

pub fn measure(u: &Universe) -> Stats {
    let mem = u.memory();
    let hist = histogram(mem);
    let n = mem.len() as f64;
    let (hoe, h, c) = high_order_entropy(mem);
    let m = u.machine();
    let op_frac = (0..=255u8).filter(|&b| m.class(b) != 0).map(|b| hist[b as usize]).sum::<u64>() as f64 / n;

    let mut ids: Vec<(u64, u32)> = (0..u.cells()).map(|i| (rng::hash(0, u.cell(i)), i as u32)).collect();
    ids.sort_unstable();
    let (mut distinct, mut top_count, mut top_cell) = (0, 0, 0);
    for run in ids.chunk_by(|x, y| x.0 == y.0) {
        distinct += 1;
        if run.len() > top_count {
            (top_count, top_cell) = (run.len(), run[0].1 as usize);
        }
    }
    let ev = u.events();
    let count = |f: &dyn Fn(usize, &crate::universe::Interaction) -> bool| {
        ev.iter().map(|e| (0..2).filter(|&s| f(s, e)).count()).sum::<usize>()
    };
    let eco = ecology(u);
    // lineage ids may exceed the cell count (assay markers), so count by sorting
    let mut lins = u.lineage().to_vec();
    lins.sort_unstable();
    let per_lineage: Vec<u32> = lins.chunk_by(|a, b| a == b).map(|r| r.len() as u32).collect();
    let occ: Vec<usize> = (0..u.cells()).filter(|&i| u.cell(i).iter().any(|&b| b != 0)).collect();
    let mean_depth = occ.iter().map(|&i| u.depth()[i] as f64).sum::<f64>() / occ.len().max(1) as f64;
    let (methods, no_method, nets) = methods(u, &occ);
    Stats {
        epoch: u.epoch(),
        high_order_entropy: hoe,
        entropy: h,
        compressed: c,
        op_frac,
        zero_frac: hist[0] as f64 / n,
        distinct,
        top_count,
        top_cell,
        mean_steps: ev.iter().map(|e| e.exec.steps as u64).sum::<u64>() as f64 / ev.len().max(1) as f64,
        copies: count(&|s, e| e.flow[s] == Flow::Copy),
        self_copies: count(&|s, e| e.flow[s] == Flow::Copy && e.by_source(s)),
        transfers: count(&|s, e| e.flow[s] == Flow::Transfer),
        max_depth: u.depth().iter().copied().max().unwrap_or(0),
        lineages: per_lineage.len(),
        top_lineage: per_lineage.iter().copied().max().unwrap_or(0) as usize,
        hash: u.hash(),
        hijacks: count(&|s, e| e.flow[s] == Flow::Copy && !e.by_source(s)),
        exchanges: ev.iter().filter(|e| e.flow == [Flow::Copy; 2]).count(),
        faithful: count(&|s, e| e.flow[s] == Flow::Copy && e.faithful[s]),
        copies_occupied: count(&|s, e| e.flow[s] == Flow::Copy && e.occupied[s]),
        faithful_occupied: count(&|s, e| e.flow[s] == Flow::Copy && e.faithful[s] && e.occupied[s]),
        deaths: u.deaths(),
        disease_deaths: 2 * u.diseased().len(),
        collisions: ev.len(),
        mean_depth,
        methods,
        no_method,
        nets,
        novel: 0,
        established: 0,
        ..eco
    }
}

/// Census for [`Stats::methods`], [`Stats::no_method`] and [`Stats::nets`] over the cells `occ`.
fn methods(u: &Universe, occ: &[usize]) -> (Vec<(Method, u32, u32)>, usize, [u32; 4]) {
    let mut seen: HashMap<&[u8], (Option<Method>, bool, Option<Net>)> = HashMap::new();
    let mut count: BTreeMap<Method, (u32, u32)> = BTreeMap::new();
    let (mut none, mut nets) = (0, [0; 4]);
    for &i in occ {
        let (found, slow, net) = *seen.entry(u.cell(i)).or_insert_with(|| match u.method(i) {
            Some(m) => (Some(m), false, u.net(i)),
            None => (method::within(u.machine(), u.cell(i), u.config().time.max_steps), true, u.net(i)),
        });
        nets[net.map_or(3, |n| n as usize)] += 1;
        none += slow as usize;
        if let Some(m) = found {
            let c = count.entry(m).or_default();
            (c.0, c.1) = (c.0 + !slow as u32, c.1 + slow as u32);
        }
    }
    let mut all: Vec<(Method, u32, u32)> = count.into_iter().map(|(m, (n, slow))| (m, n, slow)).collect();
    all.sort_by_key(|&(_, n, slow)| std::cmp::Reverse((n, slow)));
    (all, none, nets)
}

/// exp(Shannon entropy) of a set of counts: the number of equally common types with the same diversity.
fn effective(counts: impl Iterator<Item = u32> + Clone) -> f64 {
    let n: f64 = counts.clone().map(f64::from).sum();
    if n == 0.0 {
        return 0.0;
    }
    (-counts.filter(|&c| c > 0).map(|c| c as f64 / n).map(|p| p * p.ln()).sum::<f64>()).exp()
}

/// Every cell's genotype; `None` for cells that are not live (empty or debris).
pub fn genotype_ids(u: &Universe) -> Vec<Option<u64>> {
    let class = detect::classes(u.machine());
    let (mut buf, mut rev) = (Vec::new(), Vec::new());
    let (l, p) = (u.cell(0).len() as f64, class.iter().filter(|&&c| c != 0).count() as f64 / 256.0);
    let dense = (l * p + 4.0 * (l * p * (1.0 - p)).sqrt()).ceil() as usize;
    let id = |i| {
        let c = u.cell(i);
        let live = c.iter().any(|&b| b != 0) && (c.iter().filter(|&&b| class[b as usize] != 0).count() >= dense || detect::signature(&class, c).len() >= 3);
        live.then(|| {
            // genotype = the instruction sequence, in whichever orientation sorts first
            buf.clear();
            buf.extend(c.iter().copied().filter(|&b| class[b as usize] != 0));
            rev.clear();
            rev.extend(buf.iter().rev());
            rng::hash(0, std::cmp::min(&buf, &rev))
        })
    };
    (0..u.cells()).map(id).collect()
}

/// Live cells grouped by genotype: (occupied cells, [(count, genotype, first cell)] most common first).
pub fn genotypes(u: &Universe) -> (usize, Vec<(u32, u64, u32)>) {
    let occupied = (0..u.cells()).filter(|&i| u.cell(i).iter().any(|&b| b != 0)).count();
    let mut ids: Vec<(u64, u32)> = genotype_ids(u).into_iter().enumerate().filter_map(|(i, g)| Some((g?, i as u32))).collect();
    ids.sort_unstable();
    let mut groups: Vec<(u32, u64, u32)> = ids.chunk_by(|x, y| x.0 == y.0).map(|r| (r.len() as u32, r[0].0, r[0].1)).collect();
    groups.sort_unstable_by(|x, y| y.cmp(x));
    (occupied, groups)
}

/// A program's skeleton k-mers: its instruction sequence with data removed, cut into runs of
/// 4 instructions, each stored in the orientation that sorts first. Shifted, reversed and
/// respaced copies of a program share them.
pub fn skeleton(class: &[u8; 256], cell: &[u8]) -> Vec<u32> {
    let ops: Vec<u8> = cell.iter().copied().filter(|&b| class[b as usize] != 0).collect();
    let pack = |w: &mut dyn Iterator<Item = &u8>| w.fold(0u32, |h, &b| h << 8 | b as u32);
    let mut s: Vec<u32> = ops.windows(4).map(|w| pack(&mut w.iter()).min(pack(&mut w.iter().rev()))).collect();
    s.sort_unstable();
    s.dedup();
    s
}

/// Do two skeletons share at least half of the smaller one's k-mers (and have >= 3 each)?
pub fn kin(a: &[u32], b: &[u32]) -> bool {
    let m = a.len().min(b.len());
    m >= 3 && 2 * shared(a, b) >= m
}

/// Genotype and species statistics; fields not about ecology are left at their defaults.
fn ecology(u: &Universe) -> Stats {
    let class = detect::classes(u.machine());
    let (occupied, groups) = genotypes(u);
    let min = abundant_min(u.cells());
    let abundant: Vec<(u64, u32, u32)> = groups.iter().take_while(|g| g.0 >= min).map(|g| (g.1, g.0, g.2)).collect();
    // species: single-linkage over the most common abundant genotypes by shared skeleton
    let reps: Vec<(u32, Vec<u32>)> =
        groups.iter().take_while(|g| g.0 >= min).take(256).map(|g| (g.0, skeleton(&class, u.cell(g.2 as usize)))).collect();
    let mut root: Vec<usize> = (0..reps.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for i in 0..reps.len() {
        for j in 0..i {
            if kin(&reps[i].1, &reps[j].1) {
                let (a, b) = (find(&mut root, i), find(&mut root, j));
                root[a] = b;
            }
        }
    }
    let mut per_species = vec![0u32; reps.len()];
    for i in 0..reps.len() {
        per_species[find(&mut root, i)] += reps[i].0;
    }
    Stats {
        occupied,
        live: groups.iter().map(|g| g.0 as usize).sum(),
        genotypes: groups.len(),
        eff_genotypes: effective(groups.iter().map(|g| g.0)),
        top_genotype: groups.first().map_or(0, |g| g.0 as usize),
        top_gid: groups.first().map_or(0, |g| g.1),
        top_ops: groups.first().map_or(0, |g| u.cell(g.2 as usize).iter().filter(|&&b| class[b as usize] != 0).count()),
        species: per_species.iter().filter(|&&c| c > 0).count(),
        eff_species: effective(per_species.iter().copied()),
        abundant,
        ..Default::default()
    }
}

/// Size of the intersection of two sorted, deduplicated sets.
pub fn shared<T: Ord>(a: &[T], b: &[T]) -> usize {
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, n) = (i + 1, j + 1, n + 1),
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn respaced_and_reversed_programs_are_kin() {
        let class = detect::classes(&*crate::machine::build(&crate::machine::bff()).unwrap());
        let a = b"     [    {      .>       ]     >.    {             [     ,     ";
        let respaced = b"[{.>   ]>   .{[,";
        let reversed: Vec<u8> = a.iter().rev().copied().collect();
        let other = b"+-+-<<>>,,..++--";
        let (sa, so) = (skeleton(&class, a), skeleton(&class, other));
        assert!(kin(&sa, &skeleton(&class, respaced)) && kin(&sa, &skeleton(&class, &reversed)));
        assert!(!kin(&sa, &so) && !kin(&sa, &[]));
    }

    #[test]
    fn noise_is_simple_and_copies_are_complex() {
        let mut r = Rng::new(3);
        let noise: Vec<u8> = (0..1 << 16).map(|_| r.next_u64() as u8).collect();
        let (hoe_noise, h, _) = high_order_entropy(&noise);
        assert!(h > 7.9 && hoe_noise.abs() < 0.1, "noise hoe {hoe_noise}");
        let copies: Vec<u8> = noise[..64].iter().copied().cycle().take(1 << 16).collect();
        let (hoe_copies, _, _) = high_order_entropy(&copies);
        assert!(hoe_copies > 4.0, "copies hoe {hoe_copies}");
    }
}
