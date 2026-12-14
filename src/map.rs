//! Map of physics: describe a universe's laws as features, and tabulate how often life appears
//! for each law value across many generated universes.

use crate::config::{Config, Space};
use crate::machine::{CopyInto, MachineCfg, PRIMS};
use std::collections::BTreeMap;

/// Raw law values, one CSV column each.
pub fn features(c: &Config) -> Vec<(&'static str, String)> {
    let MachineCfg::Head(h) = &c.machine;
    let enc = |p: &str| h.ops.get(p).map_or(0, |s| s.bytes().map_or(0, |b| b.len()));
    let (space, reach) = match &c.space {
        Space::WellMixed => ("well_mixed", 0),
        Space::Ring { radius } => ("ring", *radius),
        Space::Grid { radius, .. } => ("grid", *radius),
        Space::Graph { degree, .. } => ("graph", *degree),
    };
    let mut f = vec![
        ("space", space.to_string()),
        ("reach", reach.to_string()),
        ("cells", c.matter.cells.to_string()),
        ("cell_len", c.matter.cell_len.to_string()),
        ("max_steps", c.time.max_steps.to_string()),
        ("mutation_rate", c.mutation_rate.to_string()),
        ("decay_rate", c.decay_rate.to_string()),
        ("copy_into", format!("{:?}", h.copy_into).to_lowercase()),
        ("copy_cost", h.cost.get("copy_01").copied().unwrap_or(1).to_string()),
        ("energy_regen", c.energy.map_or("none".into(), |e| e.regen.to_string())),
        ("op_bytes", PRIMS[1..].iter().map(|p| enc(p)).sum::<usize>().to_string()),
    ];
    f.extend(PRIMS[1..].iter().map(|p| (*p, enc(p).to_string())));
    f
}

/// Laws coarsened into a few values each, for tabulating.
pub fn bins(c: &Config) -> Vec<(String, String)> {
    let MachineCfg::Head(h) = &c.machine;
    let rate = |x: f64, cut: f64| match x {
        0.0 => "0".to_string(),
        x if x < cut => format!("<{cut}"),
        _ => format!(">={cut}"),
    };
    let has = |p: &str| h.ops.contains_key(p);
    let op_bytes: usize = h.ops.values().map(|s| s.bytes().map_or(0, |b| b.len())).sum();
    let mut b = vec![
        ("space".into(), features(c)[0].1.clone()),
        ("cell_len".into(), c.matter.cell_len.to_string()),
        ("max_steps".into(), c.time.max_steps.to_string()),
        ("mutation".into(), rate(c.mutation_rate, 3e-4)),
        ("decay".into(), rate(c.decay_rate, 1e-3)),
        ("copy_into".into(), if h.copy_into == CopyInto::Any { "any" } else { "zero" }.into()),
        ("copy_cost".into(), format!("{:>2}", h.cost.get("copy_01").copied().unwrap_or(1))),
        // whole-cell copies one collision can afford (~4 loop instructions per copied byte)
        ("copy_budget".into(), {
            let r = c.time.max_steps as f64 / (c.matter.cell_len as f64 * (h.cost.get("copy_01").copied().unwrap_or(1) + 4) as f64);
            if r < 1.0 { "<1" } else if r < 4.0 { "1-4" } else if r < 16.0 { "4-16" } else { ">=16" }.into()
        }),
        ("energy".into(), if c.energy.is_some() { "on" } else { "off" }.into()),
        ("op_bytes".into(), ["<=15", "16-25", "26-35", ">35"][match op_bytes { 0..=15 => 0, 16..=25 => 1, 26..=35 => 2, _ => 3 }].into()),
        ("can_copy".into(), if has("copy_01") || has("copy_10") { "yes" } else { "no" }.into()),
        ("can_loop".into(), if has("loop_start") && has("loop_end") { "yes" } else { "no" }.into()),
    ];
    b.extend(PRIMS[1..].iter().map(|p| (format!("has {p}"), if has(p) { "yes" } else { "no" }.to_string())));
    b
}

/// A self-replication chain this deep is far above a random soup's (< 3) but short of life.
pub const DEEP: u16 = 8;

/// For every (law, value): universes, % with chains >= `DEEP`, % that showed life, % still alive.
pub fn marginals(rows: &[(Vec<(String, String)>, u16, bool, bool)]) -> String {
    let mut t: BTreeMap<(String, String), (usize, usize, usize, usize)> = BTreeMap::new();
    for (bins, peak, life, alive) in rows {
        for kv in bins {
            let e = t.entry(kv.clone()).or_default();
            *e = (e.0 + 1, e.1 + (*peak >= DEEP) as usize, e.2 + *life as usize, e.3 + *alive as usize);
        }
    }
    let pct = |k: usize, n: usize| 100.0 * k as f64 / n.max(1) as f64;
    let (life, alive) = rows.iter().fold((0, 0), |(l, a), r| (l + r.2 as usize, a + r.3 as usize));
    let mut s = format!(
        "{} universes: life in {} ({:.1}%), still alive at the end in {} ({:.1}%)\n\
         deep% = self-replication chains >= {DEEP} generations; life% = >= {}; alive% = still self-copying at the end\n\n\
         {:<18} {:<10} {:>6} {:>7} {:>7} {:>7}\n",
        rows.len(), life, pct(life, rows.len()), alive, pct(alive, rows.len()), crate::universe::LIFE_DEPTH,
        "law", "value", "n", "deep%", "life%", "alive%"
    );
    let mut last = String::new();
    for ((law, value), (n, d, l, a)) in t {
        if law != last {
            s.push('\n');
            last = law.clone();
        }
        s += &format!("{law:<18} {value:<10} {n:>6} {:>7.1} {:>7.1} {:>7.1}\n", pct(d, n), pct(l, n), pct(a, n));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::generate;

    #[test]
    fn features_and_marginals() {
        let c = generate(3, 4096, 100);
        let f = features(&c);
        assert_eq!(f.len(), 11 + PRIMS.len() - 1);
        let rows = vec![(bins(&c), 20, true, false), (bins(&c), 9, false, false), (bins(&c), 1, false, false)];
        let t = marginals(&rows);
        assert!(t.starts_with("3 universes: life in 1 (33.3%), still alive at the end in 0 (0.0%)"), "{t}");
        // every law row covers all 3 universes: 2 deep, 1 with life, 0 alive
        assert!(t.contains(&format!("{:<18} {:<10} {:>6} {:>7.1} {:>7.1} {:>7.1}", "energy", if c.energy.is_some() { "on" } else { "off" }, 3, 66.7, 33.3, 0.0)), "{t}");
    }
}
