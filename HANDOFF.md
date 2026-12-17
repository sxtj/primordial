# Handoff: sustained Darwinian evolution beyond replicator takeover

Status, 2026-12-17 ~16:00. Experiments 6, 7, 8, 9a are written up in RESEARCH.md (results, failed hypotheses, instrument
lessons). Code is uncommitted in the working tree; `cargo test --release` passes (19 unit + 6 determinism + 3 invade).

### Still running (all deterministic; rerun the same command with the same frozen binary if lost)

| pid | what | output | state at ~16:30 |
|---|---|---|---|
| 21556 | `runs/bin/compute-67af814-98f3e24a sweep universes/long_grid.toml --threads 4` | `runs/long_grid/` | 34k–47k of 50k; all in L since ~600 |
| 21557 | `... sweep universes/long_grid_nostarve.toml --threads 1` | `runs/long_grid_nostarve/` | 26k |
| 30071 | `... sweep universes/long_death.toml --threads 6` | `runs/long_death/` | runs 0–5 done (50k); no-starve reps 6–7 at 16k |
| 30073 | `... sweep universes/long_death_grid.toml --threads 2` | `runs/long_death_grid/` | run 0 done, run 1 at 23k |

Stop all: `kill 21556 21557 30071 30073`. A sweep killed mid-run leaves no `final.bin` for unfinished runs; rerun the
same command to redo them (finished runs are rewritten identically).

Frozen binaries: `runs/bin/compute-67af814-98f3e24a` (all sweeps), `-fad11b7f` (first invade version),
`-73235cb7` (current: control arm records exact counts per rank). Never run long jobs from `target/release`.

### Results (details and numbers in RESEARCH.md)

1. **Two regimes = free space** (Exp 6). Fidelity into empty cells is ~0.6–1.0 in every state; H puts ~78% of copies into
   empty cells, L 1–8%. Regen 1024: 0/8 H; 2048: 2/8; 3072: 1/8 + intermediates; no starvation: 0/8. L is absorbing.
2. **Why H decays (Exp 6, forks)**: a frugal genotype sweeps (run 9: 33 → 2,424 cells in 100 epochs, mean steps
   4,030 → 2,950), nobody starves any more, free space vanishes. Fate fixed 8/8 forks at epoch 500; H run 8 stable
   8/8 forks at 2,500. A tragedy of the commons over free space.
3. **Patchy income failed** to hold H on a 128² grid (Exp 8a). **Background death 0.2 + starvation holds heredity**
   (fid 0.69–0.83 for 50k epochs; starvation still ~21% of deaths) and keeps selection for cheap copy-then-halt
   (Exp 8b/9a); death 0.01 fails.
4. **No replicated directional adaptation** (Exp 7). Time-shift asymmetry A_d(1000, 9000): +1.7 in starve run 0,
   −2.7, −2.9 and −2.6 in runs 1–3, −0.8 and −1.2 in the no-starve controls. Selection is positively frequency-dependent
   (home advantage), so one-directional past-vs-present tests mislead; use A_d.
5. **Evolution stalls**: one bout of streamlining (ops 17–24 → 14–16 by ~20k), then a near-monoculture in stasis;
   newly abundant genotypes per 10k fall 5–10× in 2 of 4 starve runs (confounded by low diversity; no neutral
   baseline yet). On the 128² grid starvation stops once dominants halt (8c ends as a neutral reaper).

Tools added: metrics `collisions`, `mean_depth`, `abundant.csv`, `genotypes.txt`; law `[energy] patch/contrast`;
commands `invade`, `profile`, `run --fork`; scripts `regimes.py`, `invasion.py` (A_d), `timeshift.sh`, `activity.py`.

### Highest-value next experiments

1. **Give selection a moving target** (the main gap: the only target is a cheap faithful self-copy, reached fast).
   Simplest candidates, screened as in Exp 9a (3,000 epochs × 4 reps) before any long run:
   - copy errors tied to replication instead of background mutation (needs a per-collision seeded RNG in the machine);
   - grid + death + starvation with invasion assays on the grid (8c is more diverse: effective genotypes 36–175);
   - the lowest death rate that still holds H (0.05–0.1 were mixed in 3,000 epochs), so starvation stays the main
     cause of death and frugality keeps being selected against free space.
2. **Trace the frugal sweep** (`compute trace` on run 9 snapshot 500: `8009dc2e` vs `dfaef0ee` in pairs) to name the
   behaviour that saves energy in pairs but not solo.
3. **Extend Exp 7** when long_death reps 6–7 finish: same A_d pairs, plus a later window
   (presents 20k/40k) to check whether stasis gives A_d ≈ 0.
4. Write the 8a/8c final numbers when those runs end; consider a shuffled neutral baseline for `activity.py`.

## Objective (from the user)

Our next objective is sustained Darwinian evolution beyond initial replicator takeover.

- Run long concurrent-schedule experiments (50,000+ epochs) with starvation, energy constraints, and larger spatial grids.
- Implement historical genotype invasion tests to measure evolutionary fitness over time.
- Investigate why energy-constrained populations fall into two distinct regimes.
- Experiment with spatially localized, exhaustible, replenishing energy.
- Track genotype diversity, lineage survival, replication efficiency, population dynamics, and functional complexity.
- Use replicated seeds and control experiments to distinguish genuine adaptation from randomness.

Preserve determinism. Do not hardcode desirable evolutionary behaviors. Prioritize discovering the simplest physical
laws capable of producing sustained evolution. Exercise independent research judgment, document failed hypotheses
and quantitative results (in `RESEARCH.md`), and keep this file current.

## Read first

- `RESEARCH.md`: experiments 0–5. The key results are the agency/heredity/contact trade-off (no law tested so far gives all
  three), and the finding that starvation is the only law that produced directional adaptation (copy-then-halt
  programs 5–25× cheaper, the `{.>{.>` unrolled loop sweeping to ~80%).
- `README.md`: the laws, metrics, the `ecology`/`trace` commands, and determinism.

## Engine facts that matter for this work

- `cargo test --release`: 28 tests pass (19 unit + 6 determinism + 3 invade).
- `src/universe.rs`, `step()`:
  - pairs collide and run in parallel (the result does not depend on the thread count);
  - energy is per slot: pooled per collision, split in proportion to what each cell brought, starvation at 0, then uniform
    `regen` for every slot (empty slots included);
  - then mutate, decay and die, in that order.
  - The dynamic state is memory + energy + rng, and that is all `hash()` covers. Lineage/depth are observation only.
- `Universe::fork(salt)` (`rng = Rng::new(mix(rng.0 ^ mix(salt)))`) gives alternative futures; `compute run snap --fork S`.
- **Lineage gotcha:** after takeover every live cell belongs to one founder lineage forever, because every detected flow,
  hybrids included, passes the lineage on. So founder lineage is useless for lineage survival after takeover. Use
  genotype persistence (Bedau–Packard activity), depth, and invasion-marker lineages instead.
- Lineage counting in `metrics::measure` sorts lineage ids, so marker ids ≥ `cells` (invasion `MARK`) are safe.
- `ecology::solo`/`payoff` use one typical energy budget. Pairwise duels did **not** predict spread (r ≈ 0, exp. 3),
  which is why invasion tests are needed.
- Speed (from `runs/evo_energy/summary.csv`): a concurrent energy run of 4096 cells × 10k epochs takes 320–700 s on one
  thread (more at higher regen). Estimates:
  - measured: well-mixed 4096, death 0.2, 50k epochs ≈ 1–4 h per thread depending on load; 128² grid runs 3–8 h;
  - the machine has 11 cores (M3 Pro, 18 GB).

  Tried and reverted: replacing `% n` in `HeadMachine::partner_in` with a conditional subtract (bit-identical, no gain).

## Bar for claiming adaptation (unchanged)

The pattern must hold across replicate seeds and against controls:
- invasion fitness of past genotypes < 0 relative to the neutral marker;
- a trend in copy cost or essential instructions that is absent in controls;
- sweeps of new genotypes with persistence above a neutral (shuffled) baseline.

Report effect sizes with their spread over replicates, and keep negative results.
