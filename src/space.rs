//! Space law: neighbourhoods and the per-epoch collision schedule.

use crate::config::Space;
use crate::rng::Rng;

pub enum Topology {
    WellMixed { n: usize },
    Ring { n: usize, r: usize },
    Grid { w: usize, h: usize, r: usize, wrap: bool },
    /// Compressed adjacency: neighbours of `i` are `adj[off[i]..off[i + 1]]`.
    Graph { off: Vec<u32>, adj: Vec<u32> },
}

impl Topology {
    /// `seed` feeds only graph generation, so a snapshot rebuilds the identical space.
    pub fn build(space: &Space, n: usize, seed: u64) -> Result<Self, String> {
        Ok(match *space {
            Space::WellMixed => Topology::WellMixed { n },
            Space::Ring { radius } => Topology::Ring { n, r: radius as usize },
            Space::Grid { width, radius, wrap } => {
                let w = width as usize;
                Topology::Grid { w, h: n / w, r: radius as usize, wrap }
            }
            Space::Graph { degree, rewire, ref edges } => {
                let mut lists = vec![Vec::new(); n];
                let mut link = |a: usize, b: usize| {
                    if a != b {
                        lists[a].push(b as u32);
                        lists[b].push(a as u32);
                    }
                };
                if let Some(path) = edges {
                    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
                    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')) {
                        let mut it = line.split_whitespace().map(str::parse::<usize>);
                        match (it.next(), it.next()) {
                            (Some(Ok(a)), Some(Ok(b))) if a < n && b < n => link(a, b),
                            _ => return Err(format!("{path}:{}: expected two cell indices below {n}", i + 1)),
                        }
                    }
                } else {
                    // Watts–Strogatz: ring lattice of `degree`, each edge rewired with probability `rewire`.
                    let mut rng = Rng::new(seed);
                    for i in 0..n {
                        for j in 1..=(degree as usize / 2) {
                            let t = if rng.unit() < rewire { rng.below(n as u64) as usize } else { (i + j) % n };
                            link(i, t);
                        }
                    }
                }
                let mut off = vec![0u32];
                let mut adj = Vec::new();
                for l in lists {
                    adj.extend(l);
                    off.push(adj.len() as u32);
                }
                Topology::Graph { off, adj }
            }
        })
    }

    pub fn cells(&self) -> usize {
        match self {
            Topology::WellMixed { n } | Topology::Ring { n, .. } => *n,
            Topology::Grid { w, h, .. } => w * h,
            Topology::Graph { off, .. } => off.len() - 1,
        }
    }

    /// A uniformly random neighbour of `i`, if it has one.
    pub fn neighbor(&self, i: usize, rng: &mut Rng) -> Option<usize> {
        match *self {
            Topology::WellMixed { n } => Some((i + 1 + rng.below(n as u64 - 1) as usize) % n),
            Topology::Ring { n, r } => {
                let k = rng.below(2 * r as u64) as usize; // offsets -r..=r without 0
                let d = if k < r { n - (r - k) % n } else { k - r + 1 };
                Some((i + d) % n)
            }
            Topology::Grid { w, h, r, wrap } => {
                let side = 2 * r + 1;
                loop {
                    let mut k = rng.below((side * side - 1) as u64) as usize;
                    if k >= side * side / 2 {
                        k += 1; // skip the centre
                    }
                    let x = (i % w + k % side) as isize - r as isize;
                    let y = (i / w + k / side) as isize - r as isize;
                    if wrap {
                        return Some(y.rem_euclid(h as isize) as usize * w + x.rem_euclid(w as isize) as usize);
                    }
                    if (0..w as isize).contains(&x) && (0..h as isize).contains(&y) {
                        return Some(y as usize * w + x as usize);
                    }
                }
            }
            Topology::Graph { ref off, ref adj } => {
                let (s, e) = (off[i] as usize, off[i + 1] as usize);
                (s < e).then(|| adj[s + rng.below((e - s) as u64) as usize] as usize)
            }
        }
    }

    /// This epoch's disjoint ordered collision pairs. Well-mixed: shuffle and pair off. Otherwise
    /// (paper, §2.2): visit cells in random order, pick a random neighbour, pair if both are free.
    pub fn pair(&self, rng: &mut Rng, perm: &mut Vec<u32>, taken: &mut Vec<bool>, out: &mut Vec<(u32, u32)>) {
        let n = self.cells();
        perm.clear();
        perm.extend(0..n as u32);
        rng.shuffle(perm);
        out.clear();
        if let Topology::WellMixed { .. } = self {
            out.extend(perm.chunks_exact(2).map(|p| (p[0], p[1])));
            return;
        }
        taken.clear();
        taken.resize(n, false);
        for &p in perm.iter() {
            if taken[p as usize] {
                continue;
            }
            match self.neighbor(p as usize, rng) {
                Some(q) if q != p as usize && !taken[q] => {
                    taken[p as usize] = true;
                    taken[q] = true;
                    out.push((p, q as u32));
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_pairs(t: &Topology, max_dist: impl Fn(usize, usize) -> bool) {
        let mut rng = Rng::new(1);
        let (mut perm, mut taken, mut out) = (vec![], vec![], vec![]);
        t.pair(&mut rng, &mut perm, &mut taken, &mut out);
        assert!(out.len() > t.cells() / 4, "too few pairs: {}", out.len());
        let mut seen = vec![false; t.cells()];
        for &(a, b) in &out {
            assert!(!seen[a as usize] && !seen[b as usize] && a != b, "pairs overlap");
            seen[a as usize] = true;
            seen[b as usize] = true;
            assert!(max_dist(a as usize, b as usize), "{a}-{b} too far");
        }
    }

    #[test]
    fn pairs_are_disjoint_and_local() {
        check_pairs(&Topology::WellMixed { n: 101 }, |_, _| true);
        check_pairs(&Topology::Ring { n: 500, r: 3 }, |a, b| {
            let d = a.abs_diff(b);
            d.min(500 - d) <= 3
        });
        let (w, r) = (40usize, 2usize);
        check_pairs(&Topology::Grid { w, h: 30, r, wrap: false }, |a, b| {
            (a % w).abs_diff(b % w) <= r && (a / w).abs_diff(b / w) <= r
        });
        let g = Topology::build(&Space::Graph { degree: 4, rewire: 0.1, edges: None }, 300, 9).unwrap();
        let Topology::Graph { off, adj } = &g else { unreachable!() };
        let (off, adj) = (off.clone(), adj.clone());
        check_pairs(&g, |a, b| adj[off[a] as usize..off[a + 1] as usize].contains(&(b as u32)));
    }
}
