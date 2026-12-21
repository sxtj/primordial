# Quickstart

A 15-minute tour, from building the engine to tracing what a replicator does. Every command
assumes the repo root and Rust 1.85 or later (edition 2024); `ffmpeg` is needed only for videos.

## 1. Build and check

```sh
cargo build --release
cargo test --release
alias compute=./target/release/compute
```

## 2. Watch a replicator take over (seconds)

```sh
cargo run --release --example seeded_replicator
```

The example (`examples/seeded_replicator.rs`) shows the library API on its own: it seeds 16 copies
of a hand-written palindrome into 8,192 random cells and prints, every 20 epochs, the
self-copies, the live cells, and the commonest program. Within about 100 epochs nearly every
cell is running a copy.

## 3. Watch life appear from nothing (minutes)

```sh
compute watch universes/bff_grid.toml      # open http://127.0.0.1:8000
```

No program is seeded here. Random bytes collide on a 240×135 grid, and near epoch 5,200 a
replicator appears in one corner and spreads over the grid. Space pauses, → steps one epoch,
V cycles through the bytes, species and genotype views, and S saves a snapshot.

To film it instead: `compute video universes/bff_grid.toml --every 25` (this is how
`docs/demo.gif` was made).

## 4. Run, then read the results

```sh
compute run universes/bff_grid.toml --epochs 7000 --out runs/grid
```

Writes to `runs/grid/`:
- `metrics.csv`: one row per metrics epoch: entropy, copies, self-copies, live cells, genotypes,
  species and more (columns are described in the README);
- `top.txt`: the commonest programs and the largest lineages;
- `snap_*.bin`, `final.bin`: snapshots you can resume, film, trace or assay.

The run ends with a summary: when the entropy transition happened, when the detector first saw a
self-replication chain, and the most common cell.

## 5. Look inside one collision

```sh
compute trace runs/grid/final.bin 0 1 --max 40
```

Replays the collision of cells 0 and 1 step by step (instruction pointer, both heads, the
instruction), without changing the universe.

## 6. Who beats whom

```sh
compute ecology runs/grid/final.bin --top 20
```

Collides the 20 commonest genotypes pairwise. It reports which replicate alone, a payoff matrix,
dominance cycles and candidate parasites. `--vs older_snapshot.bin` pits the present against the
past.

## 7. Change the laws

Laws are one TOML file. Copy `universes/bff_soup.toml` and edit it, or override from the command
line:

```sh
compute run universes/bff_grid.toml --set death_rate=0.002 --set machine.schedule=concurrent
compute generate 42 > my_universe.toml     # random laws
compute sweep universes/evo_energy.toml    # every combination in [sweep], in parallel
```

The README lists every law. `RESEARCH.md` records the open-ended-evolution experiments, with the
configs to reproduce each one.
