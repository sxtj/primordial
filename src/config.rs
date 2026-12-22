//! Universe laws as data. A [`Config`] fully determines a universe: same config, same history.

use crate::machine::{CopyInto, HeadCfg, MachineCfg, PRIMS, Symbols};
use crate::rng::{Rng, mix};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Master seed: every random choice in the universe derives from it.
    pub seed: u64,
    /// Chance that each byte is replaced by a random byte, per epoch (background radiation).
    #[serde(default)]
    pub mutation_rate: f64,
    /// Chance that each byte decays to zero (free substrate), per epoch.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub decay_rate: f64,
    /// Chance that each cell dies per epoch: its bytes are reclaimed as zeros (free substrate).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub death_rate: f64,
    pub space: Space,
    pub matter: Matter,
    pub machine: MachineCfg,
    pub time: Time,
    /// Optional energy law. Without it every collision may spend `time.max_steps`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<Energy>,
    /// Optional disease law. Without it, meeting your own kind is harmless.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disease: Option<Disease>,
    /// Hand-written programs dropped into random cells at epoch 0.
    #[serde(default, rename = "program", skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<Program>,
    #[serde(default)]
    pub output: Output,
}

/// Space law: which cells can collide.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Space {
    /// 0-D primordial soup: any two cells may meet.
    WellMixed,
    /// 1-D linear memory on a ring: cells meet neighbours within `radius`.
    Ring { radius: u32 },
    /// 2-D grid of `cells / width` rows: cells meet within Chebyshev distance `radius`.
    Grid {
        width: u32,
        radius: u32,
        #[serde(default)]
        wrap: bool,
    },
    /// Graph memory: an edge-list file ("a b" per line), else a seeded small-world graph.
    Graph {
        #[serde(default)]
        degree: u32,
        #[serde(default)]
        rewire: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edges: Option<String>,
    },
}

/// Matter law: memory is `cells` blocks of `cell_len` bytes, each byte code and data at once.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matter {
    pub cells: u32,
    pub cell_len: u32,
    #[serde(default)]
    pub init: Init,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Init {
    #[default]
    Random,
    Zero,
}

/// Time law: epochs to run, and the step budget of a single collision.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Time {
    pub epochs: u64,
    pub max_steps: u32,
}

/// Energy law: each cell stores up to `capacity`, gains `regen` per epoch; colliding cells pool
/// their energy as the step budget and split what is left in proportion to what they brought.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Energy {
    pub capacity: u32,
    pub regen: u32,
    /// Starvation: a cell whose energy is 0 after the collisions dies (bytes reclaimed as zeros).
    #[serde(default, skip_serializing_if = "is_false")]
    pub starve: bool,
    /// Patchy income: with `patch` > 0, slots form a checkerboard of `patch`-wide squares (grid; on
    /// other spaces, runs of `patch` cells by index) that gain `regen * (1 + contrast)` (rich) or
    /// `regen * (1 - contrast)` (poor) per epoch. Mean income is unchanged; 0 = uniform.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub patch: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub contrast: f64,
}

impl Energy {
    /// Income of every slot per epoch; empty when uniform (every slot gains `regen`).
    pub fn regen_map(&self, space: &Space, cells: usize) -> Vec<u32> {
        if self.patch == 0 {
            return Vec::new();
        }
        let p = self.patch as usize;
        let (rich, poor) = ((self.regen as f64 * (1.0 + self.contrast)).round() as u32, (self.regen as f64 * (1.0 - self.contrast)).round() as u32);
        (0..cells)
            .map(|i| {
                let block = match space {
                    Space::Grid { width, .. } => i % *width as usize / p + i / *width as usize / p,
                    _ => i / p,
                };
                if block % 2 == 0 { rich } else { poor }
            })
            .collect()
    }
}

/// Disease law: when two non-empty cells are paired and `target` matches them, both die before
/// their collision runs, with probability `rate`, in epochs `start..end`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disease {
    pub rate: f64,
    #[serde(default)]
    pub start: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<u64>,
    #[serde(default)]
    pub target: Target,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// Pairs holding the same program (`detect::same_program`; two cells of pure data also match).
    #[default]
    Same,
    /// Any pair of non-empty cells: the control that kills without looking at the program.
    Random,
    /// Pairs that copy the same way, whatever they look like: both cells are run alone and their
    /// [`crate::method`]s compared. A cell with no method never matches.
    Method,
    /// Pairs whose copies come out arranged the same way ([`crate::net`]: mirrored, forward or other),
    /// however they move and however often they write each byte. No arrangement never matches.
    Net,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    /// Program bytes; zero-padded to `cell_len`.
    pub code: Symbols,
    #[serde(default = "one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}

fn is_false(x: &bool) -> bool {
    !x
}

fn is_zero_u32(x: &u32) -> bool {
    *x == 0
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// What a run writes. `*_every = 0` disables that output.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    pub metrics_every: u64,
    pub snapshot_every: u64,
    pub frame_every: u64,
    pub events_every: u64,
    /// Stop once high-order entropy reaches this (saves compute after a transition).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_at_complexity: Option<f64>,
    /// Stop this many epochs after life is first detected (a self-replication chain
    /// `LIFE_DEPTH` deep), leaving time to see whether it persists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_after_life: Option<u64>,
}

impl Default for Output {
    fn default() -> Self {
        Output {
            metrics_every: 64,
            snapshot_every: 0,
            frame_every: 0,
            events_every: 0,
            stop_at_complexity: None,
            stop_after_life: None,
        }
    }
}

fn check(ok: bool, msg: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(msg.into()) }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("config serializes")
    }

    pub fn validate(&self) -> Result<(), String> {
        let (n, l) = (self.matter.cells, self.matter.cell_len);
        check(n >= 2, "matter.cells must be >= 2")?;
        check((1..=32767).contains(&l), "matter.cell_len must be in 1..=32767")?;
        check(n as u64 * l as u64 <= u32::MAX as u64, "memory (cells * cell_len) must stay below 4 GiB")?;
        check((0.0..=1.0).contains(&self.mutation_rate), "mutation_rate must be in [0, 1]")?;
        check((0.0..=1.0).contains(&self.decay_rate), "decay_rate must be in [0, 1]")?;
        check((0.0..=1.0).contains(&self.death_rate), "death_rate must be in [0, 1]")?;
        check(self.time.max_steps >= 1, "time.max_steps must be >= 1")?;
        if let Some(e) = &self.energy {
            check((0.0..=1.0).contains(&e.contrast), "energy.contrast must be in [0, 1]")?;
        }
        if let Some(d) = &self.disease {
            check((0.0..=1.0).contains(&d.rate), "disease.rate must be in [0, 1]")?;
            check(d.end.is_none_or(|e| e > d.start), "disease.end must be after disease.start")?;
        }
        check(self.seed <= i64::MAX as u64, "seed must fit in 63 bits (TOML integers are signed)")?;
        match &self.space {
            Space::WellMixed => {}
            Space::Ring { radius } => check(*radius >= 1, "space.radius must be >= 1")?,
            Space::Grid { width, radius, .. } => {
                check(*width >= 1 && n % width == 0, "space.width must divide matter.cells")?;
                check(*radius >= 1, "space.radius must be >= 1")?;
            }
            Space::Graph { degree, rewire, edges } => {
                check(edges.is_some() || *degree >= 2, "space.degree must be >= 2 without an edges file")?;
                check((0.0..=1.0).contains(rewire), "space.rewire must be in [0, 1]")?;
            }
        }
        for p in &self.programs {
            check(p.code.bytes()?.len() <= l as usize, "program longer than matter.cell_len")?;
        }
        crate::machine::build(&self.machine).map(|_| ())
    }
}

/// Expand a config whose optional `[sweep]` table maps dotted keys to value lists into one config
/// per point of the cartesian product. `replicates = N` repeats every point with derived seeds.
pub fn expand(text: &str) -> Result<Vec<(String, Config)>, String> {
    let mut root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut sweep = match root.remove("sweep") {
        Some(toml::Value::Table(t)) => t,
        None => toml::Table::new(),
        Some(_) => return Err("[sweep] must be a table".into()),
    };
    let reps = match sweep.remove("replicates") {
        Some(v) => v.as_integer().filter(|&r| r >= 1).ok_or("sweep.replicates must be a positive integer")? as u64,
        None => 1,
    };
    let mut points = vec![(String::new(), root)];
    for (key, vals) in sweep {
        let vals = vals.as_array().ok_or(format!("sweep.{key} must be an array"))?;
        let mut next = Vec::with_capacity(points.len() * vals.len());
        for (label, t) in &points {
            for v in vals {
                let mut t = t.clone();
                set(&mut t, &key, v.clone())?;
                next.push((format!("{label}{key}={v} "), t));
            }
        }
        points = next;
    }
    let mut out = Vec::new();
    for (label, t) in points {
        let cfg: Config = toml::Value::Table(t).try_into().map_err(|e: toml::de::Error| format!("{label}: {e}"))?;
        for r in 0..reps {
            let mut c = cfg.clone();
            if reps > 1 {
                c.seed = mix(cfg.seed.wrapping_add(r)) >> 1;
            }
            c.validate().map_err(|e| format!("{label}: {e}"))?;
            let tag = if reps > 1 { format!("{label}rep={r}") } else { label.trim_end().to_string() };
            out.push((tag, c));
        }
    }
    Ok(out)
}

/// Parse `text` with `key=value` overrides (dotted keys; values in TOML syntax, bare words as strings).
pub fn with_overrides(text: &str, sets: &[&str]) -> Result<Config, String> {
    let mut root: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    for kv in sets {
        let (k, v) = kv.split_once('=').ok_or(format!("--set {kv}: expected key=value"))?;
        let v = match format!("v = {v}").parse::<toml::Table>() {
            Ok(mut t) => t.remove("v").unwrap(),
            Err(_) => toml::Value::String(v.into()),
        };
        set(&mut root, k.trim(), v)?;
    }
    let c: Config = toml::Value::Table(root).try_into().map_err(|e: toml::de::Error| e.to_string())?;
    c.validate()?;
    Ok(c)
}

fn set(t: &mut toml::Table, key: &str, v: toml::Value) -> Result<(), String> {
    let mut parts: Vec<&str> = key.split('.').collect();
    let last = parts.pop().unwrap();
    let mut cur = t;
    for p in parts {
        cur = cur
            .entry(p)
            .or_insert_with(|| toml::Value::Table(toml::Table::new()))
            .as_table_mut()
            .ok_or_else(|| format!("sweep key `{key}`: `{p}` is not a table"))?;
    }
    cur.insert(last.into(), v);
    Ok(())
}

/// Procedurally generate a universe's laws at a fixed scale (so maps compare laws, not sizes):
/// random space; instruction set = a random subset of primitives, each encoded by 1-4 random byte
/// values (byte 0 stays data); copy laws (energy cost, copy-into-zero); time; energy; mutation; decay.
pub fn generate(seed: u64, cells: u32, epochs: u64) -> Config {
    let seed = seed & i64::MAX as u64;
    let mut r = Rng::new(seed);
    let width = (1..=cells.isqrt()).rev().find(|w| cells % w == 0).unwrap_or(1);
    let space = match r.below(4) {
        0 => Space::WellMixed,
        1 => Space::Ring { radius: 1 + r.below(4) as u32 },
        2 => Space::Grid { width, radius: 1 + r.below(3) as u32, wrap: r.below(2) == 1 },
        _ => Space::Graph { degree: 2 * (1 + r.below(4) as u32), rewire: (r.unit() * 30.0).round() / 100.0, edges: None },
    };
    let mut free: Vec<u8> = (1..=255).collect();
    r.shuffle(&mut free);
    let mut ops = BTreeMap::new();
    let mut taken = 0;
    for name in &PRIMS[1..] {
        if r.below(4) != 0 {
            let k = 1 + r.below(4) as usize;
            ops.insert(name.to_string(), Symbols::Bytes(free[taken..taken + k].to_vec()));
            taken += k;
        }
    }
    let mut cost = BTreeMap::new();
    if r.below(2) == 0 {
        let c = 2u32 << r.below(5); // copying costs 2..32x a normal instruction
        cost.insert("copy_01".to_string(), c);
        cost.insert("copy_10".to_string(), c);
    }
    // 1 in 4: copies land only on zero bytes (sterile in random soups without free substrate)
    let copy_into = if r.below(4) != 0 { CopyInto::Any } else { CopyInto::Zero };
    let max_steps = 1u32 << (10 + r.below(4));
    let log_uniform = |r: &mut Rng, lo: f64, hi: f64| (10f64.powf(lo + (hi - lo) * r.unit()) * 1e7).round() / 1e7;
    let mutation_rate = if r.below(4) == 0 { 0.0 } else { log_uniform(&mut r, -5.0, -2.5) };
    let decay_rate = if r.below(2) == 0 { 0.0 } else { log_uniform(&mut r, -4.0, -2.0) };
    let energy = (r.below(2) == 0).then(|| Energy { capacity: max_steps, regen: max_steps / (1 + r.below(8) as u32), starve: false, patch: 0, contrast: 0.0 });
    Config {
        seed,
        mutation_rate,
        decay_rate,
        death_rate: 0.0,
        space,
        matter: Matter { cells, cell_len: [16, 32, 64][r.below(3) as usize], init: Init::Random },
        machine: MachineCfg::Head(HeadCfg { ops, cost, copy_into, schedule: Default::default() }),
        time: Time { epochs, max_steps },
        energy,
        disease: None,
        programs: Vec::new(),
        output: Output { metrics_every: 128, ..Output::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"
seed = 7
mutation_rate = 0.0
[space]
kind = "well_mixed"
[matter]
cells = 64
cell_len = 16
[machine]
kind = "head"
ops = { loop_start = "[", loop_end = "]" }
[time]
epochs = 10
max_steps = 64
"#;

    #[test]
    fn sweep_is_a_cartesian_product_with_replicates() {
        let text = format!("{BASE}\n[sweep]\nmutation_rate = [0.0, 0.001]\n\"time.max_steps\" = [8, 16, 32]\nreplicates = 2\n");
        let runs = expand(&text).unwrap();
        assert_eq!(runs.len(), 12);
        assert_eq!(runs.iter().filter(|(_, c)| c.time.max_steps == 16 && c.mutation_rate == 0.001).count(), 2);
        assert_ne!(runs[0].1.seed, runs[1].1.seed);
    }

    #[test]
    fn generated_universes_round_trip_through_toml() {
        for s in 0..32 {
            let c = generate(s, 4096, 100);
            let back = Config::parse(&c.to_toml()).unwrap();
            assert_eq!(back.to_toml(), c.to_toml());
        }
    }

    #[test]
    fn patchy_income_is_a_checkerboard_with_the_same_mean() {
        let e = Energy { capacity: 100, regen: 10, starve: true, patch: 2, contrast: 0.5 };
        let m = e.regen_map(&Space::Grid { width: 4, radius: 1, wrap: true }, 16);
        assert_eq!(&m[..8], &[15, 15, 5, 5, 15, 15, 5, 5]);
        assert_eq!(&m[8..12], &[5, 5, 15, 15]);
        assert_eq!(m.iter().sum::<u32>(), 160);
        assert!(Energy { patch: 0, ..e }.regen_map(&Space::WellMixed, 16).is_empty());
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(Config::parse(&BASE.replace("max_steps", "max_stepz")).is_err());
        assert!(Config::parse(&BASE.replace("loop_start", "loop_strat")).is_err());
    }
}
