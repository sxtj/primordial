use compute::config::{Config, Init, Matter, Output, Program, Space, Time};
use compute::invade::{self, Opts};
use compute::machine::{Symbols, bff};
use compute::{Universe, ecology};

fn replicator() -> Vec<u8> {
    let mut code = b"[[{.>]-]".to_vec();
    code.resize(56, b' ');
    code.extend_from_slice(b"]-]>.{[[");
    code
}

/// A small soup a seeded replicator has spread through, as snapshot bytes.
fn snapshot() -> Vec<u8> {
    let c = Config {
        seed: 7,
        mutation_rate: 0.0002,
        decay_rate: 0.0,
        death_rate: 0.0,
        space: Space::WellMixed,
        matter: Matter { cells: 256, cell_len: 64, init: Init::Random },
        machine: bff(),
        time: Time { epochs: 100, max_steps: 1 << 13 },
        energy: None,
        disease: None,
        programs: vec![Program { code: Symbols::Bytes(replicator()), count: 16 }],
        output: Output::default(),
    };
    let mut u = Universe::new(c).unwrap();
    for _ in 0..100 {
        u.step(4);
    }
    let top: Vec<u32> = ecology::players(&u, 5).iter().map(|p| p.count).collect();
    assert!(top[0] > 30, "replicator did not spread: {top:?}");
    let mut b = Vec::new();
    u.save(&mut b).unwrap();
    b
}

#[test]
fn invasion_is_independent_of_thread_count() {
    let snap = snapshot();
    let o = |threads| Opts { top: 2, copies: Some(6), epochs: 60, reps: 3, every: 20, threads };
    let one = invade::run(&snap, &snap, &o(1)).unwrap();
    let four = invade::run(&snap, &snap, &o(4)).unwrap();
    assert_eq!(one, four);
    assert_eq!(one.len(), 3 * 3 * 4); // (control + 2 invaders) x reps x t in {0, 20, 40, 60}
    assert!(one.iter().all(|r| r.t > 0 || r.marked == 6));
    assert!(one.iter().any(|r| r.rank.is_some() && r.t == 60 && r.marked > 0), "no invader lineage survived");
    assert!(!invade::summary(&one, &[]).is_empty());
}

#[test]
fn fork_is_reproducible_and_salt_matters() {
    let snap = snapshot();
    let forked = |salt| {
        let mut u = Universe::load(&mut snap.as_slice()).unwrap();
        u.fork(salt);
        for _ in 0..30 {
            u.step(2);
        }
        u.hash()
    };
    assert_eq!(forked(5), forked(5));
    assert_ne!(forked(5), forked(6));
}

#[test]
fn palindrome_profile() {
    let snap = snapshot();
    let u = Universe::load(&mut snap.as_slice()).unwrap();
    let p = invade::profile(&u, &replicator());
    // sequential BFF: it copies itself only when it runs first
    assert_eq!(p.solo, [true, false]);
    assert_eq!(p.ops, 16);
    assert!(p.essential.is_some_and(|e| e > 0), "{p:?}");
}

/// Stray instructions drop out of the core; the copy loops at both ends stay.
#[test]
fn core_drops_stray_instructions() {
    let mut u = Universe::load(&mut snapshot().as_slice()).unwrap();
    let mut c = u.config().clone();
    let compute::machine::MachineCfg::Head(h) = &mut c.machine;
    h.schedule = compute::machine::Schedule::Concurrent;
    u = Universe::new(c).unwrap();
    // the dominant of runs/long_death run 2 at epoch 30,000, with and without a stray `,`
    let ops = |p: &[u8]| -> String { p.iter().filter(|&&b| u.machine().class(b) != 0).map(|&b| b as char).collect() };
    let core = |p: &str| ops(&invade::profile(&u, format!("{p:64}").as_bytes()).core.expect("copies itself"));
    let plain = core("  [{.>]                 >     -     - >                 ]>.{[");
    let stray = core("  [{.>]            ,    >     -     - >                 ]>.{[");
    assert!(plain.starts_with("[{.>]") && plain.ends_with("]>.{["), "{plain}");
    assert!(!stray.contains(','), "{stray}");
}
