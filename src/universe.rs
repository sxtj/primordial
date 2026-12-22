//! A universe: memory + laws + clock. Stepping is a pure function of (state, config), so any
//! thread count gives the same history and a snapshot replays bit-for-bit.

use crate::config::{Config, Init, Output, Target};
use crate::detect::{self, Flow};
use crate::machine::{self, Exec, Machine, Step};
use crate::method::{self, Method};
use crate::net::{self, Net};
use crate::rng::{self, Rng, mix};
use crate::space::Topology;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::sync::Mutex;

/// One collision: cells `a` and `b` were concatenated (a first) and executed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interaction {
    pub a: u32,
    pub b: u32,
    pub exec: Exec,
    /// Bytes that changed in `a` and in `b`: memory modification / information exchange.
    pub changed: [u16; 2],
    /// Code that flowed into `a` (from `b`) and into `b` (from `a`); see [`detect`].
    pub flow: [Flow; 2],
    /// For each flow: the target now holds the source's program (see [`detect::same_program`]):
    /// a faithful copy, not a hybrid or a fragment.
    pub faithful: [bool; 2],
    /// Whether `a` and `b` held anything (a non-zero byte) before the collision.
    pub occupied: [bool; 2],
}

impl Interaction {
    /// Did the source's own code write the flow into side `target`? True when instructions in the
    /// source's half made at least as many copy-writes into the target as the target's own did.
    pub fn by_source(&self, target: usize) -> bool {
        let w = self.exec.copies;
        w[1 - target][target] > 0 && w[1 - target][target] >= w[target][target]
    }
}

/// A self-replication chain this many generations deep counts as life.
pub const LIFE_DEPTH: u16 = 16;

pub struct Universe {
    cfg: Config,
    epoch: u64,
    rng: Rng,
    mem: Vec<u8>,
    energy: Vec<u32>,
    /// Per-slot income when the energy law is patchy; empty when uniform.
    regen: Vec<u32>,
    space: Topology,
    machine: Box<dyn Machine>,
    // Reused per-epoch buffers: no allocation in steady state.
    perm: Vec<u32>,
    taken: Vec<bool>,
    pairs: Vec<(u32, u32)>,
    tapes: Vec<u8>,
    events: Vec<Interaction>,
    mutations: Vec<u32>,
    decays: Vec<u32>,
    /// Observation only (never feeds back into the dynamics): which founding cell each cell's
    /// content descends from, and how many self-made copies deep it is.
    lineage: Vec<u32>,
    depth: Vec<u16>,
    deepest_birth: u16,
    births: u32,
    deaths: u32,
    diseased: Vec<(u32, u32)>,
    /// Methods already measured, by cell content: a cache, not state (a method depends on nothing else).
    methods: HashMap<Box<[u8]>, Option<Method>>,
    /// The same for [`net::of`].
    nets: HashMap<Box<[u8]>, Option<Net>>,
}

const SNAP_MAGIC: &[u8; 8] = b"CUSNAP02";
const SNAP_MAGIC_V1: &[u8; 8] = b"CUSNAP01";
const SPACE_SALT: u64 = 0x5BACE;
const DISEASE_SALT: u64 = 0xD15EA5E;

impl Universe {
    pub fn new(cfg: Config) -> Result<Self, String> {
        cfg.validate()?;
        let (n, l) = (cfg.matter.cells as usize, cfg.matter.cell_len as usize);
        let mut rng = Rng::new(cfg.seed);
        let mut mem = vec![0u8; n * l];
        if cfg.matter.init == Init::Random {
            for c in mem.chunks_mut(8) {
                c.copy_from_slice(&rng.next_u64().to_le_bytes()[..c.len()]);
            }
        }
        for p in &cfg.programs {
            let code = p.code.bytes()?;
            for _ in 0..p.count {
                let cell = &mut mem[rng.below(n as u64) as usize * l..][..l];
                cell.fill(0);
                cell[..code.len()].copy_from_slice(&code);
            }
        }
        let energy = cfg.energy.map_or(Vec::new(), |e| vec![e.capacity; n]);
        Self::assemble(cfg, 0, rng, mem, energy, (0..n as u32).collect(), vec![0; n])
    }

    fn assemble(
        cfg: Config,
        epoch: u64,
        rng: Rng,
        mem: Vec<u8>,
        energy: Vec<u32>,
        lineage: Vec<u32>,
        depth: Vec<u16>,
    ) -> Result<Self, String> {
        let n = cfg.matter.cells as usize;
        Ok(Universe {
            regen: cfg.energy.map_or(Vec::new(), |e| e.regen_map(&cfg.space, n)),
            space: Topology::build(&cfg.space, n, mix(cfg.seed ^ SPACE_SALT))?,
            machine: machine::build(&cfg.machine)?,
            cfg,
            epoch,
            rng,
            mem,
            energy,
            perm: Vec::new(),
            taken: Vec::new(),
            pairs: Vec::new(),
            tapes: Vec::new(),
            events: Vec::new(),
            mutations: Vec::new(),
            decays: Vec::new(),
            lineage,
            depth,
            deepest_birth: 0,
            births: 0,
            deaths: 0,
            diseased: Vec::new(),
            methods: HashMap::new(),
            nets: HashMap::new(),
        })
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }
    /// Output settings are not laws, so they may change mid-history.
    pub fn set_output(&mut self, out: Output) {
        self.cfg.output = out;
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn machine(&self) -> &dyn Machine {
        &*self.machine
    }
    pub fn cells(&self) -> usize {
        self.cfg.matter.cells as usize
    }
    /// All memory, cell after cell (zero-copy view for renderers and analysis).
    pub fn memory(&self) -> &[u8] {
        &self.mem
    }
    pub fn cell(&self, i: usize) -> &[u8] {
        let l = self.cfg.matter.cell_len as usize;
        &self.mem[i * l..(i + 1) * l]
    }
    /// Per-cell energy; empty when the universe has no energy law.
    pub fn energy(&self) -> &[u32] {
        &self.energy
    }
    /// Collisions of the last epoch.
    pub fn events(&self) -> &[Interaction] {
        &self.events
    }
    /// Byte offsets mutated in the last epoch.
    pub fn mutations(&self) -> &[u32] {
        &self.mutations
    }
    /// Byte offsets that decayed to zero in the last epoch.
    pub fn decays(&self) -> &[u32] {
        &self.decays
    }
    /// Founding cell each cell's content descends from (follows every detected flow).
    pub fn lineage(&self) -> &[u32] {
        &self.lineage
    }
    /// Self-replication generations behind each cell's content.
    pub fn depth(&self) -> &[u16] {
        &self.depth
    }
    /// Deepest self-replication generation born in the last epoch (>= [`LIFE_DEPTH`] is life).
    pub fn deepest_birth(&self) -> u16 {
        self.deepest_birth
    }
    /// Copies cells made of themselves in the last epoch.
    pub fn births(&self) -> u32 {
        self.births
    }
    /// Non-empty cells reclaimed by the death or starvation law in the last epoch.
    pub fn deaths(&self) -> u32 {
        self.deaths
    }
    /// Pairs killed by the disease law in the last epoch (both cells; not counted in `deaths`).
    pub fn diseased(&self) -> &[(u32, u32)] {
        &self.diseased
    }

    /// Advance one epoch: pair, infect, collide, execute (in parallel), write back, recharge, mutate.
    pub fn step(&mut self, threads: usize) {
        let l = self.cfg.matter.cell_len as usize;
        self.space.pair(&mut self.rng, &mut self.perm, &mut self.taken, &mut self.pairs);
        self.infect(threads);
        let np = self.pairs.len();
        self.tapes.resize(np * 2 * l, 0);
        self.events.resize(np, Interaction::default());
        let class = detect::classes(&*self.machine);
        let world = World { m: &*self.machine, class, mem: &self.mem, energy: &self.energy, l, max: self.cfg.time.max_steps };
        world.collide_all(&self.pairs, &mut self.tapes, &mut self.events, threads);
        (self.deepest_birth, self.births) = (0, 0);
        for (t, ev) in self.tapes.chunks_exact(2 * l).zip(&self.events) {
            let (a, b) = (ev.a as usize, ev.b as usize);
            self.mem[a * l..(a + 1) * l].copy_from_slice(&t[..l]);
            self.mem[b * l..(b + 1) * l].copy_from_slice(&t[l..]);
            // content inherits its source's lineage; depth grows only on copies the source made itself
            let before = [(self.lineage[b], self.depth[b]), (self.lineage[a], self.depth[a])];
            for (side, cell) in [(0, a), (1, b)] {
                if ev.flow[side] != Flow::None {
                    let (lin, d) = before[side];
                    let born = ev.flow[side] == Flow::Copy && ev.by_source(side);
                    self.lineage[cell] = lin;
                    self.depth[cell] = d.saturating_add(born as u16);
                    if born {
                        self.deepest_birth = self.deepest_birth.max(self.depth[cell]);
                        self.births += 1;
                    }
                }
            }
            if !self.energy.is_empty() {
                let (ea, eb) = (self.energy[a] as u64, self.energy[b] as u64);
                let left = (ea + eb).saturating_sub(ev.exec.steps as u64);
                let na = if ea + eb == 0 { 0 } else { left * ea / (ea + eb) };
                self.energy[a] = na as u32;
                self.energy[b] = (left - na) as u32;
            }
        }
        self.deaths = 0; // after `infect`: disease deaths are counted apart, in `diseased`
        if let Some(en) = self.cfg.energy {
            if en.starve {
                self.starve();
            }
            if self.regen.is_empty() {
                for e in &mut self.energy {
                    *e = e.saturating_add(en.regen).min(en.capacity);
                }
            } else {
                for (e, r) in self.energy.iter_mut().zip(&self.regen) {
                    *e = e.saturating_add(*r).min(en.capacity);
                }
            }
        }
        self.mutate();
        self.decay();
        self.die();
        self.epoch += 1;
    }

    /// Disease law: kill matching pairs before they run. The coin is a hash of (seed, epoch, pair),
    /// not the main RNG, so a history equals its disease-free twin's until `start`. Dead pairs still
    /// collide, as any two empty slots do.
    fn infect(&mut self, threads: usize) {
        self.diseased.clear();
        let Some(d) = self.cfg.disease else { return };
        if self.epoch < d.start || d.end.is_some_and(|e| self.epoch >= e) {
            return;
        }
        let (m, l) = (&*self.machine, self.cfg.matter.cell_len as usize);
        match d.target {
            Target::Method => measure(&self.mem, l, &self.pairs, &mut self.methods, threads, |c| method::of(m, c)),
            Target::Net => measure(&self.mem, l, &self.pairs, &mut self.nets, threads, |c| net::of(m, c, self.cfg.time.max_steps)),
            Target::Same | Target::Random => {}
        }
        let class = detect::classes(&*self.machine);
        let key = mix(self.cfg.seed ^ DISEASE_SALT) ^ self.epoch;
        for &(a, b) in &self.pairs {
            let (ca, cb) = (self.cell(a as usize), self.cell(b as usize));
            let hit = full(ca)
                && full(cb)
                && match d.target {
                    Target::Same => detect::same_program(&class, ca, cb),
                    Target::Random => true,
                    Target::Method => self.methods[ca].is_some() && self.methods[ca] == self.methods[cb],
                    Target::Net => self.nets[ca].is_some() && self.nets[ca] == self.nets[cb],
                };
            if hit && Rng::new(mix(key) ^ ((a as u64) << 32 | b as u64)).unit() < d.rate {
                self.diseased.push((a, b));
            }
        }
        for i in 0..self.diseased.len() {
            let (a, b) = self.diseased[i];
            self.reclaim(a as usize);
            self.reclaim(b as usize);
        }
    }

    /// How cell `i` copies (see [`method`]).
    pub fn method(&self, i: usize) -> Option<Method> {
        let c = self.cell(i);
        self.methods.get(c).copied().unwrap_or_else(|| method::of(&*self.machine, c))
    }

    /// How the copies cell `i` makes come out (see [`net`]).
    pub fn net(&self, i: usize) -> Option<Net> {
        let c = self.cell(i);
        self.nets.get(c).copied().unwrap_or_else(|| net::of(&*self.machine, c, self.cfg.time.max_steps))
    }

    /// Decay law: bytes fall back to zero (free substrate) at `decay_rate` per byte per epoch.
    fn decay(&mut self) {
        self.decays.clear();
        let (mem, decays) = (&mut self.mem, &mut self.decays);
        sample(&mut self.rng, self.cfg.decay_rate, mem.len(), |_, i| {
            mem[i] = 0;
            decays.push(i as u32);
        });
    }

    /// Background mutation: each byte is replaced by a random byte at `mutation_rate` per epoch.
    fn mutate(&mut self) {
        self.mutations.clear();
        let (mem, muts) = (&mut self.mem, &mut self.mutations);
        sample(&mut self.rng, self.cfg.mutation_rate, mem.len(), |rng, i| {
            mem[i] = rng.next_u64() as u8;
            muts.push(i as u32);
        });
    }

    /// Death law: each cell dies at `death_rate` per epoch. Its bytes are reclaimed as zeros and
    /// whatever later fills it starts a new lineage; the slot keeps its energy.
    fn die(&mut self) {
        let mut dead = Vec::new();
        sample(&mut self.rng, self.cfg.death_rate, self.lineage.len(), |_, c| dead.push(c));
        dead.into_iter().for_each(|c| self.reclaim(c));
    }

    /// Starvation law: cells left with no energy after the collisions die.
    fn starve(&mut self) {
        for c in 0..self.energy.len() {
            if self.energy[c] == 0 {
                self.reclaim(c);
            }
        }
    }

    /// Kill cell `c`: zero its bytes and restart its lineage. Counted if it held anything.
    fn reclaim(&mut self, c: usize) {
        let l = self.cfg.matter.cell_len as usize;
        let cell = &mut self.mem[c * l..(c + 1) * l];
        if cell.iter().any(|&b| b != 0) {
            cell.fill(0);
            self.deaths += 1;
        }
        (self.lineage[c], self.depth[c]) = (c as u32, 0);
    }

    /// Fingerprint of the full dynamic state: equal hashes mean identical universes.
    pub fn hash(&self) -> u64 {
        let mut h = mix(self.epoch ^ mix(self.rng.0));
        h = rng::hash(h, &self.mem);
        for e in &self.energy {
            h = mix(h ^ *e as u64);
        }
        h
    }

    /// Re-run the collision of cells `a` and `b` on current memory with a step trace, without
    /// changing the universe. Returns (tape before, tape after, steps, outcome).
    pub fn trace(&self, a: usize, b: usize) -> (Vec<u8>, Vec<u8>, Vec<Step>, Exec) {
        let before = [self.cell(a), self.cell(b)].concat();
        let mut after = before.clone();
        let mut steps = Vec::new();
        let e = self.machine.run(&mut after, self.world().budget(a, b), Some(&mut steps));
        (before, after, steps, e)
    }

    fn world(&self) -> World<'_> {
        World {
            m: &*self.machine,
            class: detect::classes(&*self.machine),
            mem: &self.mem,
            energy: &self.energy,
            l: self.cfg.matter.cell_len as usize,
            max: self.cfg.time.max_steps,
        }
    }

    /// Snapshot: magic, config TOML, epoch, rng state, memory, energy, lineage (u32 per cell),
    /// depth (u16 per cell), all little-endian.
    pub fn save(&self, w: &mut impl Write) -> io::Result<()> {
        let cfg = self.cfg.to_toml();
        w.write_all(SNAP_MAGIC)?;
        w.write_all(&(cfg.len() as u64).to_le_bytes())?;
        w.write_all(cfg.as_bytes())?;
        w.write_all(&self.epoch.to_le_bytes())?;
        w.write_all(&self.rng.0.to_le_bytes())?;
        w.write_all(&(self.mem.len() as u64).to_le_bytes())?;
        w.write_all(&self.mem)?;
        w.write_all(&(self.energy.len() as u64).to_le_bytes())?;
        let en: Vec<u8> = self.energy.iter().flat_map(|e| e.to_le_bytes()).collect();
        w.write_all(&en)?;
        let lin: Vec<u8> = self.lineage.iter().flat_map(|e| e.to_le_bytes()).collect();
        w.write_all(&lin)?;
        let dep: Vec<u8> = self.depth.iter().flat_map(|e| e.to_le_bytes()).collect();
        w.write_all(&dep)
    }

    pub fn load(r: &mut impl Read) -> Result<Self, String> {
        let mut magic = [0u8; 8];
        read(r, &mut magic)?;
        if &magic != SNAP_MAGIC && &magic != SNAP_MAGIC_V1 {
            return Err("not a snapshot (bad magic)".into());
        }
        let mut cfg = vec![0u8; read_u64(r)? as usize];
        read(r, &mut cfg)?;
        let cfg = Config::parse(&String::from_utf8(cfg).map_err(|e| e.to_string())?)?;
        let (epoch, rng) = (read_u64(r)?, Rng(read_u64(r)?));
        let mut mem = vec![0u8; read_u64(r)? as usize];
        if mem.len() != (cfg.matter.cells * cfg.matter.cell_len) as usize {
            return Err("snapshot memory size does not match its config".into());
        }
        read(r, &mut mem)?;
        let mut en = vec![0u8; read_u64(r)? as usize * 4];
        read(r, &mut en)?;
        let energy = en.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let n = cfg.matter.cells as usize;
        let (lineage, depth) = if &magic == SNAP_MAGIC_V1 {
            ((0..n as u32).collect(), vec![0; n]) // v1 had no lineage: restart it
        } else {
            let mut lin = vec![0u8; n * 4];
            read(r, &mut lin)?;
            let mut dep = vec![0u8; n * 2];
            read(r, &mut dep)?;
            (
                lin.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect(),
                dep.chunks_exact(2).map(|c| u16::from_le_bytes(c.try_into().unwrap())).collect(),
            )
        };
        Self::assemble(cfg, epoch, rng, mem, energy, lineage, depth)
    }

    /// Append the last epoch's events: "EVN2", epoch u64, #collisions u32, #mutations u32,
    /// #decays u32, then 32-byte collision records (a, b, steps, first_half: u32; ip, h0, h1: u16;
    /// halt: u8; pad: u8; changed_a, changed_b: u16; flow_a, flow_b: u8 (0 none, 1 transfer,
    /// 2 copy); pad: u16), then u32 mutated and u32 decayed byte offsets. All little-endian.
    pub fn write_events(&self, w: &mut impl Write) -> io::Result<()> {
        let mut buf = Vec::with_capacity(24 + self.events.len() * 32 + (self.mutations.len() + self.decays.len()) * 4);
        buf.extend_from_slice(b"EVN2");
        buf.extend_from_slice(&self.epoch.to_le_bytes());
        for n in [self.events.len(), self.mutations.len(), self.decays.len()] {
            buf.extend_from_slice(&(n as u32).to_le_bytes());
        }
        for i in &self.events {
            for v in [i.a, i.b, i.exec.steps, i.exec.first_half] {
                buf.extend_from_slice(&v.to_le_bytes());
            }
            for v in [i.exec.ip, i.exec.h0, i.exec.h1] {
                buf.extend_from_slice(&v.to_le_bytes());
            }
            buf.extend_from_slice(&[i.exec.halt as u8, 0]);
            for v in i.changed {
                buf.extend_from_slice(&v.to_le_bytes());
            }
            buf.extend_from_slice(&[i.flow[0] as u8, i.flow[1] as u8, 0, 0]);
        }
        for m in self.mutations.iter().chain(&self.decays) {
            buf.extend_from_slice(&m.to_le_bytes());
        }
        w.write_all(&buf)
    }
}

fn read(r: &mut impl Read, buf: &mut [u8]) -> Result<(), String> {
    r.read_exact(buf).map_err(|e| format!("snapshot: {e}"))
}

fn read_u64(r: &mut impl Read) -> Result<u64, String> {
    let mut b = [0u8; 8];
    read(r, &mut b)?;
    Ok(u64::from_le_bytes(b))
}

/// Read-only view of the universe shared by worker threads during the collision phase.
struct World<'a> {
    m: &'a dyn Machine,
    class: [u8; 256],
    mem: &'a [u8],
    energy: &'a [u32],
    l: usize,
    max: u32,
}

impl World<'_> {
    fn cell(&self, i: usize) -> &[u8] {
        &self.mem[i * self.l..(i + 1) * self.l]
    }

    /// Step budget of a collision: the time law, capped by pooled energy if there is an energy law.
    fn budget(&self, a: usize, b: usize) -> u32 {
        match self.energy.is_empty() {
            true => self.max,
            false => self.max.min(self.energy[a].saturating_add(self.energy[b])),
        }
    }

    /// Gather, execute, diff and detect flows for one block of pairs into its own tapes / events.
    fn collide(&self, pairs: &[(u32, u32)], tapes: &mut [u8], events: &mut [Interaction]) {
        let l = self.l;
        let mut scratch = detect::Scratch::default();
        for ((&(a, b), t), ev) in pairs.iter().zip(tapes.chunks_exact_mut(2 * l)).zip(events) {
            let (ca, cb) = (self.cell(a as usize), self.cell(b as usize));
            t[..l].copy_from_slice(ca);
            t[l..].copy_from_slice(cb);
            let exec = self.m.run(t, self.budget(a as usize, b as usize), None);
            let changed = [diff(ca, &t[..l]), diff(cb, &t[l..])];
            let flow = detect::flows(&self.class, ca, cb, &t[..l], &t[l..], &mut scratch);
            let same = |src: &[u8], dst: &[u8]| detect::same_program(&self.class, src, dst);
            let faithful = [flow[0] != Flow::None && same(cb, &t[..l]), flow[1] != Flow::None && same(ca, &t[l..])];
            let occupied = [ca.iter().any(|&x| x != 0), cb.iter().any(|&x| x != 0)];
            *ev = Interaction { a, b, exec, changed, flow, faithful, occupied };
        }
    }

    /// Blocks of pairs are handed to threads on demand (run lengths vary 100x). Pairs are
    /// disjoint and execution is deterministic, so the result does not depend on `threads`.
    fn collide_all(&self, pairs: &[(u32, u32)], tapes: &mut [u8], events: &mut [Interaction], threads: usize) {
        const BLOCK: usize = 64;
        if threads <= 1 || pairs.len() <= BLOCK {
            return self.collide(pairs, tapes, events);
        }
        let jobs = Mutex::new(pairs.chunks(BLOCK).zip(tapes.chunks_mut(BLOCK * 2 * self.l)).zip(events.chunks_mut(BLOCK)));
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let Some(((p, t), e)) = jobs.lock().unwrap().next() else { break };
                        self.collide(p, t, e);
                    }
                });
            }
        });
    }
}

/// Call `f` on each index in `0..n` independently with probability `p`, by geometric skipping:
/// O(hits), not O(n).
/// shortcut: uses f64 `ln`; bit-exact replay across different libm builds is not guaranteed
/// (same binary + platform is exact). Upgrade to an integer sampler if cross-platform replay matters.
fn sample(rng: &mut Rng, p: f64, n: usize, mut f: impl FnMut(&mut Rng, usize)) {
    if p <= 0.0 {
        return;
    }
    let ln_q = (1.0 - p).ln();
    let mut i = 0usize;
    loop {
        let u = 1.0 - rng.unit(); // (0, 1]
        i = i.saturating_add((u.ln() / ln_q) as usize);
        if i >= n {
            break;
        }
        f(rng, i);
        i += 1;
    }
}

/// Put `of` of every cell about to meet a non-empty partner into the cache `known`.
fn measure<T: Copy + Send>(
    mem: &[u8],
    l: usize,
    pairs: &[(u32, u32)],
    known: &mut HashMap<Box<[u8]>, Option<T>>,
    threads: usize,
    of: impl Fn(&[u8]) -> Option<T> + Sync,
) {
    const BLOCK: usize = 16;
    if known.len() > mem.len() / l * 8 {
        known.clear();
    }
    let mut todo = Vec::new();
    for &(a, b) in pairs {
        let pair = [a, b].map(|i| &mem[i as usize * l..][..l]);
        if pair.iter().all(|c| full(c)) {
            for c in pair {
                if !known.contains_key(c) {
                    known.insert(c.into(), None);
                    todo.push(c);
                }
            }
        }
    }
    let mut found = vec![None; todo.len()];
    let jobs = Mutex::new(todo.chunks(BLOCK).zip(found.chunks_mut(BLOCK)));
    let work = || {
        loop {
            let Some((cells, out)) = jobs.lock().unwrap().next() else { break };
            cells.iter().zip(out).for_each(|(c, o)| *o = of(c));
        }
    };
    std::thread::scope(|s| {
        (1..threads).for_each(|_| drop(s.spawn(work)));
        work();
    });
    for (c, r) in todo.into_iter().zip(found) {
        *known.get_mut(c).unwrap() = r;
    }
}

/// Does a cell hold anything (a non-zero byte)?
fn full(c: &[u8]) -> bool {
    c.iter().any(|&x| x != 0)
}

fn diff(old: &[u8], new: &[u8]) -> u16 {
    old.iter().zip(new).filter(|(o, n)| o != n).count() as u16
}

/// Deliberate interventions on the state (forks, invasion assays). A universe changed by any of
/// these is no longer a replay of its snapshot: its history diverges from the original's.
impl Universe {
    /// Reseed the dynamics RNG from its current state and `salt`. The same snapshot forked with
    /// the same salt gives the same history; different salts give independent ones.
    pub fn fork(&mut self, salt: u64) {
        self.rng = Rng::new(mix(self.rng.0 ^ mix(salt)));
    }
    /// Overwrite cell `i` (energy, lineage and depth unchanged). `bytes.len()` must be `cell_len`.
    pub fn set_cell(&mut self, i: usize, bytes: &[u8]) {
        let l = self.cfg.matter.cell_len as usize;
        assert_eq!(bytes.len(), l, "set_cell: cell is {l} bytes");
        self.mem[i * l..(i + 1) * l].copy_from_slice(bytes);
    }
    /// Relabel cell `i`'s lineage (a value >= cells marks it for tracking) and depth.
    pub fn set_lineage(&mut self, i: usize, lin: u32, depth: u16) {
        (self.lineage[i], self.depth[i]) = (lin, depth);
    }
    /// The dynamics RNG: drawing from it changes the history that follows.
    pub fn rng_mut(&mut self) -> &mut Rng {
        &mut self.rng
    }
}
