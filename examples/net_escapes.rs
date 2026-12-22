//! Tries to break the `net` disease law (RESEARCH.md, experiment 12): mutates programs that copy, keeps the mutants that
//! still copy themselves for two generations, and lists those the law does not call mirrored.
//!
//!   cargo run --release --example net_escapes -- <snapshot.bin> [mutants] [threads] [forward.hex]
//!
//! Starts from the snapshot's 3 commonest programs and three hand-made variants of the usual copy loop. Tries every one-byte
//! change, then random sets of 2-4 changes (a byte replaced, inserted or removed). `forward.hex` receives the forward copiers.

use compute::machine::Machine;
use compute::net::{self, Net};
use compute::{Universe, detect, ecology, rng::Rng};
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::Mutex;

const L: usize = 64;
const VALUES: &[u8] = b"<>{}-+.,[]\0 ";
const VARIANTS: [&str; 3] = [
    "  [{..>]         >    -            -         >        ]>..{[    ", // every byte twice
    "  [{{.>>]        >    -            -         >      ]>>.{{[     ", // every other byte
    "  [{.>{.>{.>]    >    -            -         >    ]>.{>.{>.{[   ", // unrolled
];

/// `x` after meeting an empty cell, and what it left there; `x` runs first or second.
fn copy(m: &dyn Machine, x: &[u8], first: bool, budget: u32) -> [Vec<u8>; 2] {
    let empty = [0u8; L];
    let mut tape = if first { [x, &empty].concat() } else { [&empty, x].concat() };
    m.run(&mut tape, budget, None);
    let (a, b) = tape.split_at(L);
    if first { [a.to_vec(), b.to_vec()] } else { [b.to_vec(), a.to_vec()] }
}

fn mutate(r: &mut Rng, x: &mut Vec<u8>) {
    let (p, v) = (r.below(L as u64) as usize, VALUES[r.below(VALUES.len() as u64) as usize]);
    match r.below(6) {
        0 => {
            x.insert(p, v);
            x.pop();
        }
        1 => {
            x.remove(p);
            x.push(b' ');
        }
        _ => x[p] = v,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, default: usize| args.get(i).map_or(default, |s| s.parse().expect("a number"));
    let (n, threads) = (num(1, 300_000), num(2, 4));
    let u = Universe::load(&mut &std::fs::read(&args[0]).expect("snapshot")[..]).unwrap();
    let (m, max) = (u.machine(), u.config().time.max_steps);
    let class = detect::classes(m);
    let same = |a: &[u8], b: &[u8]| detect::same_program(&class, a, b);
    let copies = |x: &[u8]| {
        let [kept, child] = copy(m, x, true, max);
        same(&kept, x) && same(&child, x) && same(&copy(m, x, false, max)[1], x) && copy(m, &child, true, max).iter().all(|c| same(c, x))
    };
    let show = |x: &[u8]| x.iter().map(|&b| m.glyph(b)).collect::<String>();
    let bases: Vec<Vec<u8>> =
        ecology::players(&u, 3).into_iter().map(|p| p.code.to_vec()).chain(VARIANTS.iter().map(|s| s.as_bytes().to_vec())).collect();
    let found = Mutex::new((0usize, BTreeMap::<String, Vec<Vec<u8>>>::new()));
    std::thread::scope(|s| {
        for t in 0..threads {
            let (bases, found, copies) = (&bases, &found, &copies);
            s.spawn(move || {
                let mut r = Rng::new(77 + t as u64);
                for (i, base) in bases.iter().enumerate() {
                    for j in (t..n).step_by(threads) {
                        let mut x = base.clone();
                        if j < L * VALUES.len() {
                            x[j / VALUES.len()] = VALUES[j % VALUES.len()];
                        } else {
                            (0..2 + j % 3).for_each(|_| mutate(&mut r, &mut x));
                        }
                        if copies(&x) {
                            let net = net::of(m, &x, max);
                            let mut f = found.lock().unwrap();
                            f.0 += 1;
                            if net != Some(Net::Mirrored) {
                                f.1.entry(format!("from program {i}: {net:?}")).or_default().push(x);
                            }
                        }
                    }
                }
            });
        }
    });
    let (viable, escapes) = found.into_inner().unwrap();
    bases.iter().enumerate().for_each(|(i, b)| println!("program {i} |{}|", show(b)));
    println!("{viable} mutants still copy themselves; not mirrored:");
    for (k, v) in &escapes {
        println!("  {k}: {}", v.len());
        v.iter().take(5).for_each(|x| println!("    |{}|", show(x)));
    }
    if let Some(path) = args.get(3) {
        let mut out = std::fs::File::create(path).unwrap();
        for x in escapes.iter().filter(|(k, _)| k.ends_with("Some(Forward)")).flat_map(|(_, v)| v) {
            writeln!(out, "{}", x.iter().map(|b| format!("{b:02x}")).collect::<String>()).unwrap();
        }
    }
}
