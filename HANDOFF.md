# Handoff: sustained Darwinian evolution beyond replicator takeover

**Status, 2026-12-23: the project is finished.** Experiments 0–13 are written up in RESEARCH.md. `cargo test --release` passes (27 unit + 10 determinism + 4 invade). Nothing is running and nothing is planned.
The engine has not changed since experiment 12.

### Final result (experiment 13)

- **Does the defence of experiment 12 repeat? Not by the rule: 3 of 8 new worlds** at epoch 36,000 (bar 7). By 50,000 it is there in 5; in the other 3 the residents are wiped out. In 24 runs (8 worlds, 3 futures each) the residents survive in 15,
  all with the copy loop moved inward at some point, and die out in 9, none with it moved.
- **Does the rival answer? Not shown: 3 of 8 worlds** (bar 6), 2 of 8 with the check against saturation. So no 70,000-epoch runs, and no arms race.
- **Found on the way**: rivals left alone turn into a half-length program packed twice into each cell (7 of 8 worlds). With residents alive they do not (0 of 24 runs). That form cannot invade residents (7 of 7).

### Open questions

1. Why does the doubled form win among its own kind and lose against residents? No trace was made.
2. World 0, future 101 (`runs/answer/R2/run_0000_101`): both kinds hold about 1,000 cells each for 19,000 epochs with the residents' loop near the edge. How?
3. Would a rival answer in more than 20,000 epochs, or if it started from the doubled form or from another design?
4. Is the moved loop the cause of survival in the new worlds? The hand-made test (`shield`) was only done in experiment 12's worlds.
5. World 1 of arm N has short bursts of cells that copy nothing (up to 750, about 100 epochs, `runs/answer/N1_fine` and `N1_more`). Debris, or something that lives off the copiers for a while?
6. The older ideas under "Highest-value next experiments" below were never run.

### Where the data is

`runs/` is not versioned; it is only on the machine that ran it (about 5 GB). Everything can be made again from `universes/` and `scripts/`.
- `runs/answer/`: experiment 13. `CRITERION.md` (with its log of changes), `worlds/`, arms `R/`, `N/`, `S/`, second and third futures `R2/`, `cross/`, `doubled/`, one `.log` per command of `scripts/answer.py`.
- `runs/net/`: experiment 12. `runs/method/`: 11. `runs/disease_same*`, `disease_random`, `disguise`: 10. `runs/long_death`: 7 to 9 and the start of 10 to 12.
- `runs/day4_clips` to `runs/day7_clips`: video clips.

Frozen binaries: `runs/bin/compute-2d86a87-de7cf946` (current, Experiments 12 and 13: adds `target = "net"`, the `net_*` columns and `net` in `profile`; also named in `runs/net/BIN`),
`compute-4ae681d-ec0704e1` (Experiment 11: adds `target = "method"`, `methods.csv`, the method columns and
whose pointer ran each step in `trace`), `-187124ce` (Experiment 10 sweeps), `-77a85e48` (Experiment 10 analysis: plus
`--view genotype` and the `core` column in `profile`), `compute-67af814-98f3e24a` (Experiment 6–9 sweeps), `-73235cb7` (Experiment 7
invasions). Never run long jobs from `target/release`.

### Experiment 12 in short

- `[disease] target = "net"`: two cells whose copies land the same way round (mirrored, forward, other) die. This closes Experiment 11's double-write hole. Writes by
  either pointer count: counting only the cell's own was a cheap label escape.
- **Outcome: thin survival, 4 of 4 runs.** About 1,530 live cells (55% of normal) for 20,000 epochs. No new way to copy, no loophole, no extinction.
- A way out exists: 40 hand-made forward copiers (`FORWARD["short"]` in `scripts/net_disease.py`) spread at once. The test program `FORWARDS` in `src/method.rs` does not.
- **With that rival in the world, and the disease on, the residents move their copy loop inward (median byte 20–25) in 4 of 4 runs; 12 runs without it stay at 2–10.** Packing the same instructions
  into the middle by hand helps only where the rival is, in 3 of 4 seeds (not seed 1), and not because it stops halting. Seed 2 lost its resistance again after the rival died out there (`resist`).
  Without the disease the rival wipes out 3 of 4 worlds. One defensive step, no counter-move seen. This part was not planned.
- After 20,000 epochs of disease the winners lose to those that never had it (A_d −2.0 to −3.6 with the disease off; copy fidelity is higher, 0.99–1.00). Arm C was not assayed, so the cause is open.
- Known hole, never used: programs that copy only next to a live partner (`known_hole` in `src/net.rs`).

### Experiment 11 in short

- `[disease] target = "method"`: two cells that *copy the same way* die. The method is measured by running each cell alone, never read from its code.
- **Outcome: a loophole, in 4 of 4 runs.** The first epoch kills 64–69% of occupied cells, then the world holds at about 1,540 live cells (55% of
  normal). Then programs start writing every byte twice (`[{..>]`), which the rule reads as another method. Same copying, one extra write (17% dearer in a hand-made copy; in 3 of 4 runs the evolved
  double-writing end also no longer stops after copying). First
  over 10% at epochs 30,200 / 40,400 / 30,800 / 31,500. The world then holds at about 2,045.
- Only one end of the program has the extra write and copies come out mirrored, so parent and child have different methods: 49% / 49%.
- After the escape A is like random death at rate 0.49 (arm C). One epoch of random death (D) leaves no trace. When the disease stops (B), plain copying is back to 98-99% in the 3 runs that had the escape.
- No extinction at any rate, no new way to copy, no parasites. Only immune, not better: plain copying wins again when the
  disease stops (A_d −1.9 to −3.4, mostly minority disadvantage as in Experiment 10).
- The loophole was found by a test before the screen and left in on purpose (the brief said not to patch the rule). It is pinned in `known_loopholes` in `src/method.rs`.
- `hijacks` is unreliable when programs write bytes twice: the rule counts writes.

### Experiment 10 in short

- `[disease]`: two identical programs that meet both die, from epoch 30,000. The top program then changes constantly (164–178
  times in 20,000 epochs, against 2–8) and holds about 2% of live cells. Killing the same number at random does not do this.
- It gives disguises, not better code: same `[{.>]` loop, same copy cost, no consistent advantage over random two-instruction
  disguises or over the plain pre-disease ancestor (ahead of the evolved winners in 3 of 4 runs). A_d with the disease off is
  −0.45 to −0.84, but that is minority disadvantage in the old near-monoculture, not evidence of worse code.
- When the disease stops, one program takes over again in 4 of 4 runs; in 3 it is the pre-disease dominant itself.
- The law penalises being common by design, so its diversity is not evidence of open-ended evolution. `top_gid` changes depend on
  the sampling interval when shares are this small; report reigns and shares with them.
- Shortcut for laws that start late: continuing a snapshot with the law added to its stored config gave the same hashes as the
  run from epoch 0 (arm A, 4 runs, 30,000–50,000). The engine does not offer this; a scratch script edited the file.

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
law `[disease]`; commands `invade`, `profile`, `run --fork`, `--view genotype`; scripts `disease.py`, `disguise.py`, `method_disease.py`, `net_disease.py`,
`answer.py`, `day4_clips.py`, `day5_clips.py`, `day6_clips.py`, `day7_clips.py`, `regimes.py`, `invasion.py` (A_d), `timeshift.sh`, `activity.py`.

### Highest-value next experiments (as of experiment 12)

1. *(Done: experiment 13.)* **Let the opponent evolve too** (the main gap). Labels fail as a moving target (Experiments 10 and 11), and closing the holes gives a standstill (Experiment 12), but a real
   rival produced a functional answer. Next: do the forward copiers ever answer the middle loop? `runs/net/H_on` runs 0 and 3 still hold both kinds at 50,000. Run them on, then do
   time-shift duels (rival of epoch X against resident of epoch Y) and repeat the hand-over with new seeds, since the defence was found and tested on the same four worlds.
   Other candidates, screened as in Exp 9a (3,000 epochs × 4 reps) before any long run:
   - copy errors tied to replication instead of background mutation (needs a per-collision seeded RNG in the machine);
   - grid + death + starvation with invasion assays on the grid (8c is more diverse: effective genotypes 36–175);
   - the lowest death rate that still holds H (0.05–0.1 were mixed in 3,000 epochs), so starvation stays the main
     cause of death and frugality keeps being selected against free space.
2. **Trace the frugal sweep** (`compute trace` on run 9 snapshot 500: `8009dc2e` vs `dfaef0ee` in pairs) to name the
   behaviour that saves energy in pairs but not solo.
3. **Extend Exp 7** (long_death reps 6–7 are done): same A_d pairs, plus a later window
   (presents 20k/40k) to check whether stasis gives A_d ≈ 0.
4. Write the 8a/8c final numbers (those runs have finished); consider a shuffled neutral baseline for `activity.py`.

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

- `RESEARCH.md`: the Synthesis, then experiments 9–13. The key results are the agency/heredity/contact trade-off of experiments 0–5 (background death with
  starvation later held all three), and the finding that starvation is the only law that made copying better (copy-then-halt
  programs 5–25× cheaper, the `{.>{.>` unrolled loop sweeping to ~80%).
- `README.md`: the laws, metrics, the `ecology`/`trace` commands, and determinism.

## Engine facts that matter for this work

- `cargo test --release`: 41 tests pass (27 unit + 10 determinism + 4 invade).
- `src/universe.rs`, `step()`:
  - pairs collide and run in parallel (the result does not depend on the thread count);
  - energy is per slot: pooled per collision, split in proportion to what each cell brought, starvation at 0, then uniform
    `regen` for every slot (empty slots included);
  - then mutate, decay and die, in that order;
  - the disease law runs first, between pairing and collisions, with its own hash-based coin.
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
