# primordial

A deterministic, parallel engine (CLI and crate: `compute`) for building universes in which computational life can emerge.

A universe is a block of memory plus a set of laws. Memory is `cells × cell_len` bytes, and every byte is both an instruction and data. Each epoch, cells that are neighbours in space collide. Their bytes are joined into one tape, the tape runs in place (it can rewrite itself and its partner), and it is split back into the two cells. The engine never copies a program on its behalf. Any reproduction you see is something programs do to each other.

![A replicator appears in a random 240×135 grid and spreads over it](docs/demo.gif)

*`universes/bff_grid.toml`, filmed with `compute video`: random bytes, no seeded program. A replicator appears and spreads over the grid.*

## The project in one minute

**The question.** Put random bytes in a box, let them run as programs on each other, and self-copying programs appear with nobody writing them. Then what? Does evolution keep going, or does the first good copier win and everything stop?

**What happened.** Fourteen experiments, most of them in worlds of 4,096 small programs, each repeated with several random seeds and set against controls. "Steps" are epochs: one round in which every program meets another.

1. **Hunger makes better copiers.** When programs starve if they waste energy, they evolve to make one copy and stop, for 5 to 25 times less energy than their ancestors. No other law here made them better at copying. (Experiment 4)
2. **Evolution games the test.** A disease that kills programs that copy the same way was dodged in 4 of 4 worlds, by writing every byte twice: the same copy, which the test read as a new method. When the test looked at where the bytes land instead, nobody got around it in 12 worlds and 20,000 steps each. (Experiments 11, 12 and 13)
3. **A rival can force a defence, or wipe you out.** Claude wrote a program that copies the other way round, and 40 copies of it became the majority in 8 of 8 new worlds within 100 steps. In 24 runs (8 worlds, 3 random futures each) the old programs survived 15 times, each time after their copying code had moved away from the edge, where the rival strikes first. They were wiped out 9 times, and in none of those had it moved. (In one of the 15 it later moved back.) By the stricter rule set beforehand, the defence repeated in only 3 of 8 worlds. (Experiments 12 and 13)
4. **Company decides what a program turns into.** In worlds of its own, that same rival evolved into a half-length program packed twice into each cell, in 7 of 8 worlds. While the old programs were alive it did so in 0 of 24 runs. (Experiment 13)

**What did not work.** Nothing here is open-ended evolution. Where programs did get better at copying, it was one short bout, and then they stalled. No parasites and no partnerships were confirmed, and programs did not keep getting more complex. There was no arms race either: the rival was not shown to answer the defence (it passed the test in 3 of 8 worlds, and the bar was 6).

**Reproduce one result.** Finding 3, first part: eight new worlds, with and without the rival. It needs Rust and [`uv`](https://docs.astral.sh/uv/), and takes about 50 minutes on 8 cores.

```
cargo build --release && mkdir -p runs/bin && cp target/release/compute runs/bin/compute
uv run scripts/answer.py runs/bin/compute worlds    # eight worlds from epoch 0 to 30,100
uv run scripts/answer.py runs/bin/compute arms      # with the rival, without it, and the rival alone, to 50,000
uv run scripts/answer.py runs/bin/compute test1     # where the copying code sits: ends with "3 of 8 worlds"
```

Only have a minute? `cargo run --release --example seeded_replicator` shows one replicator taking over a world.

The full lab notebook, with every failed idea, is [`RESEARCH.md`](RESEARCH.md); its Synthesis is the place to start. The project is finished; [`HANDOFF.md`](HANDOFF.md) lists what is still open.

New here? [`docs/quickstart.md`](docs/quickstart.md) is a 15-minute tour, and
[`examples/seeded_replicator.rs`](examples/seeded_replicator.rs) is the smallest use of the library.

```
cargo build --release
./target/release/compute run universes/bff_soup.toml        # the paper's primordial soup
./target/release/compute sweep universes/sweep_mutation.toml  # many universes in parallel
./target/release/compute generate 42 > my_universe.toml       # procedurally generated laws
./target/release/compute map 200                              # map of physics: where does life appear?
./target/release/compute watch universes/bff_grid.toml        # watch it live in the browser
./target/release/compute video universes/bff_grid.toml --every 25   # timelapse MP4 (needs ffmpeg)
./target/release/compute ecology runs/x/snap_0006000.bin       # who beats whom among the commonest genotypes
./target/release/compute invade runs/x/snap_0010000.bin --from runs/x/snap_0002000.bin  # does the past invade the present?
./target/release/compute profile runs/x/snap_*.bin --top 3     # copy cost, essential instructions, copy method and copy arrangement over time
./target/release/compute run runs/x/snap_0005000.bin --fork 1 --epochs 8000  # an alternative future from a snapshot
cargo run --release --example seeded_replicator               # library example: a replicator takes over
cargo test --release                                          # semantics + determinism checks
```

## First universe: BFF (results from 2026-12-13, M3 Pro, 11 cores)

`universes/` holds the BFF language from Agüera y Arcas et al. 2024 ("Computational Life"), set up as a 0-D soup, a 2-D grid and a 1-D ring with an energy law, along with sweeps and a procedurally generated universe. With no seeded programs and no fitness function:

| Experiment | Config | Result |
|---|---|---|
| Spontaneous emergence, soup of 2^17 × 64 B, ≤16k epochs | `emergence_sweep.toml` | 5/11 runs reached high-order entropy ≥ 1 (the paper reports ~40%). In 3 of them a replicator took over (zeros ~0%, instructions >20%). The other 2 were "zero-poisoning" events: a replicator that copies zeros spread, then collapsed (the paper describes this too). In run 7, a poisoning phase was followed by a second replicator family (loop `[< } ,]`) taking over as zeros fell from 16% to 7.5%, which resembles the paper's Fig. 2. |
| Spontaneous emergence, 240×135 grid | `grid_sweep.toml` | 4/22 reached ≥ 1. Run 14 then collapsed. Runs 3, 6 and 20 reached ≥ 2 before the sweep stopped them. Replayed to epoch 12000, runs 3 and 6 both end in a sustained takeover (thousands of self-copies per epoch, chains over 1000 generations deep, one lineage in every cell). In run 3 the detector saw life at epoch 5557, about 3000 epochs before entropy crossed 1; its largest lineage grew from 334 cells at epoch 6000 to 19875 at 8500. Run 20 was replayed with frames: a replicator appears in a corner near epoch 5200 and takes over the grid. `bff_grid.toml` uses that seed. |
| Seeded control: one hand-written replicator | `seeded_sweep.toml` | 7/22 took over within 128 epochs (the paper reports 22% over 1000 runs). In one of the 7, a different replicator dominated instead of the seed. |

Emergent replicators from these runs, shown as glyphs (spaces are inert data):
```
soup run 0:  [         {      .>     ] ]     >.      {         [}   ><, , <
grid run 20:              [   {.   >  ] . .           . . ]  >   .{   [
```
Both are near-palindromes built around a `{.>` copy loop: they copy themselves backwards into their partner, and since they read the same backwards, the copy is exact.

Throughput, measured on the paper-size soup before the transition (~36M steps/epoch, where data bytes count as no-op steps): one thread runs 128 epochs in 7.0 s (~0.66G steps/s), and all threads run 512 epochs in 5.0 s (~100 epochs/s, ~3.7G steps/s). The replication detector and lineage tracking added later cost about 13% of that (5.6 s for the same 512 epochs; about 7% is the detector itself). Memory is the soup plus one scratch copy (16 MB for 2^17 × 64 B), plus 6 bytes per cell for lineage.

## Detecting life

High-order entropy measures repetition, not replication: a soup flooded with copied zeros scores high and then collapses (emergence runs 1 and 10 above). So the engine also watches every collision for code moving between cells (`src/detect.rs`):

- A cell's **code** is its set of 6-byte windows that hold at least 3 instructions of at least 2 kinds (zeros and repeated bytes do not count). Windows are compared forwards and reversed, at any offset, so backwards and shifted copies are found.
- A **flow** into a cell is when it gains at least half of its partner's code windows. If the partner keeps its code, it is a **copy**; if not, a **transfer**.
- A copy is a **self-copy** when the source's own code wrote it: the source made at least as many copy-writes into the target as the target made into itself (under the sequential schedule, writes by instructions in the source's half; under the concurrent one, by the source's own pointer). The results below were measured with an earlier rule (most of the collision's energy spent with the pointer in the source's half). The two agree on ordinary replication; the change matters once both cells run code.
- Each cell carries a **lineage** (the founding cell its content descends from; any flow passes it on) and a **depth** (self-copies behind it; only a self-copy adds one).
- **Life** is the first self-copy at depth 16: a chain of 16 generations, each made by its parent's own code. **Alive** at the end means life was seen and, over the last 64 epochs, cells still made at least 1 self-copy per 4096 cells per epoch.

Checked against the earlier runs: in the seeded sweep it flags 8 runs with life and 7 alive, exactly the 7 takeovers (the 8th replicator spread 16 generations deep, then died). In a random BFF soup no chain gets past 2 generations (tested). That false-positive check covers 64-byte BFF only: with generated instruction sets, cells flooded with two instructions (for example `,,,,<,,,<<<,,,,,`, 98% instructions) can pass as code and build chains 8–17 deep, in cells of 16 to 64 bytes (see the map below). Soup runs 0, 5 and 7 make 4,400–49,000 self-copies per epoch, collapsed run 1 makes 10. Run 10's zero-poisoning shows as life at epoch 5936, then not alive. Lineage is observation only and never feeds back: soup run 0 (`bff_soup.toml`) still reaches the same state hash at epoch 1536 as before the detector existed.

## Laws (all in one TOML file)

| Law | Key | Options |
|---|---|---|
| Space | `[space] kind` | `well_mixed` (0-D soup), `ring` (1-D linear memory, `radius`), `grid` (2-D, `width`, `radius`, `wrap`), `graph` (an edge-list file `edges = "g.txt"`, or a seeded small-world graph built from `degree` and `rewire`) |
| Matter | `[matter]` | `cells`, `cell_len`, `init = "random" \| "zero"`; `[[program]] code = "...", count = N` adds hand-written programs |
| Instruction set | `[machine] kind = "head"` | `[machine.ops]` maps each primitive to the bytes that encode it (characters or byte arrays). Unlisted bytes are inert data. `[machine.cost]` sets the energy cost of each primitive. `copy_into = "zero"` makes copies land only on zero bytes (free substrate); the default is `"any"`. `schedule = "concurrent"` gives each cell of a collision its own pointer and heads, started at its own first byte, taking turns (Core War style); the default `"sequential"` is BFF's single pointer from the first cell. |
| Time | `[time]` | `epochs`, `max_steps` (budget of one collision) |
| Energy | `[energy]` (optional) | `capacity`, `regen`: cells store energy, colliding cells pool it as their budget and split what is left. `starve = true`: a cell left with no energy dies (bytes reclaimed as zeros). `patch`, `contrast`: income on a checkerboard of `patch`-sized blocks, `regen × (1 ± contrast)`, same mean (grid coordinates; index blocks elsewhere) |
| Death | `death_rate` | per-cell, per-epoch chance that the whole cell dies: its bytes are reclaimed as zeros and its lineage restarts |
| Disease | `[disease]` (optional) | `rate`, `start`, `end`: when two non-empty cells are paired in epochs `start..end` and hold the same program, both die before the collision runs, with probability `rate`. `target = "method"` matches how they copy instead of what they look like: each cell is run alone against an empty partner for at most 1,500 steps, and its method is the commonest (step of the read head, step of the write head) between one byte its own pointer copies into the partner and the next; fewer than 32 such steps is no method, which never matches. A program that writes each byte twice counts as another method, a known loophole (`RESEARCH.md`, experiment 11). `target = "net"` matches where each copied byte ends up: the copy is mirrored, forward or something else, whoever's pointer wrote it, and however slowly (experiment 12; one known hole, programs that copy only next to a live partner). `target = "random"` ignores the programs (control). Its coin is a hash of seed, epoch and pair, so a run equals its disease-free twin until `start` |
| Mutation | `mutation_rate` | per-byte, per-epoch replacement probability |
| Decay | `decay_rate` | per-byte, per-epoch chance of falling back to zero (recycles substrate) |
| Seed | `seed` | every random choice derives from it |

The primitives of the head machine are `h0_dec h0_inc h1_dec h1_inc dec inc copy_01 copy_10 loop_start loop_end swap_heads h1_to_h0 h0_to_ip zero halt swap`, defined in `src/machine.rs`. BFF is the first ten, encoded as `< > { } - + . , [ ]`. `swap` exchanges the bytes under the two heads: it moves information without duplicating it.

## Costly copying

In BFF a copy costs the same as any other instruction, and that is part of why replicators win so easily. Two laws make copying expensive, so it can be studied as a resource problem:

- `[machine.cost] copy_01 = c, copy_10 = c` with an `[energy]` law: each copy spends `c` energy, and cells only regain `regen` per epoch.
- `copy_into = "zero"`: a copy only lands on a zero byte, so a replicator needs free space; `decay_rate` turns bytes back into zeros.

Persistence probes (seeding 8 palindromes and 8 copies of the replicator that emerged in soup run 0 into 8192 random cells, 512 epochs, 4 replicates each):

| | regen 8192 (energy never binds) | regen 1024 | regen 256 |
|---|---|---|---|
| copy cost 1 | 4/4 alive | 4/4 | 4/4 |
| 4 | 4/4 | 4/4 | 4/4 |
| 16 | 4/4 | 4/4 | 1/4 clearly alive, 3 copying 1–3 times per epoch, at the alive threshold (4/4 life) |
| 64 | 4/4 | 1/4 alive (4/4 life) | 0/4 (1/4 life) |
| 128 | 0/4 | 0/4 | 0/4 |

`universes/costly_copy_probe.toml` reproduces this. There are two separate walls:

- **Budget wall (cost 128).** A 64-byte copy then needs about 8.4k steps, more than one collision's `max_steps` of 8192, so no copy can finish at any regen. With `max_steps` (and energy capacity and regen) raised to 32768, all 4 replicates survive at cost 128.
- **Energy wall.** Where income is low and copies are dear, replicators boom and then bust. At cost 64 / regen 1024 they spread to 2,600–7,000 cells, then self-copies fall from 100–280 per epoch to 0–3, because colliding cells pool their energy and a replicator drains its partners. In 1 of the 4 runs a population survived at a steady ~150–200 self-copies per epoch. At cost 16 / regen 256, one run grew to 820 self-copies per epoch; the other three linger at 1–3, which the alive rule (2 per epoch at 8192 cells) cannot reliably call.

Zero-only copying (`universes/zero_copy_probe.toml`) is sterile in a random soup: at decay rates from 0 to 0.05, a copy finds almost no zero bytes to land on. In an all-zero soup, the replicators fill the world in fewer than 16 doublings (8192 cells) and then stop, because there is no free space left. Byte-wise decay at 0.001–0.01 does not free whole cells fast enough to restart them, and 0.05 erodes the replicators. No run reached depth 16. Making this law work probably needs whole cells freed at once. The death law (`death_rate`) now does that, but the two have not been tried together.

## Open-ended evolution

`RESEARCH.md` is the lab notebook for what happens after life appears: death, starvation,
the concurrent schedule, genotype and species metrics, interaction assays (`compute ecology`),
and the experiments run with them (`universes/evo_*.toml`). `scripts/evo_report.py` summarises
their sweeps.

Short version so far, all from 4,096-cell worlds:

- Starvation is the only law that made programs better at copying (5–25× cheaper). Then evolution stalls.
- Diseases that kill lookalikes, or programs that copy the same way, get dodged: by disguises (experiment 10) and by writing every byte twice (experiment 11).
- A disease that matches where the copy lands was not dodged in 4 of 4 worlds and 20,000 epochs. They lived on at 55% of their normal numbers (experiment 12).
- Given a hand-written rival that copies the other way round, and with that disease on, 4 of 4 worlds moved their copy loop inward, away from where the rival strikes first; none of 12 runs without the rival did. It works as a defence in 3 of the 4, and one of those lost it again after the rival died out. Without the disease the same rival wiped out 3 of 4 worlds.
- In 8 new worlds that happened in 3 by the epoch of the test and in 5 by the end; in the other 3 the residents were wiped out. The rival was not shown to answer, but in worlds of its own it evolved into something else (experiment 13).

None of this is open-ended evolution.

## Map of physics

`compute map N` generates N universes with random laws at one fixed scale (default 16384 cells × 16384 epochs, stopping 512 epochs after life appears) and runs them headless:

- The laws sampled are space, reach, cell length, step budget, mutation, decay, copy cost, `copy_into`, energy, and the instruction set (which primitives exist and how many byte values encode each).
- Outputs are `map.csv` (every law and outcome per universe) and `map_summary.txt` (for each law value: the share of universes with chains of at least 8 generations, with life, and still alive).
- `--seed` picks a different set of universes, and `--set key=value` fixes a law across all of them.
- Every row can be replayed from `run_NNNN/config.toml`.

Calibration (`universes/map_calibration.toml`): plain BFF at this scale showed life in 2 of 22 universes (both died out before the end), so a law with a life rate near 10% is doing about as well as BFF. Lifeless BFF soups peaked at chains of 2–6 generations.

First map (`compute map 330 --seed 1`, 3.7 CPU hours, 22 minutes on 11 cores; `runs/map_1/`): the detector flagged life in 8 of 330 universes. One of them (315) is a two-instruction flood, not a replicator, so **7 universes (2.1%) evolved multi-instruction replicators, and 6 were still alive at the end.** With so few positives, these are observations, not rankings. Treat the `deep%` column in `map_summary.txt` with care: 4 of its 11 universes (139, 220, 259, 315) are `<`/`,` floods, in 16-, 32- and 64-byte cells. `map.csv` and the lineage section of each `top.txt` show which is which.

- Every universe with life had both copy primitives, loops, `copy_into = "any"`, decay below 0.001, and a step budget that covers at least 4 whole-cell copies. No life appeared without them (for example 0 of 85 with zero-only copying, and 0 of 70 with a copy budget under 4). Each of those zeros alone is weak evidence (p ≈ 0.15–0.2 at the overall rate), but they match the probes above.
- **Expensive copying did not prevent spontaneous life.** Universes 24 (copy cost 8) and 244 (copy cost 16, with an energy law) were 64-byte grids with high mutation (~0.0011–0.0015). Life appeared by epochs 656 and 394, about as early as the fastest BFF calibration run (295), as near-palindromic replicators (`[ }< ,] ], <} [` in 24, `[ . > { ]] { > . [` in 244).
- Life was more common at mutation ≥ 0.0003 (6 of 106) than below (1 of 148) or at zero (0 of 76), and with 64-byte cells and 8192-step budgets.
- No graph universe (0 of 88) showed even an 8-generation chain. That could be chance (p ≈ 0.15) or the sparse pairing on low-degree graphs; it has not been investigated.

Each universe's laws and outcome are one row of `runs/map_1/map.csv`. For example, universe 24 replays with `compute run runs/map_1/run_0024/config.toml --set output.frame_every=64`.

**Sweeps.** Add `[sweep]` with dotted keys mapped to value lists. The sweep runs the cartesian product. `replicates = N` repeats each point with derived seeds:

```toml
[sweep]
mutation_rate = [0.0, 0.00024, 0.001]
"space.radius" = [1, 2, 3]
replicates = 10
```

Each universe runs on one thread, and only `--threads` universes are in memory at once, so thousands of runs are fine. Results go to `runs/<name>/run_NNNN/` plus `summary.csv`.

## Determinism and replay

- The history is a pure function of the config. Every random draw (pairing, mutation) happens on one thread in a fixed order. Execution is then parallel over disjoint pairs and has no randomness. Results are bit-identical for any `--threads` (tested).
- A snapshot (`*.bin`, format `CUSNAP02`) holds the config, epoch, RNG state, memory, energy, lineage and depth. Older `CUSNAP01` snapshots still load, with lineage restarted. `compute run snap.bin --epochs N` continues it exactly. Each row of `metrics.csv` carries a state `hash`, so two replays can be compared directly. On a snapshot, `--set output.frame_every=16` (or any `output.*` key) changes what gets recorded, never the laws.
- `--set key=value` overrides any config key without editing the file, for example `--set mutation_rate=0.001`.
- Sweeps run headless. To watch one, replay it with visuals on: `compute run runs/grid_sweep/run_0020/config.toml --set output.frame_every=100`. It reproduces the same hashes.
- A graph `edges` file is referenced by path, not embedded in snapshots. Keep it in place to replay.
- One caveat: mutation sampling uses `f64::ln`, so the same binary on the same platform is exact, but a different libm could in principle diverge.

## Watching and filming

**Live:** `compute watch <config | snapshot>` runs the universe and serves a viewer at `http://127.0.0.1:8000` (`--port` changes it).
- Controls: pause/play (space), step one epoch (→), speed limit in epochs per second, and Bytes/Species/Genotype view (V).
- Frames are sent uncompressed. Small universes update smoothly, but a paper-size soup (2904×2896, 34 MB per frame) refreshes only a few times per second.
- **Save snapshot** (S) writes `runs/<name>/watch/epoch_N.bin` plus a PNG. You can trace that snapshot, film it, or resume it.
- The page pulls a frame only when it is ready to draw one, so the simulation runs flat out in between.
- It listens on localhost only. To watch a universe running on a server, use `ssh -L 8000:127.0.0.1:8000 server`.

**Video:** `compute video <config | snapshot> [--every K] [--fps 30] [--epochs N] [--view bytes|species|genotype] [--height 1080] [--crf 23] [--out file.mp4]`. It renders one frame every K epochs, stamps the epoch number in the corner, and pipes raw frames into `ffmpeg`. The output is H.264 High profile, `yuv420p`, with `faststart`, the widely playable settings; frame counts were checked with `ffprobe`.
- **Timelapse:** `--every` sets the speed. `--every 25 --fps 30` turns 7500 epochs into a 10-second clip. Without `--every`, the whole run is fitted into about 20 seconds.
- **Size:** frames smaller than `--height` are scaled up by a whole number, so each byte stays a crisp square. Larger frames are averaged down. Random bytes barely compress: the 240×135 grid in bytes view takes about 8 MB per second of video at the default `--crf 23`. Raise `--crf` (28 halves it) or use `--view species` for smaller files.
- **View:** big soups default to the species view, because individual bytes don't survive shrinking. `--view genotype` gives every exact program its own flat colour (empty cells black, debris dark grey); use it to see whether one program dominates, which the species view hides because it averages instruction colours.
- **Skip the boring part:** run up to the interesting epoch first, then film from the snapshot: `compute run cfg.toml --epochs 5000` writes `final.bin`, then run `compute video runs/cfg/final.bin --epochs 6500`.
- **Film any past run:** histories are deterministic, so you can film any sweep or map run after the fact from its `config.toml`, for example `compute video runs/map_1/run_0024/config.toml --epochs 2000 --every 4`.

## Outputs, for analysis and visualizers

The simulation never renders. Front ends only read state:

- `Universe::memory()`, `cell(i)`, `energy()`: zero-copy views.
- `Universe::events()`: the last epoch's collisions, as `Interaction { a, b, exec: { steps, first_half, ip, h0, h1, halt }, changed: [bytes changed in a, in b], flow: [into a, into b] }`. `mutations()` and `decays()` give the byte offsets changed by those laws.
- `Universe::lineage()`, `depth()`: per cell, the founding cell its content descends from and how many self-made copies deep it is (see the detector below).
- `render::frame(&u, View::Bytes | View::Species | View::Genotype)`: an RGB buffer. Each cell is a square block of its bytes. Colour shows the instruction, brightness shows activity (idle, collided, or rewritten), and dots mark the final instruction pointer (white), head0 (red) and head1 (cyan). `Species` gives each cell one colour: the mean colour of its instructions, with brightness set by instruction density. Related programs look alike, so colonies show up as lit patches on a dark pre-life background. The pointer dots are drawn only in `Bytes`.
- `Universe::trace(a, b)`, or `compute trace snap.bin A B`: runs a collision of cells A and B on the current memory step by step (whose pointer, where it is, heads, instruction), without changing the universe.

Files a run writes:

| File | Contents |
|---|---|
| `metrics.csv` | high-order entropy, Shannon entropy, compressed bits/byte, op/zero fraction, distinct cells, top count, mean steps, detector counts (copies, self-copies, transfers), deepest chain, lineages, largest lineage, state hash; then ecology: occupied and live cells, genotypes (count, effective number, top count and id, top's instruction count), hijacked copies, two-way exchanges, species (count, effective number), deaths, newly abundant and ever-abundant genotypes, faithful copies, copies into occupied cells and how many of those were faithful, collisions this epoch, mean replication depth of occupied cells, cells killed by the disease law, number of copy methods, share of occupied cells with the commonest method, share with none (defined in `RESEARCH.md`), then occupied cells whose copies come out mirrored, forward, otherwise arranged, or not at all (`net_*`). Measuring methods runs every distinct cell once more per row: about 4% slower on one thread and 18% on ten for the paper-size soup with a row every 64 epochs |
| `abundant.csv` | per metrics row: `epoch,gid,count` for every abundant genotype (genotype lifetimes, sweeps, evolutionary activity) |
| `methods.csv` | per metrics row: `epoch,method,count,slow` for every copy method, as `read/write` steps (`+1/-1` reads forwards and writes backwards); `slow` counts cells with no method in 1,500 steps that show this one given the full `max_steps` |
| `genotypes.txt` | `gid epoch |program|` the first time each genotype became abundant |
| `events.bin` | per epoch: `EVN2`, epoch u64, #collisions u32, #mutations u32, #decays u32, then 32-byte collision records (with the detected flows), then u32 mutated and decayed offsets (all little-endian; layout in `Universe::write_events`) |
| `frame_*.png` / `species_*.png`, `final.png` / `final_species.png` | rendered frames, both views |
| `snap_*.bin`, `final.bin` | snapshots |
| `top.txt` | the 20 most common programs, then the 10 largest lineages with their deepest program |
| `summary.csv` (sweeps), `map.csv`, `map_summary.txt` (maps) | one row per universe: outcome (transition, life, alive, depth) and, for maps, every law |

High-order entropy is Shannon entropy minus compressed bits per byte, following Agüera y Arcas et al. 2024. It is about 0 for noise and large when memory fills with copies of a structure. A value of 1 or more marks a transition. This engine uses deflate where the paper used brotli, so absolute values differ somewhat.

## Extending

- **New instruction architecture** (stack machine, SUBLEQ, Z80, and so on): implement `machine::Machine` and add a `MachineCfg` variant.
- **New space**: add a `Space` variant and a `Topology` arm. All the engine needs from a space is `neighbor()` and `pair()`.
- **New metric**: read `Universe` in `metrics.rs`.

## Layout

`rng.rs` (owned PRNG and hash), `config.rs` (laws, sweeps, generation), `machine.rs` (instruction sets), `space.rs` (topologies and collision schedule), `universe.rs` (state, step, snapshots, events, lineage), `detect.rs` (replication detector), `method.rs` (how a cell copies), `net.rs` (where its copy lands), `ecology.rs` (interaction assays), `invade.rs` (invasion assay and genotype profiles), `map.rs` (law features and life-rate tables), `metrics.rs`, `render.rs` (frames and PNG), `main.rs` (CLI, video), `watch.rs` + `watch.html` (live viewer). `examples/` holds a library example and `net_escapes.rs` (a search for mutants that get round the `net` disease), `docs/` the quickstart and demo, `scripts/` the Python analysis helpers, and `RESEARCH.md` the lab notebook. The dependencies are `serde`, `toml` and `miniz_oxide`.
