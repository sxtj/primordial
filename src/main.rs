use compute::config::{self, Config};
use compute::method;
use compute::net;
use compute::metrics::{self, CSV_HEADER, Stats};
use compute::render::{self, View};
use compute::universe::LIFE_DEPTH;
use compute::{Universe, map, rng};
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

mod watch;

type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const USAGE: &str = "\
usage:
  compute run <config.toml | snapshot.bin> [--out DIR] [--epochs N] [--threads N] [--fork S] [--set key=value]...
      run one universe (from a snapshot: continue / replay it exactly) until epoch N;
      --fork S reseeds a snapshot's dynamics with salt S: an alternative future, not a replay
  compute sweep <config.toml> [--out DIR] [--threads N]
      expand [sweep] and run every universe in parallel, one thread each
  compute map <count> [--seed S] [--cells N] [--epochs N] [--out DIR] [--threads N] [--set key=value]...
      map of physics: run <count> procedurally generated universes at one scale, tabulate where life appears
  compute generate <seed> [--cells N] [--epochs N]
      print a procedurally generated universe config
  compute ecology <snapshot.bin> [--top K] [--vs other_snapshot.bin]
      interaction assays among the K most common genotypes: who replicates alone, who overwrites
      whom, dominance cycles, parasites; --vs pits them against another snapshot's (time shift)
  compute render <snapshot.bin> <out.png> [--view bytes|species|genotype]
  compute trace <snapshot.bin> <cell_a> <cell_b> [--max N]
      replay one collision step by step (instruction pointer and heads)
  compute invade <present.bin> --from <source.bin> [--top K] [--copies C] [--epochs E] [--reps R]
                 [--every S] [--threads N] [--out FILE.csv]
      invasion assay: put C copies of each of source's K commonest genotypes into forks of the present
      population, follow their lineage for E epochs against a paired control; fitness summary on stderr
  compute profile <snapshot.bin>... [--top K]
      CSV of the K commonest genotypes: replicates alone (each order), its cost, essential instructions,
      how it copies (`method`: step of the read head / of the write head) and how the copy comes out
      (`net`: mirrored, forward, other)
  compute video <config.toml | snapshot.bin> [--out FILE.mp4] [--epochs N] [--every K] [--fps F]
                [--view bytes|species|genotype] [--height H] [--crf Q] [--threads N] [--set key=value]...
      film a universe: one frame every K epochs (a timelapse; default ~20 s of video), encoded to MP4 by ffmpeg
  compute watch <config.toml | snapshot.bin> [--port P] [--epochs N] [--out DIR] [--threads N] [--set key=value]...
      watch a universe live in the browser (pause, step, speed, view; S saves a snapshot)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("run") if args.len() >= 2 => cmd_run(&args[1..]),
        Some("sweep") if args.len() >= 2 => cmd_sweep(&args[1..]),
        Some("map") if args.len() >= 2 => cmd_map(&args[1..]),
        Some("generate") if args.len() >= 2 => cmd_generate(&args[1..]),
        Some("render") if args.len() >= 3 => cmd_render(&args[1..]),
        Some("ecology") if args.len() >= 2 => cmd_ecology(&args[1..]),
        Some("trace") if args.len() >= 4 => cmd_trace(&args[1..]),
        Some("invade") if args.len() >= 2 => cmd_invade(&args[1..]),
        Some("profile") if args.len() >= 2 => cmd_profile(&args[1..]),
        Some("video") if args.len() >= 2 => cmd_video(&args[1..]),
        Some("watch") if args.len() >= 2 => cmd_watch(&args[1..]),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn flag<T: std::str::FromStr>(args: &[String], name: &str) -> R<Option<T>> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => {
            let v = args.get(i + 1).ok_or(format!("{name} needs a value"))?;
            Ok(Some(v.parse().map_err(|_| format!("bad value for {name}: {v}"))?))
        }
    }
}

fn threads(args: &[String]) -> R<usize> {
    Ok(flag(args, "--threads")?.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get())).max(1))
}

fn out_dir(args: &[String], input: &str) -> R<PathBuf> {
    let stem = Path::new(input).file_stem().unwrap_or_default().to_string_lossy().to_string();
    Ok(flag::<PathBuf>(args, "--out")?.unwrap_or_else(|| Path::new("runs").join(stem)))
}

/// A config file starts a new universe; a snapshot resumes one. `--set key=value` overrides
/// config keys; on a snapshot only `output.*` may change, since its laws are part of its history.
fn sets(args: &[String]) -> Vec<&str> {
    args.windows(2).filter(|w| w[0] == "--set").map(|w| w[1].as_str()).collect()
}

fn open(path: &str, args: &[String]) -> R<Universe> {
    let sets = sets(args);
    let bytes = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if bytes.starts_with(b"CUSNAP") {
        let mut u = Universe::load(&mut bytes.as_slice())?;
        if let Some(k) = sets.iter().find(|k| !k.starts_with("output.")) {
            return Err(format!("--set {k}: a snapshot's laws are fixed; only output.* can change").into());
        }
        let out = config::with_overrides(&u.config().to_toml(), &sets)?.output;
        u.set_output(out);
        return Ok(u);
    }
    let text = String::from_utf8(bytes)?;
    let cfg = config::with_overrides(&text, &sets).map_err(|e| {
        let hint = if text.contains("[sweep]") { " (this file has a [sweep]; use `compute sweep`)" } else { "" };
        format!("{path}: {e}{hint}")
    })?;
    Ok(Universe::new(cfg)?)
}

fn cmd_run(args: &[String]) -> R<()> {
    let mut u = open(&args[0], args)?;
    if let Some(salt) = flag(args, "--fork")? {
        if !fs::read(&args[0])?.starts_with(b"CUSNAP") {
            return Err("--fork needs a snapshot (a config file already has its own seed)".into());
        }
        u.fork(salt);
    }
    let target = flag(args, "--epochs")?.unwrap_or(u.config().time.epochs);
    let out = out_dir(args, &args[0])?;
    let s = drive(u, &out, target, threads(args)?, true)?;
    eprintln!("done: epoch {} in {:.1}s -> {}", s.stats.epoch, s.secs, out.display());
    if let Some(t) = s.transition {
        eprintln!("transition (high-order entropy >= 1) first seen at epoch {t}");
    }
    match s.life {
        Some(t) => eprintln!(
            "life (a self-replication chain {LIFE_DEPTH} generations deep) first at epoch {t}; at the end: {}",
            if s.alive { "still replicating" } else { "no longer replicating" }
        ),
        None => eprintln!("no life detected (no self-replication chain {LIFE_DEPTH} generations deep)"),
    }
    eprintln!("most common cell ({} copies): {}", s.stats.top_count, s.top);
    Ok(())
}

struct Summary {
    stats: Stats,
    transition: Option<u64>,
    /// First epoch a self-replication chain reached `LIFE_DEPTH`.
    life: Option<u64>,
    /// Deepest self-made copy seen in any epoch (a graded signal below `LIFE_DEPTH`).
    peak_depth: u16,
    /// Life was seen and, over the last `WINDOW` epochs, cells still made copies of themselves
    /// at >= 1 per 4096 cells per epoch (a dead soup's background is several times lower).
    alive: bool,
    top: String,
    secs: f64,
}

/// Run `u` to epoch `target`, writing metrics, events, frames and snapshots under `out`.
/// `verbose` (single runs) also logs progress and always keeps the final snapshot and frames;
/// sweeps keep them only if the config asks for snapshots / frames, since config.toml replays any run.
fn drive(mut u: Universe, out: &Path, target: u64, threads: usize, verbose: bool) -> R<Summary> {
    fs::create_dir_all(out)?;
    fs::write(out.join("config.toml"), u.config().to_toml())?;
    let o = u.config().output.clone();
    let mut csv = BufWriter::new(File::create(out.join("metrics.csv"))?);
    writeln!(csv, "{CSV_HEADER}")?;
    let mut events = match o.events_every {
        0 => None,
        _ => Some(BufWriter::new(File::create(out.join("events.bin"))?)),
    };
    let every = |e: u64, k: u64| k > 0 && e % k == 0;
    let t0 = Instant::now();
    let start = u.epoch();
    let mut transition = None;
    let mut life = None;
    let mut peak_depth = 0;
    const WINDOW: usize = 64;
    let mut births = std::collections::VecDeque::with_capacity(WINDOW + 1);
    let mut novelty = metrics::Novelty::default();
    // per metrics row: every abundant genotype's count, and each genotype's program when first abundant
    let mut abundant = BufWriter::new(File::create(out.join("abundant.csv"))?);
    writeln!(abundant, "epoch,gid,count")?;
    let mut programs = BufWriter::new(File::create(out.join("genotypes.txt"))?);
    writeln!(programs, "# gid, epoch first abundant, |program| (0 = zero byte, space = other data)")?;
    let mut methods = BufWriter::new(File::create(out.join("methods.csv"))?);
    writeln!(methods, "epoch,method,count,slow")?;
    let mut observe = |u: &Universe| -> R<Stats> {
        let mut s = metrics::measure(u);
        for (g, cell) in novelty.observe(&mut s) {
            writeln!(programs, "{g:016x} {} |{}|", s.epoch, glyphs(u, cell as usize))?;
        }
        for (g, n, _) in &s.abundant {
            writeln!(abundant, "{},{g:016x},{n}", s.epoch)?;
        }
        for &(m, n, slow) in &s.methods {
            writeln!(methods, "{},{},{n},{slow}", s.epoch, method::show(m))?;
        }
        programs.flush()?;
        abundant.flush()?;
        methods.flush()?;
        Ok(s)
    };
    let mut s = observe(&u)?;
    let mut log = |s: &Stats, csv: &mut BufWriter<File>| -> R<()> {
        writeln!(csv, "{}", s.csv())?;
        csv.flush()?; // rows are rare; keep the file live for monitoring
        if transition.is_none() && s.high_order_entropy >= 1.0 {
            transition = Some(s.epoch);
        }
        if verbose {
            let rate = (s.epoch - start) as f64 / t0.elapsed().as_secs_f64().max(1e-9);
            eprintln!(
                "epoch {:>7} | hoe {:6.3} | ops {:5.1}% | zeros {:5.1}% | genotypes {:>6} (eff {:7.1}) | species {:>3} | new {:>3} | copies {:>6} (self {:>6}, hijack {:>5}) | depth {:>5} | steps {:6.0} | {:6.1} ep/s",
                s.epoch, s.high_order_entropy, s.op_frac * 100.0, s.zero_frac * 100.0,
                s.genotypes, s.eff_genotypes, s.species, s.novel, s.copies, s.self_copies, s.hijacks, s.max_depth, s.mean_steps, rate
            );
        }
        Ok(())
    };
    log(&s, &mut csv)?;
    while u.epoch() < target
        && !o.stop_at_complexity.is_some_and(|x| s.high_order_entropy >= x)
        && !life.zip(o.stop_after_life).is_some_and(|(l, k)| u.epoch() >= l + k)
    {
        u.step(threads);
        let e = u.epoch();
        peak_depth = peak_depth.max(u.deepest_birth());
        if life.is_none() && u.deepest_birth() >= LIFE_DEPTH {
            life = Some(e);
        }
        births.push_back(u.births() as u64);
        if births.len() > WINDOW {
            births.pop_front();
        }
        if let Some(w) = events.as_mut().filter(|_| every(e - start, o.events_every)) {
            u.write_events(w)?;
        }
        if every(e, o.frame_every) {
            save_frame(&u, &out.join(format!("frame_{e:07}.png")), View::Bytes)?;
            save_frame(&u, &out.join(format!("species_{e:07}.png")), View::Species)?;
        }
        if every(e, o.snapshot_every) {
            save_snapshot(&u, &out.join(format!("snap_{e:07}.bin")))?;
        }
        if every(e, o.metrics_every) || e == target {
            s = observe(&u)?;
            log(&s, &mut csv)?;
        }
    }
    if s.epoch != u.epoch() {
        s = observe(&u)?;
        log(&s, &mut csv)?;
    }
    csv.flush()?;
    if verbose || o.snapshot_every > 0 {
        save_snapshot(&u, &out.join("final.bin"))?;
    }
    if verbose || o.frame_every > 0 {
        save_frame(&u, &out.join("final.png"), View::Bytes)?;
        save_frame(&u, &out.join("final_species.png"), View::Species)?;
    }
    let top = write_top(&u, &out.join("top.txt"))?;
    let alive = life.is_some() && births.len() == WINDOW && births.iter().sum::<u64>() * 4096 >= (WINDOW * u.cells()) as u64;
    Ok(Summary { stats: s, transition, life, peak_depth, alive, top, secs: t0.elapsed().as_secs_f64() })
}

fn save_snapshot(u: &Universe, path: &Path) -> R<()> {
    let mut w = BufWriter::new(File::create(path)?);
    u.save(&mut w)?;
    Ok(w.flush()?)
}

fn save_frame(u: &Universe, path: &Path, view: View) -> R<()> {
    let (w, h, rgb) = render::frame(u, view);
    let mut f = BufWriter::new(File::create(path)?);
    render::write_png(&mut f, w, h, &rgb)?;
    Ok(f.flush()?)
}

fn glyphs(u: &Universe, cell: usize) -> String {
    u.cell(cell).iter().map(|&b| u.machine().glyph(b)).collect()
}

/// Write the 20 most common cell contents; returns the most common one as glyphs.
fn write_top(u: &Universe, path: &Path) -> R<String> {
    let mut groups: HashMap<u64, (usize, usize)> = HashMap::new();
    for i in 0..u.cells() {
        groups.entry(rng::hash(0, u.cell(i))).or_insert((0, i)).0 += 1;
    }
    let mut groups: Vec<(usize, usize)> = groups.into_values().collect();
    groups.sort_by_key(|&(count, cell)| (std::cmp::Reverse(count), cell));
    let mut f = BufWriter::new(File::create(path)?);
    writeln!(f, "# epoch {}: count, first cell index, |program| (0 = zero byte, space = other data)", u.epoch())?;
    for &(count, cell) in groups.iter().take(20) {
        writeln!(f, "{count:>7} {cell:>7} |{}|", glyphs(u, cell))?;
    }
    // lineages: cells grouped by the founder their content descends from
    let mut lineages: BTreeMap<u32, (usize, u16, usize)> = BTreeMap::new(); // founder -> (cells, max depth, deepest cell)
    for (i, (&l, &d)) in u.lineage().iter().zip(u.depth()).enumerate() {
        let e = lineages.entry(l).or_insert((0, 0, i));
        e.0 += 1;
        if d > e.1 {
            (e.1, e.2) = (d, i);
        }
    }
    let mut lineages: Vec<_> = lineages.into_iter().collect();
    lineages.sort_by_key(|&(l, (n, ..))| (std::cmp::Reverse(n), l));
    writeln!(f, "\n# largest lineages: cells, founder, deepest self-replication generation, |its program|")?;
    for &(l, (n, d, cell)) in lineages.iter().take(10) {
        writeln!(f, "{n:>7} {l:>7} {d:>6} |{}|", glyphs(u, cell))?;
    }
    f.flush()?;
    Ok(format!("|{}|", glyphs(u, groups[0].1)))
}

fn csv_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Run every config headless, one thread each, `threads` at a time; results in input order.
fn run_many(runs: &[(String, Config)], out: &Path, threads: usize) -> Vec<R<Summary>> {
    eprintln!("{} universes on {} threads -> {}", runs.len(), threads.min(runs.len()), out.display());
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R<Summary>>>> = Mutex::new((0..runs.len()).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads.min(runs.len()) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((label, cfg)) = runs.get(i) else { break };
                    let r = Universe::new(cfg.clone())
                        .map_err(Into::into)
                        .and_then(|u| drive(u, &out.join(format!("run_{i:04}")), cfg.time.epochs, 1, false));
                    match &r {
                        Ok(s) => eprintln!(
                            "run_{i:04} [{label}] epoch {} hoe {:.3} life {:?}{} ({:.0}s)",
                            s.stats.epoch,
                            s.stats.high_order_entropy,
                            s.life,
                            if s.alive { " alive" } else { "" },
                            s.secs
                        ),
                        Err(e) => eprintln!("run_{i:04} [{label}] failed: {e}"),
                    }
                    results.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    results.into_inner().unwrap().into_iter().map(Option::unwrap).collect()
}

const SUMMARY_HEADER: &str =
    "run,label,seed,epoch,high_order_entropy,transition_epoch,life_epoch,alive,peak_depth,top_lineage,top_count,secs,\
live,eff_genotypes,species,established,top_program";

fn summary_row(i: usize, label: &str, cfg: &Config, r: &R<Summary>) -> String {
    let opt = |x: Option<u64>| x.map_or(String::new(), |t| t.to_string());
    match r {
        Ok(s) => format!(
            "{i},{},{},{},{:.5},{},{},{},{},{},{},{:.1},{},{:.2},{},{},{}",
            csv_quote(label), cfg.seed, s.stats.epoch, s.stats.high_order_entropy, opt(s.transition), opt(s.life),
            s.alive as u8, s.peak_depth, s.stats.top_lineage, s.stats.top_count, s.secs,
            s.stats.live, s.stats.eff_genotypes, s.stats.species, s.stats.established, csv_quote(&s.top)
        ),
        Err(e) => format!("{i},{},{},,,,,,,,,,,,,,{}", csv_quote(label), cfg.seed, csv_quote(&e.to_string())),
    }
}

fn cmd_sweep(args: &[String]) -> R<()> {
    let runs = config::expand(&fs::read_to_string(&args[0])?)?;
    let out = out_dir(args, &args[0])?;
    let results = run_many(&runs, &out, threads(args)?);
    let mut f = BufWriter::new(File::create(out.join("summary.csv"))?);
    writeln!(f, "{SUMMARY_HEADER}")?;
    for (i, ((label, cfg), r)) in runs.iter().zip(&results).enumerate() {
        writeln!(f, "{}", summary_row(i, label, cfg, r))?;
    }
    f.flush()?;
    let ok: Vec<&Summary> = results.iter().flatten().collect();
    eprintln!(
        "{}/{} finished: {} reached high-order entropy >= 1, {} showed life, {} still alive at the end -> {}",
        ok.len(), runs.len(), ok.iter().filter(|s| s.transition.is_some()).count(),
        ok.iter().filter(|s| s.life.is_some()).count(), ok.iter().filter(|s| s.alive).count(),
        out.join("summary.csv").display()
    );
    Ok(())
}

/// Map of physics: generated laws at one fixed scale, each run headless; `map.csv` holds laws and
/// outcomes per universe, `map_summary.txt` the rate of life for every law value.
fn cmd_map(args: &[String]) -> R<()> {
    let count: u64 = args[0].parse()?;
    let seed: u64 = flag(args, "--seed")?.unwrap_or(1);
    let cells: u32 = flag(args, "--cells")?.unwrap_or(16384);
    let epochs: u64 = flag(args, "--epochs")?.unwrap_or(16384);
    let out = flag::<PathBuf>(args, "--out")?.unwrap_or_else(|| PathBuf::from(format!("runs/map_{seed}")));
    let sets = sets(args);
    let runs = (0..count)
        .map(|i| {
            let mut c = config::generate(rng::mix(seed.wrapping_add(i)), cells, epochs);
            c.output = config::Output { metrics_every: 256, stop_after_life: Some(512), ..Default::default() };
            let c = config::with_overrides(&c.to_toml(), &sets)?;
            Ok((format!("law {i}"), c))
        })
        .collect::<R<Vec<_>>>()?;
    let results = run_many(&runs, &out, threads(args)?);
    let mut csv = BufWriter::new(File::create(out.join("map.csv"))?);
    let names: Vec<&str> = map::features(&runs[0].1).iter().map(|(k, _)| *k).collect();
    writeln!(csv, "{SUMMARY_HEADER},{}", names.join(","))?;
    let mut rows = Vec::new();
    for (i, ((label, cfg), r)) in runs.iter().zip(&results).enumerate() {
        let feats = map::features(cfg);
        let vals: Vec<&str> = feats.iter().map(|(_, v)| v.as_str()).collect();
        writeln!(csv, "{},{}", summary_row(i, label, cfg, r), vals.join(","))?;
        if let Ok(s) = r {
            rows.push((map::bins(cfg), s.peak_depth, s.life.is_some(), s.alive));
        }
    }
    csv.flush()?;
    let table = map::marginals(&rows);
    fs::write(out.join("map_summary.txt"), &table)?;
    eprint!("{table}");
    eprintln!("-> {}", out.join("map.csv").display());
    Ok(())
}

fn cmd_generate(args: &[String]) -> R<()> {
    let cells = flag(args, "--cells")?.unwrap_or(16384);
    let epochs = flag(args, "--epochs")?.unwrap_or(16384);
    let c = config::generate(args[0].parse()?, cells, epochs);
    print!("# procedurally generated universe, seed {}\n{}", args[0], c.to_toml());
    Ok(())
}

fn load(path: &str) -> R<Universe> {
    let mut bytes = Vec::new();
    BufReader::new(File::open(path)?).read_to_end(&mut bytes)?;
    Ok(Universe::load(&mut bytes.as_slice())?)
}

fn cmd_render(args: &[String]) -> R<()> {
    let species = args.iter().any(|a| a == "--species"); // older spelling of --view species
    let view = flag(args, "--view")?.unwrap_or(if species { View::Species } else { View::Bytes });
    save_frame(&load(&args[0])?, Path::new(&args[1]), view)
}

fn cmd_ecology(args: &[String]) -> R<()> {
    use compute::ecology::{cycles, payoff, players, solo};
    let u = load(&args[0])?;
    let k: usize = flag(args, "--top")?.unwrap_or(12);
    let ps = players(&u, k);
    let show = |c: &[u8]| c.iter().map(|&x| u.machine().glyph(x)).collect::<String>();
    if let Some(past) = flag::<String>(args, "--vs")? {
        // time shift: the same assay, but each side's genotypes run on this universe's laws
        let old = players(&load(&past)?, k);
        let mean = |xs: &[compute::ecology::Player], ys: &[compute::ecology::Player]| {
            let (mut s, mut w) = (0.0, 0.0);
            for x in xs {
                for y in ys {
                    let (wt, p) = (x.count as f64 * y.count as f64, payoff(&u, x, y));
                    if p.is_finite() {
                        (s, w) = (s + wt * p, w + wt);
                    }
                }
            }
            s / w.max(1.0)
        };
        println!("epoch {} vs {past}: mean payoff now->past {:+.3}, past->now {:+.3}, now->now {:+.3}, past->past {:+.3}",
            u.epoch(), mean(&ps, &old), mean(&old, &ps), mean(&ps, &ps), mean(&old, &old));
        return Ok(());
    }
    let m: Vec<Vec<f64>> = ps.iter().map(|x| ps.iter().map(|y| payoff(&u, x, y)).collect()).collect();
    let solos: Vec<f64> = ps.iter().map(|x| solo(&u, x)).collect();
    let live: u32 = compute::metrics::genotypes(&u).1.iter().map(|g| g.0).sum();
    let covered: u32 = ps.iter().map(|p| p.count).sum();
    println!("# epoch {}: the {} commonest genotypes hold {covered} of {live} live cells; collision budget {}", u.epoch(), ps.len(), compute::ecology::budget(&u));
    println!("# rank, cells, replicates alone (share of orders), mean payoff vs the others, |program|, a cell holding it");
    for (i, x) in ps.iter().enumerate() {
        let vs: Vec<f64> = m[i].iter().copied().filter(|v| v.is_finite()).collect();
        let mean = vs.iter().sum::<f64>() / vs.len().max(1) as f64;
        println!("{i:>3} {:>6} {:>4.1} {mean:+.2} |{}| {}", x.count, solos[i], show(&x.code), x.cell);
    }
    println!("\n# payoff of row against column (+ took both cells, - lost its own, . held its own)");
    for (i, row) in m.iter().enumerate() {
        let cells: String = row.iter().map(|&v| match v { v if v.is_nan() => '=', v if v > 0.25 => '+', v if v < -0.25 => '-', _ => '.' }).collect();
        println!("{i:>3} {cells}");
    }
    let (cyc, all) = cycles(&m);
    println!("\ndominance cycles (x beats y beats z beats x): {cyc} of {all} fully ordered triads");
    for (i, x) in ps.iter().enumerate() {
        let hosts: Vec<usize> = (0..ps.len()).filter(|&j| solos[j] > 0.0 && m[i][j] > 0.0).collect();
        if solos[i] == 0.0 && !hosts.is_empty() {
            println!("candidate parasite (check with trace): {i} cannot copy its own program into an empty cell but gains against replicators {hosts:?} |{}|", show(&x.code));
        }
    }
    Ok(())
}

fn cmd_trace(args: &[String]) -> R<()> {
    let u = load(&args[0])?;
    let (a, b): (usize, usize) = (args[1].parse()?, args[2].parse()?);
    if a >= u.cells() || b >= u.cells() || a == b {
        return Err(format!("cells must be distinct and below {}", u.cells()).into());
    }
    let max: usize = flag(args, "--max")?.unwrap_or(200);
    let (before, after, steps, e) = u.trace(a, b);
    let show = |t: &[u8]| t.iter().map(|&x| u.machine().glyph(x)).collect::<String>();
    println!("before |{}|", show(&before));
    for (i, s) in steps.iter().take(max).enumerate() {
        println!("{i:>6}  pointer {}  ip {:>5}  h0 {:>5}  h1 {:>5}  {}", s.thread, s.ip, s.h0, s.h1, u.machine().glyph(s.op));
    }
    if steps.len() > max {
        println!("   ... {} more steps", steps.len() - max);
    }
    println!("after  |{}|", show(&after));
    println!("{e:?}");
    Ok(())
}

/// Film a universe: render a frame every `--every` epochs and pipe raw RGB into ffmpeg.
fn cmd_video(args: &[String]) -> R<()> {
    let mut u = open(&args[0], args)?;
    let target: u64 = flag(args, "--epochs")?.unwrap_or(u.config().time.epochs);
    let fps: u32 = flag::<u32>(args, "--fps")?.unwrap_or(30).max(1);
    // default: about 20 seconds of video, whatever the run length
    let span = target.saturating_sub(u.epoch());
    let every: u64 = flag::<u64>(args, "--every")?.unwrap_or(span.div_ceil(20 * fps as u64)).max(1);
    let crf: u32 = flag(args, "--crf")?.unwrap_or(23); // x264 quality: lower = better and bigger
    let height: usize = flag::<usize>(args, "--height")?.unwrap_or(1080).max(2) & !1;
    let out = match flag::<PathBuf>(args, "--out")? {
        Some(p) => p,
        None => out_dir(args, &args[0])?.with_extension("mp4"),
    };
    let threads = threads(args)?;
    let (w, h, _) = render::frame(&u, View::Bytes);
    // bytes are unreadable when a big soup is shrunk to video size; species colours survive it
    let view = flag(args, "--view")?.unwrap_or(if h > 2 * height { View::Species } else { View::Bytes });
    // integer upscale keeps every byte a crisp square; larger frames are averaged down
    let scale = match height / h {
        0 => format!("scale=-2:{height}:flags=area"),
        k => format!("scale=iw*{k}:ih*{k}:flags=neighbor,pad=ceil(iw/2)*2:ceil(ih/2)*2"),
    };
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    let frames = target.saturating_sub(u.epoch()).div_ceil(every) + 1;
    eprintln!(
        "{frames} frames ({w}x{h}, every {every} epochs, {:.1}s at {fps} fps) -> {}",
        frames as f64 / fps as f64,
        out.display()
    );
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24"])
        .args(["-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-", "-vf", &scale])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", &crf.to_string(), "-pix_fmt", "yuv420p", "-movflags", "+faststart"])
        .arg(&out)
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start ffmpeg ({e}); install it (e.g. `brew install ffmpeg`)"))?;
    let mut pipe = ff.stdin.take().unwrap();
    let t0 = Instant::now();
    let mut last = Instant::now();
    for i in 0.. {
        let (_, _, mut img) = render::frame(&u, view);
        render::stamp(&mut img, w, h, u.epoch());
        if pipe.write_all(&img).is_err() {
            break; // ffmpeg quit: its stderr below says why
        }
        if u.epoch() >= target {
            break;
        }
        for _ in 0..every.min(target - u.epoch()) {
            u.step(threads);
        }
        if last.elapsed().as_secs() >= 2 {
            last = Instant::now();
            eprintln!("frame {}/{frames}  epoch {}  {:.1} frames/s", i + 1, u.epoch(), (i + 1) as f64 / t0.elapsed().as_secs_f64());
        }
    }
    drop(pipe);
    let done = ff.wait_with_output()?;
    if !done.status.success() {
        return Err(format!("ffmpeg failed ({}): {}", done.status, String::from_utf8_lossy(&done.stderr).trim()).into());
    }
    eprintln!("done: {} in {:.1}s", out.display(), t0.elapsed().as_secs_f64());
    Ok(())
}

fn cmd_watch(args: &[String]) -> R<()> {
    let u = open(&args[0], args)?;
    let target = flag(args, "--epochs")?.unwrap_or(u.config().time.epochs);
    let save_dir = out_dir(args, &args[0])?.join("watch");
    watch::serve(u, flag(args, "--port")?.unwrap_or(8000), threads(args)?, target, &save_dir)
}

/// Invasion assay (see `compute::invade`): forks of the present population, CSV out, summary on stderr.
fn cmd_invade(args: &[String]) -> R<()> {
    use compute::invade::{self, Opts};
    let from: String = flag(args, "--from")?.ok_or("invade needs --from <source.bin>")?;
    let d = Opts::default();
    let o = Opts {
        top: flag(args, "--top")?.unwrap_or(d.top),
        copies: flag(args, "--copies")?,
        epochs: flag(args, "--epochs")?.unwrap_or(d.epochs),
        reps: flag(args, "--reps")?.unwrap_or(d.reps),
        every: flag(args, "--every")?.unwrap_or(d.every),
        threads: threads(args)?,
    };
    let rows = invade::run(&fs::read(&args[0])?, &fs::read(&from)?, &o)?;
    let src = load(&from)?;
    let programs: Vec<String> = compute::ecology::players(&src, o.top).iter().map(|p| glyphs(&src, p.cell as usize)).collect();
    let mut w: Box<dyn Write> = match flag::<PathBuf>(args, "--out")? {
        Some(p) => Box::new(BufWriter::new(File::create(p)?)),
        None => Box::new(BufWriter::new(std::io::stdout().lock())),
    };
    writeln!(w, "{}", invade::HEADER)?;
    for r in &rows {
        writeln!(w, "{}", r.csv())?;
    }
    w.flush()?;
    eprint!("{}", invade::summary(&rows, &programs));
    Ok(())
}

/// Solo profile of each snapshot's commonest genotypes, as CSV on stdout.
fn cmd_profile(args: &[String]) -> R<()> {
    let k: usize = flag(args, "--top")?.unwrap_or(10);
    println!("epoch,rank,count,ops,solo_first,solo_second,cost_first,cost_second,essential,program,core,method,net");
    for path in args.iter().take_while(|a| !a.starts_with("--")) {
        let u = load(path)?;
        for (i, p) in compute::ecology::players(&u, k).iter().enumerate() {
            let f = compute::invade::profile(&u, &p.code);
            println!(
                "{},{i},{},{},{},{},{},{},{},{},{},{},{}",
                u.epoch(), p.count, f.ops, f.solo[0] as u8, f.solo[1] as u8, f.cost[0], f.cost[1],
                f.essential.map_or(String::new(), |e| e.to_string()), csv_quote(&glyphs(&u, p.cell as usize)),
                csv_quote(&f.core.iter().flatten().map(|&b| u.machine().glyph(b)).collect::<String>()),
                method::of(u.machine(), &p.code).map_or(String::new(), method::show),
                net::of(u.machine(), &p.code, u.config().time.max_steps).map_or(String::new(), |n| format!("{n:?}").to_lowercase())
            );
        }
    }
    Ok(())
}
