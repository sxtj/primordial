use compute::config::{Config, Disease, Energy, Init, Matter, Output, Space, Target, Time};
use compute::machine::{CopyInto, MachineCfg, Schedule, Symbols, bff};
use compute::universe::LIFE_DEPTH;
use compute::{Universe, metrics};

fn cfg(space: Space, energy: Option<Energy>) -> Config {
    Config {
        seed: 42,
        mutation_rate: 0.001,
        decay_rate: 0.0,
        death_rate: 0.0,
        space,
        matter: Matter { cells: 1024, cell_len: 64, init: Init::Random },
        machine: bff(),
        time: Time { epochs: 40, max_steps: 1 << 13 },
        energy,
        disease: None,
        programs: vec![],
        output: Output::default(),
    }
}

fn spaces() -> Vec<(Space, Option<Energy>)> {
    vec![
        (Space::WellMixed, None),
        (Space::Ring { radius: 2 }, Some(Energy { capacity: 2000, regen: 300, starve: true, patch: 0, contrast: 0.0 })),
        (Space::Grid { width: 32, radius: 2, wrap: false }, None),
        (
            Space::Grid { width: 32, radius: 1, wrap: true },
            Some(Energy { capacity: 2000, regen: 300, starve: true, patch: 8, contrast: 0.5 }),
        ),
        (Space::Graph { degree: 6, rewire: 0.2, edges: None }, None),
    ]
}

fn run(c: &Config, epochs: u64, threads: usize) -> Universe {
    let mut u = Universe::new(c.clone()).unwrap();
    for _ in 0..epochs {
        u.step(threads);
    }
    u
}

/// Costly-copy laws: copying lands only on zeros, copies cost 8, bytes decay, `swap` exists.
/// Concurrent schedule: both cells of a collision run their own code in turn.
fn concurrent(mut c: Config) -> Config {
    let MachineCfg::Head(h) = &mut c.machine;
    h.schedule = Schedule::Concurrent;
    c
}

fn variant(i: usize, c: Config) -> Config {
    match i {
        1 => costly(c),
        2 => concurrent(c),
        _ => c,
    }
}

fn costly(mut c: Config) -> Config {
    let MachineCfg::Head(h) = &mut c.machine;
    h.copy_into = CopyInto::Zero;
    h.cost.insert("copy_01".into(), 8);
    h.ops.insert("swap".into(), Symbols::Chars("%".into()));
    c.decay_rate = 0.002;
    c.death_rate = 0.01;
    c
}

#[test]
fn history_is_independent_of_thread_count() {
    for (i, (space, energy)) in spaces().into_iter().enumerate() {
        let c = variant(i, cfg(space, energy));
        let one = run(&c, 40, 1);
        let many = run(&c, 40, 8);
        assert_eq!(one.hash(), many.hash(), "{:?}", c.space);
        assert_eq!(one.events(), many.events());
        assert_ne!(one.hash(), run(&Config { seed: 43, ..c.clone() }, 40, 1).hash(), "seed must matter");
    }
}

#[test]
fn snapshot_resume_replays_exactly() {
    for (i, (space, energy)) in spaces().into_iter().enumerate() {
        let c = variant(i, cfg(space, energy));
        let straight = run(&c, 40, 4);
        let half = run(&c, 20, 4);
        let mut bytes = Vec::new();
        half.save(&mut bytes).unwrap();
        let mut resumed = Universe::load(&mut bytes.as_slice()).unwrap();
        assert_eq!(resumed.hash(), half.hash());
        assert_eq!((resumed.lineage(), resumed.depth()), (half.lineage(), half.depth()));
        for _ in 0..20 {
            resumed.step(3);
        }
        assert_eq!(resumed.hash(), straight.hash(), "{:?}", c.space);
    }
}

/// The paper's seeded experiment: one hand-written replicator in a soup tends to take over.
#[test]
fn seeded_replicator_spreads() {
    let mut code = b"[[{.>]-]".to_vec();
    code.resize(56, b' ');
    code.extend_from_slice(b"]-]>.{[[");
    let c = Config {
        mutation_rate: 0.0,
        programs: vec![compute::config::Program { code: compute::machine::Symbols::Bytes(code), count: 8 }],
        ..cfg(Space::WellMixed, None)
    };
    let mut u = Universe::new(c).unwrap();
    let mut life = None;
    for _ in 0..60 {
        u.step(8);
        if life.is_none() && u.deepest_birth() >= LIFE_DEPTH {
            life = Some(u.epoch());
        }
    }
    let s = metrics::measure(&u);
    assert!(s.top_count > 200, "replicator did not spread: top_count {}", s.top_count);
    assert!(s.high_order_entropy > 1.0, "hoe {}", s.high_order_entropy);
    assert!(life.is_some_and(|e| e < 40), "detector missed the replicator: life {life:?}");
    assert!(s.self_copies > 100 && s.top_lineage > 200, "{s:?}");
}

/// No replicator, no life: a random soup must not trip the detector.
#[test]
fn random_soup_shows_no_life() {
    let c = Config { mutation_rate: 0.00024, ..cfg(Space::WellMixed, None) };
    let mut u = Universe::new(Config { matter: Matter { cells: 8192, ..c.matter }, ..c }).unwrap();
    let mut births = 0;
    for _ in 0..256 {
        u.step(8);
        births += u.births();
        assert!(u.deepest_birth() < 3, "epoch {}: depth {}", u.epoch(), u.deepest_birth());
    }
    // the driver's `alive` needs >= cells / 4096 self-copies per epoch: 2 here
    assert!(births < 256 * 2 / 4, "background self-copying too high: {births} in 256 epochs");
}

/// Death law: whole cells are zeroed at about `death_rate` per epoch and restart their lineage.
#[test]
fn death_reclaims_whole_cells() {
    let c = Config { mutation_rate: 0.0, death_rate: 0.1, ..cfg(Space::WellMixed, None) };
    let mut u = Universe::new(Config { time: Time { epochs: 1, max_steps: 1 }, ..c }).unwrap();
    u.step(1);
    let dead = (0..u.cells()).filter(|&i| u.cell(i).iter().all(|&b| b == 0)).count();
    assert_eq!(dead, u.deaths() as usize);
    assert!((70..140).contains(&dead), "{dead} of 1024 died at rate 0.1");
    assert!((0..u.cells()).filter(|&i| u.cell(i).iter().all(|&b| b == 0)).all(|i| u.lineage()[i] == i as u32 && u.depth()[i] == 0));
}

/// Interaction assay: under BFF's sequential schedule a replicator copies itself only when it
/// runs first; under the concurrent schedule it does from either side.
#[test]
fn solo_replication_depends_on_schedule() {
    let mut code = b"[[{.>]-]".to_vec();
    code.resize(56, b' ');
    code.extend_from_slice(b"]-]>.{[[");
    let seeded = |c: Config| Config { programs: vec![compute::config::Program { code: Symbols::Bytes(code.clone()), count: 8 }], ..c };
    for (c, want) in [(cfg(Space::WellMixed, None), 0.5), (concurrent(cfg(Space::WellMixed, None)), 1.0)] {
        let u = Universe::new(seeded(c)).unwrap();
        let p = compute::ecology::players(&u, 1);
        assert_eq!(p[0].count, 8);
        assert_eq!(compute::ecology::solo(&u, &p[0]), want);
    }
}

/// A soup seeded with a replicator, so identical programs meet, under a disease law.
fn sick(disease: Option<Disease>) -> Config {
    let mut code = b"[[{.>]-]".to_vec();
    code.resize(56, b' ');
    code.extend_from_slice(b"]-]>.{[[");
    let programs = vec![compute::config::Program { code: Symbols::Bytes(code), count: 64 }];
    Config { disease, programs, death_rate: 0.05, ..concurrent(cfg(Space::WellMixed, None)) }
}

const SAME: Disease = Disease { rate: 1.0, start: 0, end: None, target: Target::Same };

#[test]
fn disease_is_deterministic_and_survives_a_snapshot() {
    for target in [Target::Same, Target::Random, Target::Method, Target::Net] {
        let c = sick(Some(Disease { rate: 0.5, target, ..SAME }));
        let one = run(&c, 30, 1);
        assert_eq!(one.hash(), run(&c, 30, 8).hash());
        let mut bytes = Vec::new();
        run(&c, 15, 8).save(&mut bytes).unwrap();
        let mut resumed = Universe::load(&mut bytes.as_slice()).unwrap();
        (0..15).for_each(|_| resumed.step(8));
        assert_eq!((resumed.hash(), resumed.diseased()), (one.hash(), one.diseased()));
    }
}

/// Outside `start..end` the law does nothing at all: same hash as the twin without it.
#[test]
fn disease_leaves_history_alone_until_start_and_stops_at_end() {
    let mut twin = Universe::new(sick(None)).unwrap();
    let mut u = Universe::new(sick(Some(Disease { start: 20, end: Some(25), ..SAME }))).unwrap();
    for e in 0..40 {
        assert_eq!(u.hash() == twin.hash(), e <= 20, "epoch {e}");
        twin.step(8);
        u.step(8);
        assert_eq!(!u.diseased().is_empty(), (20..25).contains(&e), "epoch {e}");
    }
    assert!(Config::parse(&sick(Some(Disease { start: 5, end: Some(5), ..SAME })).to_toml()).is_err());
}

/// A targeted disease kills exactly the non-empty pairs that match, and nothing else.
#[test]
fn disease_spares_those_that_do_not_match() {
    for target in [Target::Same, Target::Method, Target::Net] {
        let mut u = Universe::new(sick(Some(Disease { target, ..SAME }))).unwrap();
        let class = compute::detect::classes(u.machine());
        let full = |c: &[u8]| c.iter().any(|&b| b != 0);
        let (mut killed, mut spared, mut disguised) = (0, 0, 0);
        for _ in 0..30 {
            let before: Vec<Vec<u8>> = (0..u.cells()).map(|i| u.cell(i).to_vec()).collect();
            u.step(8);
            for e in u.events() {
                let (a, b) = (&before[e.a as usize], &before[e.b as usize]);
                let method = |c: &[u8]| compute::method::of(u.machine(), c);
                let net = |c: &[u8]| compute::net::of(u.machine(), c, u.config().time.max_steps);
                let twins = compute::detect::same_program(&class, a, b);
                let matched = full(a)
                    && full(b)
                    && match target {
                        Target::Method => method(a).is_some() && method(a) == method(b),
                        Target::Net => net(a).is_some() && net(a) == net(b),
                        _ => twins,
                    };
                assert_eq!(u.diseased().contains(&(e.a, e.b)), matched);
                killed += matched as usize;
                disguised += (matched && !twins) as usize;
                spared += (full(a) && full(b) && !matched) as usize;
                // dead before the collision: it saw two empty cells
                assert!(!matched || e.occupied == [false; 2]);
            }
        }
        assert!(killed > 20 && spared > 1000, "{target:?}: killed {killed}, spared {spared}");
        assert_eq!(disguised > 0, target != Target::Same, "{target:?}: {disguised}");
    }
}

/// Older laws keep their histories: hashes from compute-4ae681d-77a85e48, and compute-4ae681d-ec0704e1 for the method law.
/// (Mutation uses `f64::ln`, so another platform's libm could in principle differ.)
#[test]
fn older_laws_keep_their_hashes() {
    for (disease, hash) in [
        (None, 0x9c868d3fb14f0e19),
        (Some(SAME), 0x5d70507381ed2b54),
        (Some(Disease { rate: 0.5, target: Target::Random, ..SAME }), 0x7077f689fefc4d3d),
        (Some(Disease { target: Target::Method, ..SAME }), 0x1b09ffcd3955426e),
    ] {
        let c = sick(disease);
        assert_eq!(run(&c, 30, 8).hash(), hash, "{}", c.to_toml());
    }
    // a disease that never strikes is no disease
    for target in [Target::Method, Target::Net] {
        let c = sick(Some(Disease { rate: 0.0, target, ..SAME }));
        assert_eq!(run(&c, 30, 8).hash(), run(&sick(None), 30, 8).hash());
    }
}
