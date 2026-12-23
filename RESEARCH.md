# Research log: from abiogenesis toward open-ended evolution

The README covers how replicators arise from random BFF soups. This log covers what happens
after a replicator takes over, why evolution then stalls, and which minimal physical laws change
that. Each entry records the hypothesis, the config, the exact command, the result, and what
failed. Everything replays bit for bit from the configs in `universes/`. `runs/` is not versioned. Paths
such as `runs/evo_concurrent/run_0000/config.toml` are written by running that sweep, and each
one replays its run exactly. All experiments together take roughly 10–15 CPU-hours on an M3 Pro (11 cores); the concurrent schedule is the slow part, since its collisions mostly run the whole budget.

## Tools added for this work

All of these are observation only. None of them feeds back into the dynamics, and histories
under the existing laws still reproduce the earlier state hashes (checked: `bff_grid.toml`,
epoch 300, `78acc97513f9bcc1`).

**Laws**
- `death_rate`: each cell dies with this probability per epoch. Its bytes are reclaimed as zeros,
  which are free substrate, and its lineage restarts. The slot keeps its energy. This is the
  whole-cell death law the README's zero-copy section said was missing.
- `[machine] schedule = "concurrent"`: covered under experiment 2.
- `[disease]`: two identical programs that meet both die. Experiment 10. With `target = "method"`, two programs that
  copy the same way. Experiment 11. With `target = "net"`, two programs whose copies come out the same way round. Experiments 12 and 13.
- `[energy] starve = true`: a cell left with no energy after the collisions dies, and its bytes
  are reclaimed. Experiment 4.
- The `zero` primitive (`tape[h0] = 0`) was already in the engine. Experiment 5 encodes it as `_`.

**Metrics** (new columns in `metrics.csv`)
- `live`: cells that carry code. A cell counts if it has at least 3 informative windows (the
  detector's definition of code) or an instruction count 4 standard deviations above a random
  cell's (≥ 9 of 64 bytes in BFF). The second rule is needed because sparse replicators such as
  `[ {  .> ] >. { [ ,` with wide gaps have no informative windows at all, so the detector cannot
  see them. All genotype and species statistics count live cells only, which keeps debris from
  inflating diversity.
- **Genotype**: the cell's program, meaning its instruction sequence with data removed, read in
  whichever orientation sorts first. Shifted, respaced and mirrored copies are one genotype.
  (An earlier, position-sensitive definition counted every one-byte shift as a new genotype and
  inflated diversity about tenfold. Only experiment 1 used it.)
  - `genotypes`: the number of genotypes.
  - `eff_genotypes`: exp of the Shannon diversity.
  - `top_genotype`: the count of the most common genotype.
  - `top_gid`: its identity. When it changes, a new genotype has swept to dominance.
  - `top_ops`: the instruction count of the most common genotype.
- **Species**: abundant genotypes (at least cells/1024, minimum 3) are linked when they share at
  least half of the instruction 4-mers of the smaller one. Shifts, reversals and respacings
  therefore stay in the same species. Species are the single-linkage clusters; columns
  `species` and `eff_species`.
- **Novelty**: `novel` counts genotypes that became abundant for the first time since the last
  row, and `established` counts all genotypes ever abundant. This follows Bedau and Packard's
  evolutionary activity: innovations that took hold.
- `faithful`: copies after which the target holds the source's program (same instruction
  sequence, forwards or reversed). `faithful / copies` is **copy fidelity**: whether winning a
  collision actually makes more of the winner. `copies_occupied` and `faithful_occupied` repeat
  this for copies into cells that already held something, which separates heredity under
  contact from copies into empty cells.
- `hijacks`: copies written by the target's own instructions, meaning the partner's code was
  copied into the cell by the cell's own copier. This is the parasitism signal. `exchanges`
  counts collisions where code was copied both ways.
- **Attribution change**: a copy is self-made when the source made at least as many copy-writes
  into the target as the target made into itself. Under the sequential schedule a write belongs
  to the half its instruction sits in; under the concurrent schedule, to the cell whose pointer
  executed it. Before, the rule was which half spent more energy. On identical sequential
  histories both rules give the same self-copies, hijacks, life epoch and peak depth
  (`evo_baseline` run 0 against `evo_sequential` run 0). The old rule breaks down once both
  halves run code.

**Commands**
- `compute ecology snap.bin [--top K] [--vs past.bin]` replays collisions in isolation between
  the K most common genotypes. For each genotype it reports:
  - whether it can copy itself into an empty partner (`solo`);
  - a payoff matrix: cells held after a collision minus before, averaged over both orders;
  - dominance cycles (rock-paper-scissors triads);
  - parasites: genotypes that cannot replicate alone but gain against a replicator.

  `--vs` pits one snapshot's genotypes against another's, under this snapshot's laws. This is a
  time-shift assay: if the present beats the past, there is an arms race or adaptive progress.
- `scripts/evo_report.py runs/<sweep>...` averages the ecology columns over the late half of each
  run and groups replicates.

## Experiment 0: what replication looks like after takeover (sequential BFF)

The setup is 4096 random 64-byte cells seeded with 8 palindromes (paper Fig. 4) and 8 copies of
the replicator that emerged in emergence run 0, at the paper's mutation rate 0.00024
(`universes/evo_baseline.toml`, sweep section removed).

```
compute run base1.toml --epochs 1200 --set output.events_every=100
```

**Every one of the 1,840–1,930 copies per epoch goes into the second cell of the collision. None
goes into the first** (epochs 100–1200, counted with `scripts/first_mover.py`). Pair order is
random, so this is not a positional bias in who wins. It shows that **the second cell's code
never acts**. The first cell's copy loop runs, overwrites its partner, and the instruction
pointer then runs into the partner's half, which now holds the first cell's code. A victim has
no way to resist.

The interaction assay agrees (`compute ecology` on a snapshot at epoch 1199, 12 most common
genotypes, 83% of live cells). Each replicates alone in exactly 0.5 of orders, only when it
runs first. Every pair scores `.`: each takes both cells when first and loses its cell when
second. The result: **no dominance relation between any two genotypes.**

**Hypothesis H1 (why dominant replicators converge).** Under the sequential schedule, the
outcome of every replicator-replicator collision is decided by the coin flip of order, not by
the genomes. Every competent replicator therefore has the same fitness, the population drifts
neutrally around whichever replicator took over first, and no pressure acts toward defence,
efficiency or anything else. Resistance cannot evolve, because the resisting code never runs.

A second observation is the hijacks. About 6% of copies (121 of 1,840 at epoch 1200) were
written by the target. Tracing them (`compute trace`) shows the pattern: the first cell's code
falls through within 64 steps, and the second cell, a replicator, then runs its copy loop with
both heads still at 0. That copies **the partner into itself**. So a replicator in second place
can overwrite itself with its partner.

## Experiment 1: baseline vs a Tierra-like reaper (sequential)

- **H**: overwriting is free under `copy_into = "any"`, so the race is only about copy speed. If
  copies may only land on free memory (`copy_into = "zero"`) and free memory comes only from
  death, replicators must compete for a limited, regenerating resource (space), as in Tierra.
- **Configs**: `universes/evo_baseline.toml` (well-mixed and grid, 3 replicates each) and
  `universes/evo_reaper.toml` (death 0.002 and 0.01, 2 replicates each), 10,000 epochs.
- **Commands**: `compute sweep universes/evo_baseline.toml`, `compute sweep universes/evo_reaper.toml`.
- These first runs used the energy-share attribution and the first definitions of `live`,
  genotype (position-sensitive) and species (window overlap), all since replaced. The
  factorial in experiment 2 repeats both conditions with the final metrics, so the numbers below
  are qualitative.

**Results**
- **Baseline** (late half of each run):
  - 60–100 effective genotypes, with the top genotype holding 8–15% of cells;
  - 4–9 effective species;
  - 0.28 self-copies per cell per epoch, nearly all of them onto kin.

  One well-mixed run (rep 2) instead settled on a sparse mirror pair:
  `[ { .> ] >. { [ ,` (159 cells) and its exact reverse (158 cells). Each copies itself
  reversed, so the two forms alternate generations. The detector is blind to it, because its
  instructions are too far apart for any informative window. That is why the sparse-program rule
  was added to `live`.
- **Reaper** (death 0.01, copy into zeros):
  - At the end of well-mixed rep 0, 3,790 of 4,096 cells belong to **one lineage**, with a
    self-replication chain 165 generations deep.
  - (Superseded: the next two figures used the first genotype and species definitions;
    experiment 2 has the corrected numbers.) Within that lineage there are 450–1,900 effective
    genotypes (top genotype 1–3%) and 25–57
    effective species, against 4–9 in the baseline.
  - Self-copies run at about 40 per epoch, which matches the roughly 40 deaths per epoch. Births
    are limited by free space, not by replicator competence. This is Tierra's steady state, and
    it is why "self-copies per cell" is not a health measure across laws.
  - Many dominant programs are visibly derived from the seed: `[{.>] … ,> {[-`.
- **Caveat on the reaper's diversity.** A reaper cell lives about 100 epochs, against about 2
  between overwrites in the baseline. Each generation therefore accumulates about 1.5 mutations
  (64 bytes × 0.00024 × 100). Copies into zeros also merge with whatever debris already sits in
  the slot. Part of the diversity is simply a higher mutation load per generation, not
  ecological diversification. Distinguishing the two needs the interaction assay (experiment 3).

## Experiment 2: the concurrent schedule, and the full law factorial

- **H2**: if both cells of a collision run their own code, the second cell can resist. Outcomes
  would then depend on both genomes, which opens the door to dominance, defence, parasitism and
  arms races. Hypothesis H1 predicts that this, and not death or scarcity, is what breaks the
  neutrality.
- **Law**: `[machine] schedule = "concurrent"`. Each cell gets its own pointer and heads, which
  start at its own first byte. Each sees the joint tape as a ring beginning at its own cell, so
  the second cell's view is the first cell's rotated, and the two take one instruction each in
  turn from the shared budget. Under `sequential` (BFF) there is one pointer, started at the
  first cell. Nothing else changes. Same instruction set, and sequential histories are
  bit-identical to before.
- **Configs**: `universes/evo_concurrent.toml` and `universes/evo_sequential.toml`. Each crosses
  death 0 and 0.01, copy into any and zero, and well-mixed and grid space, 2 replicates each,
  10,000 epochs, the same seeds as experiment 1. `evo_sequential` reproduces `evo_baseline` run 0
  exactly (state hash `df4ce9faa41c2a67` at epoch 10,000).
- **Commands**:
  - `compute sweep universes/evo_concurrent.toml`
  - `compute sweep universes/evo_sequential.toml`
  - `scripts/evo_report.py runs/evo_sequential runs/evo_concurrent`

Late-half means, 2 replicates per row:

| schedule | death | copy into | space | live | eff. genotypes | top genotype | eff. species | self-copies/cell/epoch | copy fidelity |
|---|---|---|---|---|---|---|---|---|---|
| sequential | 0 | any | well-mixed | 1.00 | 21 | 29% | 1.0 | 0.42 | 0.95 |
| sequential | 0 | any | grid | 1.00 | 34 | 20% | 1.0 | 0.27 | 0.94 |
| sequential | 0.01 | any | well-mixed | 0.97 | 12 | 31% | 1.0 | 0.26 | 0.98 |
| sequential | 0.01 | any | grid | 0.95 | 6 | 47% | 1.0 | 0.15 | 0.97 |
| sequential | 0.01 | zero | well-mixed | 0.90 | 164 | 17% | 1.0 | 0.008 | 0.91 |
| sequential | 0.01 | zero | grid | 0.90 | 171 | 16% | 1.0 | 0.007 | 0.94 |
| concurrent | 0 | any | well-mixed | 1.00 | 647 | 5% | 1.0 | 0.48 | **0.09** |
| concurrent | 0 | any | grid | 1.00 | 546 | 7% | 1.0 | 0.34 | **0.13** |
| concurrent | 0.01 | any | well-mixed | 0.99 | 1063 | 2% | 1.0 | 0.48 | **0.05** |
| concurrent | 0.01 | any | grid | 0.99 | 679 | 5% | 1.0 | 0.32 | **0.15** |
| concurrent | 0.01 | zero | well-mixed | 0.91 | 150 | 18% | 1.0 | 0.006 | 0.98 |
| concurrent | 0.01 | zero | grid | 0.90 | 114 | 23% | 1.0 | 0.006 | 0.98 |
| either | 0 | zero | either | 0.01 | – | – | 0 | 0 | – |

**Results**
- **Every condition ends as one species.**
  - At epoch 0 the metric counts the two seeded species (the palindrome and the replicator from
    emergence run 0) as 2. Within about 100 epochs one remains.
  - Across the 40 runs of experiments 2, 4 and 5, minor species sometimes split off: up to 8 are
    counted at once. None becomes common. The effective number of species after epoch 1,000
    averages 1.01 and never exceeds 1.92.
  - The 25–85 "species" in experiment 1 came from the first, position-sensitive definition,
    which split respacings of one program.
- **Zero-only copying without death is sterile under both schedules**, as the README found. With
  death it supports a stable population of about 90% live cells, with 5–8 times the program
  diversity of sequential BFF (effective genotypes 114–171 against 21–34). Births are limited
  by free space: self-copies match deaths, as in Tierra.
- **Death alone (copy into any) lowers diversity.** Reclaimed cells are refilled by the most
  common genotype (top genotype 31–47% against 20–29%).
- **The concurrent schedule with copies into any byte destroys heredity.** Copy fidelity is
  0.05–0.15 against 0.94–0.98 everywhere else, and the effective genotype count is 550–1,060.
  Experiment 3 shows why.

## Experiment 3: interaction assays, time shift and heredity

**Setup.** One replicate from each of four conditions was replayed with snapshots every 2,000
epochs; each replay reproduces its sweep run's final state hash. `compute ecology` was run on
the 40 most common genotypes at epoch 6,000. Each snapshot was also continued for 300 epochs on
the final instruments to measure copy fidelity.

```
compute run runs/evo_baseline/run_0000/config.toml   --set output.snapshot_every=2000 --out runs/exp3/seq_plain
compute run runs/evo_reaper/run_0004/config.toml     --set output.snapshot_every=2000 --out runs/exp3/seq_reaper
compute run runs/evo_concurrent/run_0000/config.toml --set output.snapshot_every=2000 --out runs/exp3/conc_plain
compute run runs/evo_concurrent/run_0012/config.toml --set output.snapshot_every=2000 --out runs/exp3/conc_reaper
compute run runs/exp3/<name>/snap_0006000.bin --epochs 6300 --out runs/exp3/fid_<name>
compute ecology runs/exp3/<name>/snap_0006000.bin --top 40
compute ecology runs/exp3/<name>/snap_0006000.bin --vs runs/exp3/<name>/snap_0002000.bin --top 40
compute ecology runs/exp3/<name>/snap_0008000.bin --top 300   # then scripts/spread_check.py
```

| condition | top 40 cover | replicates alone | pairs: took both / held / lost own | ordered triads, cyclic | copy fidelity |
|---|---|---|---|---|---|
| sequential, plain | 96% of live | 0.45 | 5% / 86% / 10% | 145, 0 | 0.95 |
| sequential, reaper | 58% | 0.45 | 0 / 100% / 0 | 0 | 0.91 |
| concurrent, plain | 25% | 0.82 | 14% / 0% / 86% | 326, 3 | **0.065** |
| concurrent, reaper | 60% | 0.93 | 0 / 100% / 0 | 0 | 0.95 |

(The diagonal, a genotype against itself, is included in the pair shares.)

**Results**
- **Sequential BFF: outcomes are set by order, not genome.** A replicator copies itself only
  when it runs first (`solo` near 0.5), and 86% of pairs end with each holding its own cell on
  average. The decided pairs are hierarchical (0 cycles), and the time shift shows no change
  between epochs 2,000, 6,000 and 10,000: every payoff is within ±0.015.
- **Concurrent schedule with copies into any byte: interaction without heredity.**
  - A replicator now copies itself from either side, and outcomes depend on both genomes.
  - But in 86% of pairings both partners lose their own program. Each pointer writes into the
    other's cell while reading its own cell, which is being overwritten, so most products are
    hybrids. Copy fidelity is 6.5%, against 95% under the sequential schedule.
  - The time shift is −0.89 in both directions, and −0.6 to −0.7 within an epoch. That is
    mutual destruction with no temporal trend.
- **The reaper, under either schedule: heredity without interaction.** Copies land only on
  zeros, so two live cells cannot write into each other. Every pair holds its own, and selection
  acts only on claiming reclaimed space.
- **Failure, kept on record.** A first version of the assay counted a half as x's when it shared
  most of x's instruction 4-mers. With that version the concurrent population at epoch 6,000
  appeared to lose to its ancestors (−0.58 against +0.34), and payoff anti-correlated with
  spread (r = −0.44). Both were artifacts: hybrids were credited to whichever parent they
  resembled. Counting only exact programs removed both effects, so the time shift should not be
  read as adaptation or decline.
- **Validity check: assay payoff does not predict spread.** Mean payoff at epoch 6,000 against
  log growth of each of the top 40 genotypes by epoch 8,000 gives r = −0.02 (concurrent) and
  r = −0.21 (sequential), using `scripts/spread_check.py`. Pairwise duels in isolation are a poor
  proxy for fitness in these soups. What a cell meets is mostly debris and hybrids, not the other
  top genotypes. So these assays describe how genotypes interact, not how fit they are.

**Finding (the trade-off behind convergence).** An arms race needs three ingredients:
- **agency** for both partners, which needs the concurrent schedule;
- **heredity**, meaning copies are not overwritten while they are being made;
- **contact**, meaning live cells can affect each other (copies into any byte).

No combination of the laws tested so far gives all three:
- sequential BFF has heredity and contact but no agency;
- the concurrent soup has agency and contact but no heredity;
- the reaper has heredity, and agency under the concurrent schedule, but no contact.

## Experiment 4: energy-dependent survival (starvation)

- **H4**: if cells starve when they run out of energy, a replicator that spins until the budget
  runs out kills itself and its offspring. Starvation should then:
  - select for efficient code;
  - create turnover (free space) while copies into any byte still allow contact;
  - possibly supply heredity, agency and contact at once under the concurrent schedule.
- **Config**: `universes/evo_energy.toml`. Capacity 16,384, regen 1,024, 2,048 or 3,072 per
  cell per epoch, `starve = true`, max_steps 8,192, sequential and concurrent, 2 replicates each,
  well-mixed, same seeds. A well-mixed pair gains 2 × regen per epoch, and a spinning replicator
  spends about 8,192 per collision, so 4,096 is break-even.
- **Command**: `compute sweep universes/evo_energy.toml`. Replays:
  - `universes/evo_energy_replay.toml` (run 6, snapshots every 2,000, same final hash
    `d0876ef6a7883587`);
  - `compute run runs/evo_energy/run_0010/config.toml --set output.snapshot_every=1000 --out runs/exp4/conc_3072`.

Late-half values per run:

| regen | schedule | rep | live | starvations/epoch | mean steps | copy fidelity | eff. genotypes | top genotype instructions |
|---|---|---|---|---|---|---|---|---|
| 1024 | sequential | 0 | 0.99 | 25 | 1066 | 0.81 | 7 | 13 |
| 1024 | sequential | 1 | 0.61 | 201 | 1819 | 0.86 | 141 | 18 |
| 1024 | concurrent | 0 | 0.99 | 47 | 1459 | 0.06 | 1669 | 19 |
| 1024 | concurrent | 1 | 0.99 | 22 | 1231 | 0.18 | 121 | 16 |
| 2048 | sequential | 0 | 0.99 | 28 | 2552 | 0.83 | 14 | 14 |
| 2048 | sequential | 1 | 0.80 | 227 | 3714 | 0.91 | 82 | 12 |
| 2048 | concurrent | 0 | **0.71** | **849** | 4110 | **0.83** | 28 | 19 |
| 2048 | concurrent | 1 | 1.00 | 8 | 2276 | 0.04 | 1513 | 18 |
| 3072 | sequential | 0 | 0.98 | 48 | 5280 | 0.79 | 12 | 13 |
| 3072 | sequential | 1 | 0.99 | 25 | 5005 | 0.53 | 14 | 13 |
| 3072 | concurrent | 0 | 0.92 | 283 | 6087 | 0.24 | 1912 | 26 |
| 3072 | concurrent | 1 | 0.91 | 322 | 6119 | 0.37 | 531 | 24 |

For comparison, without energy the top genotype has 10–12 instructions and the mean step count
is 7,300–8,200.

**Results**
- **Starvation splits runs between two states.** This is tentative, with 2 replicates per
  condition.
  - A **high-turnover** state: hundreds of starvations per epoch, 60–80% live, and overall copy
    fidelity 0.8–0.9 even under the concurrent schedule.
  - A **low-turnover** state: few starvations, everything live, and under the concurrent
    schedule fidelity collapses (0.04–0.18) as in experiment 3.
  - Replicates with the same law land in different states, so the outcome depends on history.
- **The high-turnover state alternates its ingredients rather than combining them.** In
  concurrent regen 2,048 (run 6, continued 300 epochs from epoch 6,000 with fidelity split by
  target):
  - 79% of copies land in cells that were empty (starved), with fidelity 0.83;
  - copies into occupied cells, where contact happens, have fidelity 0.29. That is better than
    the 0.06 of the energy-free concurrent soup, but most of those copies are still hybrids.

  Heredity there comes mostly from the reaper-like refilling of starved cells. Even here the
  trade-off of experiment 3 mostly holds.
- **Dominant programs get bigger**: 12–26 instructions in every energy condition, against 10–12
  without energy. This may be partly scattered junk instructions: the top genotypes of run 6
  carry stray `+` and `,`.
- **Convergent innovation: an unrolled copy loop.** Both concurrent regen-3,072 replicates,
  independently, evolved programs built around `[{.>{.>]` and `]>.{>.{[`. The copy loop body
  `{.>` is doubled, so each pass copies 2 bytes per bracket test instead of 1. That is a known
  efficiency transformation (loop unrolling) arising under an energy constraint. In the
  energy-free snapshots of experiment 3 (epochs 2,000–10,000, four conditions) it never exceeds
  0.6% of live cells.
  - Example (run 10, epoch 10,000):
    `  [{.>{.>]]]     ]    +   {{{{{{{{{{   ]{  +]]]        ]>.{>.{[ `
  - **It swept.** In the run 10 replay, the share of live cells whose program contains `{.>{.>`
    (or its reverse) was measured with `scripts/motif.py "{.>{.>" runs/exp4/conc_3072/snap_*.bin`:

    | epoch | 1,000 | 2,000 | 3,000 | 4,000 | 5,000 | 6,000 | 7,000 | 8,000 | 9,000 | 10,000 |
    |---|---|---|---|---|---|---|---|---|---|---|
    | share with the motif | 15% | 0.7% | 0.7% | 57% | 80% | 75% | 80% | 86% | 79% | 76% |

    It arose by epoch 1,000, nearly disappeared, then swept between epochs 3,000 and 5,000 and
    has held about 80% since.
- **Adaptation measured directly: evolved programs copy themselves for a fraction of the
  energy, then stop.** Each program was copied into an empty cell with `compute trace` (energy spent until
  the collision ends):
  - The seeded palindrome spins until the budget runs out: 8,192 steps, rewriting the copy
    1,024 times.
  - The seeded emergent replicator also stops after one copy (about 68 writes), but takes 1,744
    steps.
  - At epoch 5,000 of run 10, every program tested makes a complete 64-byte copy and then
    halts on an unmatched bracket:
    - those with the unrolled loop (cells 3, 5, 6, 8) in 324–342 steps;
    - those without it (cells 2, 7, 14, 28, 30, 35) in 344–450 steps.
  - That is 5 times cheaper than the cheaper ancestor and 25 times cheaper than the palindrome.
    The unrolled loop may save about 7% more, but that rests on 4 cells against 6 with nearly
    overlapping ranges.
  - **Control without energy.** The 8 most common genotypes of the energy-free concurrent reaper
    and sequential reaper (epoch 10,000, each against an empty cell) all write the 64-byte copy
    and then keep running until the 8,192-step budget is spent (one sequential exception
    stops after 3,149 steps having copied 2 bytes). Stopping cheaply after one copy evolved
    only under starvation.
  - **Scope.** These costs are against empty partners. Run 10 still averages about 6,100 steps
    per collision, because most partners are live and collisions with them run longer.
- **Assays of run 6 (epoch 6,000), weak evidence only.**
  - Among the 20 most common genotypes, 29 triads are fully ordered and 5 of them are cyclic
    (17%).
  - Five abundant genotypes cannot copy their own program into an empty cell. The assay flagged
    them as candidate parasites. Tracing them (`compute trace` on cells 8 and 1, and cell 8
    against an empty cell) shows they are **mirror forms**: the offspring is the reversed cell
    plus a few debris instructions. That is a two-phase life cycle, like the mirror pair in
    experiment 1, not parasitism.
  - Time shifts between epochs 2,000 and 10,000 show no consistent trend. At most intervals
    now→past and past→now differ by at most 0.13. At epoch 4,000 against 2,000 the past wins
    (+0.72 against +0.29).
  - No arms race was detected over 10,000 epochs.
- **Caveat.** Lower mean steps alone do not show that cheaper copying evolved, because the
  budget is capped by energy income. The evidence is the per-program trace and its control
  above.

## Experiment 5: predation primitive

- **H5**: under the concurrent reaper, heredity and agency exist but contact does not. Adding
  the existing `zero` primitive (byte `_`, `tape[h0] = 0`) lets a cell clear a live partner and
  then copy itself into the freed zeros. That would restore contact in two separable acts,
  attack and copy, so predators and defences could evolve.
- **Config**: `universes/evo_predation.toml`. Concurrent schedule, copy into zeros, death 0.003
  and 0.01, 2 replicates, same seeds.
- **Command**: `compute sweep universes/evo_predation.toml`.
- **Result: negative.**
  - The populations behave like the concurrent reaper: 70–85% live, copy fidelity 0.91–0.98,
    one species.
  - `_` appears only sporadically. One lineage in death-0.003 rep 0 carries a deep program with
    `_` next to its back loop (`_]  >.{[`, 39 cells, 52 generations deep), but no lineage
    spread by clearing others.
  - Clearing a whole 64-byte partner takes a loop of the form `[_>]`. Mutation must assemble it
    and then pair it with a copy loop that targets the cleared bytes. In 10,000 epochs at this
    mutation rate it did not happen.

## Experiment 6: the two regimes of starving concurrent populations

- **H6**: the high-turnover state H holds while the population spends its whole income. Starvation then frees slots,
  and copies into empty slots are faithful. Once programs spend less than their income nobody starves, every copy lands
  on an occupied cell, copies become hybrids and fidelity collapses: the low-turnover state L. L is absorbing.
- **Config**: `universes/regimes.toml` (the `evo_energy` base: well-mixed 4,096 cells, concurrent, capacity 16,384,
  starvation, 5,000 epochs) with regen 1,024 / 2,048 / 3,072 × 8 replicates, and `universes/regimes_nostarve.toml`
  (regen 2,048, no starvation, 8 replicates).
- **Commands**: `compute sweep universes/regimes.toml`, `compute sweep universes/regimes_nostarve.toml`,
  `scripts/regimes.py runs/regimes runs/regimes_nostarve`.
- **Classifier** (`scripts/regimes.py`, last 1,000 epochs): starvation deaths per 1,000 cells, fidelity into empty
  (`fid_e`) and occupied (`fid_o`) cells, the share of copies that land in empty cells, and spend = energy spent /
  energy income (mean steps × collisions / (regen × cells); the collision factor matters on grids).

| condition | runs in H (empty share > 0.5, fidelity > 0.65) | H runs: starv./1000, fidelity, empty share, spend | L runs: starv./1000, fidelity, empty share, spend |
|---|---|---|---|
| regen 1,024 | 0 / 8 | – | 3–14, 0.04–0.37, 0.01–0.07, 0.55–0.73 |
| regen 2,048 | 2 / 8 (reps 0 and 3) | 199–205, 0.84–0.91, 0.78, 0.99–1.00 | 2–15, 0.02–0.13, 0.01–0.08, 0.55–0.73 |
| regen 3,072 | 1 / 8 (rep 1); 3 intermediate; 1 extinct (rep 7) | 93, 0.69, 0.56, 1.00 | 12–118, 0.13–0.47, 0.06–0.29, 0.83–1.00 |
| regen 2,048, no starvation | 0 / 8 | – | 0, 0.08–0.09, 0.00, 1.00 |

**Results**
- **Fidelity into empty cells is high in every state** (0.56–1.00). What separates H from L is where copies land:
  78% of copies go into empty cells in H, 1–8% in L. Overall fidelity is the empty share times `fid_e` plus the rest
  times `fid_o` (0.01–0.6). So heredity under the concurrent schedule is a free-space problem.
- **Bimodal at regen ≤ 2,048**: starvation deaths are either above ~200 per 1,000 cells per epoch or below 16. Nothing
  sits between. At regen 3,072 the gap fills in (deaths 12–118, fidelity 0.13–0.69): the intermediate state D of
  `runs/exp4/conc_3072` (old run 10), where the `{.>{.>` sweep happened.
- **Spend separates the states on well-mixed space** (H 0.99–1.00, L 0.55–0.73). At regen 3,072 the L-like runs still
  spend 0.83–0.88, so spend is not sufficient on its own.
- **Switches**: every L run at regen ≤ 2,048 had left H by epoch 400–800 (one at 1,800); at 3,072 at 600, 3,200 and
  3,600. No run switched L → H in 5,000 epochs (32 runs), nor in the old 10,000-epoch runs, nor so far in the 50k-epoch grid
  runs (experiment 8a). L is absorbing under the concurrent schedule.
- **Without starvation there is no H at all** (0/8, fidelity 0.08–0.09, zero free space).
- **Commitment (forks).** `compute run snap.bin --fork S` reseeds a snapshot's dynamics (`runs/forks/run.sh`):
  - H run 8 forked at epoch 2,500 (8 salts, to 5,000): 8 / 8 stay H (fidelity 0.82–0.96, starvation 191–208 / 1000).
  - run 9 forked at epoch 500, while it was still H (754 starvations per epoch): 8 / 8 fall into L by 2,000
    (fidelity 0.10–0.12, starvation 5–7 / 1000). The original switched between 500 and 600.
- **The switch is a selective sweep, not drift.** In run 9 the genotype `{[{.>] ]   <  …  <   ] ]>.{[{` (`8009dc2e`)
  went from 33 cells at epoch 500 to 2,424 at 600 (`abundant.csv`), replacing the H dominant `{[{.>]-] … ]-]>.{[{`.
  Mean steps per collision fell from 4,030 to 2,950 as it spread and starvation fell from 754 to 76 per epoch. Its fate
  was fixed in all 8 forks.
- **H6, revised (supported):** H is undermined by its own selection. In H, starvation removes the cells that spend most,
  so a genotype that spends less per collision outlives its rivals and sweeps. Once it dominates, nobody starves, free
  space disappears, copies land on occupied cells and heredity collapses: a tragedy of the commons over free space.
  The saving is in how the sweeper behaves in pairs, not alone: `compute profile` gives the sweeper `8009dc2e` a solo
  copy cost of 616 steps (epoch 1,000) against 570 for the genotype it replaced (epoch 500), yet mean steps per
  collision fell by ~1,080 as it spread. Tracing the pair behaviour with `compute trace` is still open.
  Prediction: any law that supplies free space independently of spending should hold heredity while keeping selection on
  cost. Experiment 9a tests that.

## Experiment 7: invasion time shift (is there directional adaptation?)

- **Tool**: `compute invade present.bin --from source.bin --top 3 --copies C --reps R --epochs E` (`src/invade.rs`).
  Each rep forks the present (`fork(salt)`), picks C random live cells, and in the invader arm overwrites them with one
  of the source's top genotypes; the paired control arm only marks the same cells. Marked lineage is followed by the
  engine's flow detector. `w = ln((m_inv+0.5)/(C+0.5)) − ln((m_ctl+0.5)/(C+0.5))`. Drivers: `scripts/timeshift.sh`,
  analysis `scripts/invasion.py`.
- **H7**: under a law with heredity and selection, later genotypes beat earlier ones: w(past → present) < 0 and
  w(future → past) > 0, absent in controls.

**Instrument lessons (kept so they are not repeated)**
- **40 copies (1%) over 100–300 epochs is noise.** Lineage survival is a coin flip (4–13 of 16 reps); se 0.6–1.4
  (`runs/invade_exp4`, `runs/invade_r8`, stopped). 400 copies (10%) read at t = 20–50 epochs gives se 0.05–0.15
  between forks.
- **Forks of one snapshot pair are pseudo-replicates.** Between-fork se is tiny while between-run results change sign;
  the unit of replication is the run.
- **Exact-copy counts do not measure fitness.** In state D (`conc_3072`) every invader's exact copies are gone within
  25–50 epochs (hybridized). Against residents the count is dominated by how many residents already hold the program;
  `scripts/invasion.py` now reports only the excess over the paired control, and lineage w is the measure used below.
- **Home advantage.** Any foreign genotype at 10% does worse than the residents' own (e.g. future genotypes into
  present 3,000 of `long_death` run 0: −0.2 to −0.8). Kin collisions copy faithfully while foreign ones hybridize, so
  selection here is positively frequency-dependent. One-directional "past < present" therefore proves nothing; the
  test is the asymmetry `A_d(a,b) = [w(b→a) − w(a→a)] − [w(a→b) − w(b→b)]` for epochs a < b, which cancels a
  symmetric home advantage and each population's invasibility. A_d > 0: later genotypes are better.

**Results** (`long_death`, experiment 8b; 400 copies, 16 forks, w at t = 20, mean over the top 3 genotypes)

| run | law | A_d(1000, 3000) | A_d(1000, 9000) | A_d(3000, 9000) |
|---|---|---|---|---|
| 0 | death 0.2 + starvation | +0.56 | +1.70 | +0.96 |
| 1 | death 0.2 + starvation | −1.54 | −2.74 | −1.11 |
| 2 | death 0.2 + starvation | −1.73 | −2.85 | −0.25 |
| 3 | death 0.2 + starvation | −2.36 | −2.62 | +0.17 |
| 4 | death 0.2, no starvation | +0.06 | −0.77 | −0.53 |
| 5 | death 0.2, no starvation | −1.81 | −1.19 | +0.83 |

- **H7 not supported.** Only run 0 shows later genotypes beating earlier ones. In runs 1–3 the reverse holds: early
  genotypes invade later populations (w −0.3 to +0.6) while later genotypes fail in early ones (−0.7 to −2.3). The
  no-starvation controls lean the same way, more weakly. So the change is not specific to starvation selection.
- A plausible reading, untested: early populations are diverse, so robustness against foreign contact pays; later
  populations are near-monocultures (effective genotypes 4–15), redundant instructions are lost (experiment 8b), and the
  streamlined genotypes do badly when put back among diverse early residents. That is adaptation to a changing biotic
  context, or loss of unused robustness by drift; this assay cannot tell them apart.
- In H run 8 of `regimes` (no background death) the same dominant `[[{.>]>] … ]>]>.{[[` held from epoch 200 to 5,000;
  the noisy 40-copy matrix showed no past/present difference.

## Experiment 8: 50,000-epoch runs

- **Configs**: 8a `universes/long_grid.toml` (grid 128², starvation, regen 2,048, patch 0 and patch 16 / contrast 0.5,
  2 reps each) and `long_grid_nostarve.toml`; 8b `universes/long_death.toml` (well-mixed 4,096, death 0.2, starvation
  true/false × 4 reps, snapshots every 1,000); 8c `universes/long_death_grid.toml` (8b's law on the 128² grid, 2 reps).
- **Commands**: `compute sweep` on each; `scripts/regimes.py`, `scripts/activity.py`, `compute profile`.

**8a: starvation alone on a large grid.** All 4 runs (uniform and patchy income) were in L by epoch 400–700 and stayed
there for 32,000–44,000 epochs (still running): fidelity 0.04–0.15, 1–2% of copies into empty cells. Patchy income did
not help (failed hypothesis: poor patches did not keep free space). Newly abundant genotypes dwindle: genotypes first reaching
abundance per 10,000 epochs in run 1 fell 543 → 181 → 65 → 39 → 13.

**8b: background death 0.2 + starvation, well-mixed.**
- **Heredity holds for 50,000 epochs**: fidelity 0.69–0.83 in the last 1,000 epochs of all 4 runs (no-starvation
  controls 0.48–0.54), 40–72% of copies into empty cells.
- **Selection on cost holds**: dominants copy themselves and halt (352–415 steps); the controls' dominants never halt
  (8,192).
- **One bout of streamlining, then stasis.** In runs 0, 2 and 3 the dominant lost redundant instructions (ops 17–24 →
  14–16) by epoch ~20,000 and then stopped changing; run 1's dominant barely changed in 50,000 epochs. Solo copy cost
  stayed flat (352–415). Diversity is low (effective genotypes 4–15).
- **Starvation still causes 43–47 of ~217 deaths per 1,000 cells per epoch** at the end (about 21%).
- **Newly abundant genotypes** (first reaching abundance, per 10,000 epochs, `scripts/activity.py`): starvation runs
  0 and 2 fell from 580–801 to 85–103 in the last window; run 1 stayed at ~300–790; run 3 went 1,040 → 196, then a
  burst of 770. The no-starvation controls stayed at 1,840–3,600. Confound: there is no neutral shadow model, and the
  starvation runs are far less diverse (effective genotypes 4–15 against 38–190), so fewer variants cross the abundance
  threshold mechanically. This is not evidence of less innovation.

**8c: the same law on the 128² grid.** Fidelity 0.81–0.87, 68–69% of copies into empty cells. But starvation stops:
on the grid each cell takes part in ~0.76 collisions per epoch (6,200 collisions for 16,384 cells) against 1 on
well-mixed space, so each collision has more income to spend, and once the
dominants copy-then-halt (solo cost 570–614 at epoch 2,500 → 326–386 by 20,000–50,000), nobody starves (starvation
deaths ≈ 0; spend 0.10 of income in run 0 and 0.73 in run 1 at the end). After the early selection for cheap copying
the grid runs are a concurrent reaper (experiment 2) with no ongoing selection on cost. Run 0's newly abundant genotypes
per 10,000 epochs fell 1,998 → 611 (same confound as 8b).

**Status of the objective.** Background death + starvation is the first law here that holds agency, heredity and
contact together with selection on efficiency for 50,000 epochs. It still converges: a short phase of streamlining, then
a near-monoculture in stasis, with no replicated directional adaptation (experiment 7). Sustained Darwinian evolution
is not achieved. The missing ingredient now looks like a reason for the optimum to keep moving; in these runs the only
selective target is a cheap, faithful self-copy, which is quickly reached.

## Experiment 9a: does background death keep the high-fidelity state? (screen)

- **H9a**: if free space is the missing ingredient, background death (free space that does not depend on how
  efficient the population is) should hold H, with starvation still selecting for efficiency.
- **Config**: `universes/stabilize_death.toml` (regen 2,048, starvation, death_rate 0.01 / 0.03 / 0.1 / 0.2,
  4 replicates, 3,000 epochs; with death the histories diverge from `regimes.toml`'s from epoch 1, so these are
  independent runs, not paired ones)
  and `universes/stabilize_death_nostarve.toml` (no starvation, death_rate 0.03 / 0.1 / 0.2, 2 replicates).
- **Commands**: `compute sweep` on both, `scripts/regimes.py`, `compute profile final.bin --top 3`.

| death_rate | starvation | fidelity | empty share | starvation deaths / 1000 cells | spend | eff. genotypes | dominant copy cost (solo) |
|---|---|---|---|---|---|---|---|
| 0 (regimes reps 0–3) | yes | 0.03–0.91 (2 H, 2 L) | 0.01–0.78 | 2–205 | 0.55–1.00 | 6–1,984 | 315–358 |
| 0.01 | yes | 0.03–0.24 | 0.03–0.10 | 0–7 | 0.49–0.68 | 135–2,426 | – |
| 0.03 | yes | 0.11–0.71 (1 H) | 0.11–0.63 | 1–175 | 0.34–1.00 | 68–2,181 | 356–365 |
| 0.1 | yes | 0.34–0.64 | 0.34–0.57 | 2–133 | 0.66–1.00 | 30–1,643 | 316–495 |
| **0.2** | yes | **0.60–0.84** | **0.44–0.68** | 40–44 | 0.97–0.98 | 13–52 | **358–410** |
| 0.03 | no | 0.20–0.22 | 0.08–0.10 | – | 1.00 | 173–260 | – |
| 0.1 | no | 0.47–0.55 | 0.28–0.32 | – | 1.00 | 27–59 | 8,192 (never halts) |
| 0.2 | no | 0.55–0.66 | 0.51–0.58 | – | 1.00 | 70–179 | 8,192 (never halts) |

**Results**
- **Death 0.01 does not hold H** (failed hypothesis at that rate, as experiment 2 found without energy): 0 / 4 runs.
- **Death 0.2 holds the high-fidelity state in 4 / 4 runs** (fidelity 0.60–0.84 against 0.02–0.13 in L), with a few
  dominant genotypes (effective 13–52).
- **Starvation selection survives it.** Starvation now causes only ~20% of deaths (40–44 of ~213 per 1,000 cells), but the dominant genotypes copy
  themselves and halt (358–410 steps), while the same law without starvation keeps spinning programs that never halt
  (8,192 steps). Fidelity is also higher with starvation (0.60–0.84 against 0.55–0.66).
- **Free space alone restores much of the heredity** (no starvation, death 0.2: fidelity 0.55–0.66). That part is
  close to experiment 2's concurrent reaper. What starvation adds is directional selection on cost.
- **Background death is a candidate law, not yet a result**: it gives agency (concurrent), heredity (0.6–0.8) and
  contact (copies into any byte), plus selection on efficiency. Whether that sustains adaptation is tested by the
  50k-epoch runs and invasion matrices of experiments 7 and 8.

## Experiment 10: a disease law (a moving target for selection)

- **H10**: experiment 8b stalls because nothing stops one good copier from filling the world. If being common is
  dangerous, the winner should keep changing. Rival reading, which this experiment tries to disprove: programs evolve
  *disguises* (stray instructions that stop them matching), not better code.
- **This law penalises being common by design.** More diversity and more turnover are what it does directly, so neither is
  evidence of open-ended evolution. The question is whether the programs get better at anything.
- **Law**: `[disease] rate, start, end, target`. After pairing and before execution, if both cells are non-empty and
  `detect::same_program` matches them, both are reclaimed with probability `rate`, in epochs `start..end`.
  `target = "random"` ignores the match (control). The coin is a hash of seed, epoch and pair, so a run is bit-identical to
  its disease-free twin until `start`. Details that could matter:
  - a killed pair still collides, as two empty cells (like any empty pair);
  - two non-empty cells with no instructions at all also count as the same program;
  - disease deaths have their own column, `disease_deaths`, and are not part of `deaths`.
- **Configs**: the `long_death` law with starvation, the same 4 seeds, 50,000 epochs from epoch 0, start 30,000.
  - none: `runs/long_death/run_0000`–`0003` (experiment 8b, reused);
  - A: `universes/disease_same.toml`, rate 1.0;
  - B: `universes/disease_same_end.toml`, as A, ending at 40,000;
  - C: `universes/disease_random.toml`, random pairs at rate 0.00618, set from arm A's mean of 12.0 disease deaths per epoch
    (realised: 12.0, over every 100th epoch).
- **Commands**: `compute sweep` on each (binary `runs/bin/compute-4ae681d-187124ce`), then with
  `runs/bin/compute-4ae681d-77a85e48` (same dynamics, newer `profile`): `scripts/disease.py BIN 30000 50000 RUN...`,
  `scripts/motif.py '[{.>]' snap_*.bin`, `scripts/disguise.py BIN runs/disguise`. Clips: `scripts/day4_clips.py`.
- **Checks**: state hashes equal the no-disease twin's at every row to 30,000 in all 12 runs, and B equals A to 40,000.
  `bff_grid.toml` still gives `78acc97513f9bcc1` at epoch 300. Arm A to epoch 33,000 agrees with the earlier prototype: 24, 20,
  27, 26 top changes against 27, 24, 20, 19; top share 3%; `[{.>]` in over 99%; copy cost 353–374 against 350–370.

Epochs 30,000–50,000. Rows are runs 0 / 1 / 2 / 3. Programs = distinct programs among the top 5 of each 1,000-epoch snapshot.

| | none | A: same | B: same, off at 40,000 | C: random |
|---|---|---|---|---|
| top_gid changes (rows every 100) | 2 / 8 / 8 / 8 | 164 / 168 / 178 / 168 | 91 / 106 / 132 / 102 | 2 / 21 / 0 / 22 |
| distinct top programs | 2 / 6 / 2 / 4 | 78 / 118 / 124 / 126 | 45 / 70 / 79 / 78 | 2 / 7 / 1 / 4 |
| longest reign (epochs) | 18,800 / 8,100 / 8,800 / 14,100 | 400 / 400 / 400 / 400 | 5,800 / 6,700 / 2,300 / 4,400 | 16,200 / 6,900 / 20,100 / 5,300 |
| top program's share of live cells | 0.67 / 0.41 / 0.69 / 0.42 | 0.02 in all | 0.22 / 0.18 / 0.08 / 0.17 | 0.64 / 0.39 / 0.75 / 0.39 |
| effective genotypes | 4 / 15 / 4 / 15 | 301 / 291 / 258 / 266 | 153 / 187 / 142 / 150 | 4 / 16 / 3 / 11 |
| copy fidelity | 0.83 / 0.81 / 0.86 / 0.74 | 0.39 / 0.69 / 0.50 / 0.57 | 0.52 / 0.72 / 0.55 / 0.65 | 0.81 / 0.79 / 0.87 / 0.70 |
| solo copy cost, median | 372 / 354 / 372 / 370 | 372 / 354 / 369 / 368 | 372 / 354 / 368 / 368 | 372 / 352 / 368 / 368 |
| live cells with `[{.>]` (mean) | 99.9–100% | 99.9% | 99.9% | 99.9–100% |
| programs with the loop in both arms | all | all (348) | all | all |
| instructions per program | 15.1 / 18.7 / 14.8 / 17.3 | 16.9 / 20.3 / 18.0 / 19.1 | 16.6 / 19.8 / 17.2 / 19.0 | 14.8 / 19.4 / 15.0 / 17.0 |
| disease deaths per epoch | 0 | 11.7 / 10.8 / 11.9 / 12.6 | 6.5 / 5.0 / 7.0 / 6.8 | 11.9 / 12.5 / 12.0 / 11.8 |

**Results**
- **The disease breaks dominance within about 100 epochs.** In run 2 the dominant falls from 73% of live cells to 16% in
  28 epochs. Disease deaths drop from 1,052 in the first epoch to about 10 per epoch once programs are diverse, about 1% of
  all deaths; total deaths per epoch do not change (877–886 in every arm), because fewer cells starve.
- **Nobody really wins in arm A.** No program stays on top for more than 400 epochs, at about 2% of live cells. `top_gid` is
  then mostly near-ties swapping places, and the count depends on how often you look: in epochs 30,000–33,000 it changes
  1,274–1,426 times sampled every epoch, 20–27 times every 100 epochs and 6 times every 500 (without disease: 0, 34, 0, 0 every
  epoch; 0, 2, 0, 0 every 100). The old dominant does not vanish either: it stays abundant (≥ 4 cells) in 65–177 of the next 200 rows.
- **Killing at random does nothing like it (arm C).** With the same number of disease deaths, share, diversity, fidelity and
  reigns match no disease. Runs 1 and 3 show more changes (21, 22 against 8, 8), but among 7 and 4 programs, not 118 and 126. The
  turnover comes from the matching, not from the extra deaths. The rate is tiny, so this control does not test the shock
  of the first epochs.
- **The new programs are the same copy loop with different other instructions.**
  - All 348 of arm A's leading programs carry `[{.>]` in both arms. Copy cost does not fall (medians 354–372, as without disease).
  - `compute profile` now prints a `core`: what is left after turning every instruction the program can do without, alone,
    into data. Every core in arm A is the same copy loop at both ends plus zero to a few instructions in the middle that make it
    stop after one copy. 194 of 291 cores already existed among the top 20 at epoch 30,000.
  - The other 97 are not new functions: they swap which middle instruction does the stopping (`-`, `,`, `+`, `>>`), at the same
    cost. Most (70) come from run 3. No-disease runs also make new cores, but fewer (11 of 97).
- **Attempts to disprove "disguises"** (`scripts/disguise.py`; 400 copies, 16 forks, lineage fitness w at t = 20):
  - *Are evolved winners better than random disguises?* Arm A's winners at 50,000 and the pre-disease dominant with 2 random
    instructions added were put into arm A at 40,000, disease on. Every invader enters at the same 400 copies, so this compares programs, not rarity.
    Evolved minus random: −0.44, −0.16, +0.73, +0.43. No
    consistent advantage. About two thirds of random two-instruction changes (165 of 240) leave the program working, so
    disguises are easy to find. The plain, undisguised ancestor does at least as well: +0.42, +0.32, −0.62, +0.43, against −0.31,
    −0.36, −0.35, +0.21 for the evolved winners (ahead in 3 of 4 runs).
  - *Are they better copiers once the disease is gone?* Winners at 50,000 with and without a history of disease, each put into the
    other's population, disease off: A_d = −0.73, −0.45, −0.84, −0.75, so no sign of better copiers. It is not evidence of worse ones
    either: nearly all of it comes from new programs entering the old near-monoculture as a minority (−0.89, −0.61, −0.98, −0.72
    against its own), while in the diverse population old and new score alike (old minus new −0.17, −0.17, −0.15, +0.03). A_d cancels
    only a symmetric home advantage, and these two populations are very different (effective genotypes 4–15 against 260–300).
  - *What happens when the disease stops (arm B)?* One program takes over again in 4 of 4 runs: it first holds a third of live
    cells at epoch 42,300, 44,100, 48,200 and 44,800. In runs 0, 1 and 2 the top program at 50,000 is exactly the one that led at
    30,000, before the disease (877, 1,068 and 1,022 cells). In run 3 it is a close relative with fewer instructions (14 against 16).
- **Heredity pays for it**: copy fidelity falls from 0.74–0.86 to 0.39–0.69, since most encounters are now with foreign programs
  (experiment 7's home advantage).

**Conclusion.** H10 is supported only in its weakest form: the most common program keeps changing. The disguise hypothesis
survived every attempt to disprove it. The law gives selection a moving target in *labels*, not in function: a program escapes by
changing any instruction that does not matter, so nothing has to improve. This is not open-ended evolution.

**Limits and failures**
- `essential` in `compute profile` overcounts for these programs: it knocks an instruction out to a zero byte, and a zero byte ends
  the copy loop by itself, so strays look essential (13 of 14). `core` knocks out to non-zero data instead.
- `core` is a solo measure, greedy and order-dependent, and empty for programs that do not survive two generations alone (17 of 75 in
  arm A run 0, 39 of 89 in run 1). Benefits that appear only against live partners would show in the invasion tests, not here.
- The random-disguise test is noisy (the four runs disagree in sign) and rules out only a large, consistent advantage.
- A and B are the same history until 40,000, so their 30,000–40,000 windows are not independent evidence.
- A match on something the program cannot change freely, such as its core or its behaviour, would close the cheap escape. Experiment 11
  tries how it copies.

## Experiment 11: a disease that matches how programs copy

- **H11**: experiment 10's disease was dodged by changing any instruction that does not matter. If the disease matches how a
  program *copies*, that escape is closed, and programs must find a new way to copy, live on thinly, or die out.
- **Law**: `[disease] target = "method"`. A cell's method is measured, never read from its code (`src/method.rs`). The cell is run
  alone, first, against an empty partner on the universe's own machine, for at most 1,500 steps. Of the bytes its *own* pointer
  copies into the partner, take each one and the next, and record (step of the read head, step of the write head), the short way
  round the tape. The commonest pair is the method. Fewer than 32 such pairs is no method, and no method never matches. Two
  non-empty cells with the same method that meet both die, with probability `rate`, before they collide.
  Choices the rule left open: the 1,500 steps cover both pointers, like any budget; the 32 counts all recorded pairs, not only
  the commonest; a tie goes to the smallest pair.
- **Instrument**: `trace` now records whose pointer ran each step and what it copied, so the two pointers are separated at the
  source. New columns `methods`, `top_method_share`, `no_method_share`; new file `methods.csv` (every method, every row, with
  `slow`: cells too slow for the 1,500 steps that show the method at the full budget); new `method` column in `compute profile`.
- **Configs**: 4 `long_death` seeds, disease from 30,000, to 50,000.
  - none: `runs/long_death/run_0000`-`0003`, replayed from 30,000 for the new columns (same hashes at every row);
  - A: `universes/disease_method.toml`, rate 1.0;
  - B: as A, ending at 40,000;
  - C: random pairs at rate 0.4931, matched to A's mean disease deaths over 31,000-50,000 (A 505.9 per epoch, C realised 508.8, both over every 100th epoch);
  - D: random pairs for one epoch only, rates 0.981 / 0.960 / 0.976 / 0.980, matched to A's first epoch (realised 1,900 / 1,768 /
    1,872 / 1,970 deaths against 1,886 / 1,756 / 1,886 / 1,976).
- **Commands**: `scripts/method_disease.py runs/bin/compute-4ae681d-ec0704e1` with `gate1`, `screen`, `arms`, `report`, `assay`, and (through
  `uv run --with pillow --with numpy python`) `check`, `parasites`. Clips: `uv run scripts/day5_clips.py` with the same binary.
  Runs continue the 30,000 snapshots with the law added to their stored config. One run from epoch 0 (run 0, to 30,500) gave the same
  hashes as its continued twin.

**Checks before any long run (gate 1)**: all match the Python prototype.

| run | `long_death` at 30,000: share with `+1/-1` | `disease_same` at 50,000: share with `+1/-1` | distinct programs, 30,000 / 50,000 | killed in the first epoch at rate 1.0 |
|---|---|---|---|---|
| 0 | 99.1% | 99.1% | 70 / 432 | 1,886 of 2,808 = 67.2% |
| 1 | 97.9% | 98.7% | 125 / 346 | 1,756 of 2,754 = 63.8% |
| 2 | 98.8% | 98.9% | 48 / 743 | 1,886 of 2,805 = 67.2% |
| 3 | 98.9% | 97.8% | 59 / 787 | 1,976 of 2,877 = 68.7% |

- A second implementation (the Python machine in `scripts/day4_clips.py`) gives the same census, cell count for cell count, on two snapshots.
- Tests: junk, respacing, reordering, unrolling and swapped heads keep the method; a hand-written program that copies forwards gets `+1/+1`; same
  results on 1 and 8 threads and across a snapshot; three older configs, `bff_grid.toml` (`78acc97513f9bcc1`) and `disease_same` run 2 keep their hashes.
- Cost: 26.5 to 31.7 ms per epoch, about 20% slower (methods cached by cell bytes; one timing, 4 runs side by side).
- **A loophole was found here, before the screen, and left in.** Writing every byte twice (`[{..>]`) makes the commonest pair (0, 0): the
  heads did not move between the two writes. It wins narrowly: the pairs alternate between (0, 0) and (+1, -1), and in 91% of the double-writers sampled at 50,000 the
  margin is 1 to 3 pairs out of well over 100. One extra `.` is also a junk instruction, so "junk keeps the method" is not true of every
  junk instruction. Copying too slowly for the cap is a second one. Both are pinned in the test `known_loopholes`.

**Screen (gate 2)**: 3,000 epochs. Survival (live cells in every row of the last 500 epochs) was defined before the screen ran. Nobody died out at any rate, so
the full runs use 1.0. Live cells and shares are means over the last 1,000 epochs, runs 0 / 1 / 2 / 3.

| rate | survived | live cells | disease deaths per epoch | share `+1/-1` (%) | share `+0/+0` (%) |
|---|---|---|---|---|---|
| 1.0 | 4 of 4 | 2,051 / 1,525 / 2,047 / 2,039 | 508 / 561 / 492 / 502 | 49 / 95 / 49 / 49 | 49 / 0 / 49 / 48 |
| 0.5 | 4 of 4 | 2,458 / 2,434 / 2,433 / 2,453 | 362 / 356 / 346 / 360 | 50 / 49 / 50 / 49 | 49 / 49 / 47 / 49 |
| 0.25 | 4 of 4 | 2,705 / 2,658 / 2,687 / 2,717 | 226 / 203 / 216 / 219 | 50 / 48 / 51 / 50 | 49 / 47 / 47 / 49 |
| 0.1 | 4 of 4 | 2,817 / 2,795 / 2,775 / 2,811 | 96 / 96 / 181 / 95 | 51 / 52 / 99 / 51 | 48 / 47 / 0 / 47 |

**Full runs**, epochs 31,000-50,000 (B: 40,000-50,000). Rows are runs 0 / 1 / 2 / 3.

| | none | A: same method | B: A, off at 40,000 | C: random pairs | D: random, one epoch |
|---|---|---|---|---|---|
| survived | 4 of 4 | 4 of 4 | 4 of 4 | 4 of 4 | 4 of 4 |
| live cells | 2,810 / 2,797 / 2,810 / 2,808 | 2,049 / 1,792 / 2,041 / 2,031 | 2,796 / 2,788 / 2,794 / 2,805 | 2,024 / 2,012 / 2,022 / 2,021 | 2,808 / 2,796 / 2,810 / 2,807 |
| disease deaths per epoch | 0 | 499 / 528 / 496 / 501 | 0 | 511 / 507 / 511 / 507 | 0 |
| share `+1/-1` (%) | 99 / 99 / 99 / 99 | 49 / 71 / 49 / 50 | 91 / 99 / 97 / 98 | 98 / 97 / 98 / 97 | 99 / 99 / 99 / 99 |
| share `+0/+0` (%) | 0 | 49 / 25 / 48 / 47 | 8 / 0 / 2 / 1 | 0 | 0 |
| `+0/+0` over 10% from epoch | never | 30,200 / 40,400 / 30,800 / 31,500, to the end | see below | never | never |
| no method (%) | 0.9 / 1.2 / 0.9 / 1.0 | 2.7 / 3.8 / 3.0 / 3.1 | 0.9 / 1.1 / 1.1 / 1.0 | 2.4 / 2.7 / 2.4 / 2.7 | 0.9 / 1.2 / 0.9 / 1.0 |
| effective genotypes | 4 / 15 / 4 / 16 | 27 / 12 / 10 / 10 | 4 / 3 / 7 / 4 | 13 / 60 / 12 / 29 | 6 / 16 / 4 / 34 |
| copy fidelity | 0.84 / 0.81 / 0.86 / 0.74 | 0.90 / 0.96 / 0.94 / 0.94 | 0.85 / 0.85 / 0.79 / 0.84 | 0.87 / 0.82 / 0.88 / 0.87 | 0.77 / 0.81 / 0.82 / 0.62 |
| working programs that stop after copying (%) | 87 / 93 / 86 / 96 | 46 / 29 / 38 / 34 | 97 / 86 / 84 / 95 | 61 / 46 / 48 / 66 | 94 / 100 / 84 / 100 |

**Outcome: 5, the loophole, in 4 of 4 runs.** Before finding it, run 1 spent 10,400 epochs in outcome 2 (thin survival with the same method). Nobody died
out, nobody found a new way to copy, and there are no parasites.

**Results**
- **The crash takes one epoch, then the world holds.** In run 2 live cells go 2,791, 1,428, 1,511. While everyone still copies the same way, the world sits at
  1,535-1,552 live cells (55% of normal) and about 560 die of disease every epoch. Copying into the emptied cells makes up for it.
- **The escape is one extra write.** `[{.>]` becomes `[{..>]`: each byte is written twice in the same place. The measured method turns from `+1/-1` to `+0/+0`.
  In run 2 it goes from 5 cells to 985, 47% of the occupied cells, in 40 epochs (30,690 to 30,730). Live cells then rise to about 2,045 (73% of normal) and stay there.
- **Only one end of the program has the extra write.** Copies come out mirrored (as in every `+1/-1` copier here), so a parent that leads with the
  double-writing end has a child that leads with the plain end: 99% of the exact copies that double-writers made in the sample (1,568) were `+1/-1`. So both methods
  belong to the same programs, at 49% each, and an exact copy almost never matches its parent.
- **A after the escape is random death at half strength.** Two equal halves mean about half of all meetings are fatal, and arm C at rate 0.49 has nearly the same world: 2,012-2,024
  live cells against 2,041-2,049. While everyone shares one method, A is simply heavier random death (1,535-1,552 live).
- **The crash itself does nothing lasting (D).** The world is back over 2,300 live cells in 3 epochs and to normal by 30,100, with no new method.
- **When the disease stops (B)** the world refills (over 2,750 live cells within 200 epochs) and in all 3 runs that had the escape by 40,000, plain copying is back to 98-99% by 50,000. Double-writers are below 30 cells for good after 1,100 epochs in run 2 and 600 in run 3. In run 0
  they come and go (up to 603 cells after 42,000), and are down to 17 cells only at the end. Run 1 says nothing about this: it had not found the escape by 40,000.

**Attempts to disprove "they evolved a new way to copy"**
- *Where do the bytes end up?* In 4,000 cells sampled from arm A, all 1,591 cells with method `+0/+0` leave exactly the copy a `+1/-1` copier leaves, and half of
  their writes repeat the one before. `compute trace runs/method/A/run_0002/snap_0040000.bin 15 0` shows it step by step: same motion, every `.` twice. So this fails as outcome 3,
  although it passes the other two tests for it (over 10% for 9,600-19,800 epochs, and a trace that really copies).
- *Is it hard to find?* 14 of 16 screen runs found it within 3,000 epochs.
- *Better copier, or only immune?* Only immune.
  - The pre-disease dominant with one `.` added by hand, 40 copies put into the crashed world of epoch 30,100, disease on: w at t = 20 is +2.44, +3.27, +2.75, +0.14 (unchanged program: +0.11, -0.09, +0.11,
    -0.13). With `.` doubled at both ends: +2.58, +2.89, +2.59, +1.04. It is weak in run 3, whose middle instructions do not fit the extra write.
  - The same invasion with the disease off: -0.25, -0.03, +0.24, -2.41 against +0.40, +0.81, -0.44, -0.09 unchanged. Worse in 3 of 4 runs.
  - The hand-made form costs more: 434 steps per copy against 372 (17%) in run 0, and 62 more in every run. The evolved ones are often dearer still: in runs 1, 2 and 3
    the double-writing end almost never stops after its copy and runs to the end of the budget (0-2% of cells in the top-20 programs stop), while in runs 2 and 3 the plain end of the same programs
    stops at about 366 steps (93%). In run 0, 70% of double-writing cells stop, at 434.
  - Winners at 50,000 with and without a history of disease, each put into the other's population, disease off: A_d = -2.47, -3.35, -2.01, -1.93. As in
    experiment 10, most of this is new programs entering an old near-monoculture as a minority (-2.17, -2.66, -1.49, -0.85), so its size means little. Cleaner evidence is arm B, where plain
    copying wins back all 3 worlds that had the escape.

**Parasites (outcome 4)**: none. Programs with no method never persist: of 23 such programs with at least 4 cells in the 1,000-epoch snapshots of arm A, 1 was
there 1,000 epochs earlier (9 of 36 without disease). `hijacks` do rise, to 0.6-4.6% of copies from under 0.2%, but that is the double write fooling the attribution rule. When the two kinds meet, the
double-writer makes twice the writes, so copies of its partner are credited to it. In the sampled epochs the copied program could copy alone every time.

**Limits and failures**
- The rule measures pairs of *writes*, not where bytes end up. That is the hole. It was known before the screen and not patched, so these runs do not answer H11: they never forced a new way to copy.
- No other method ever held more than 5 cells in arm A, and no slow copiers appeared (at most 1 cell). The second loophole was never used.
- What thin survival leads to is seen in one run, for 10,400 epochs. It might have lasted, or any other escape might have come.
- All four runs start from close relatives of one copy loop, and share their first 30,000 epochs with experiments 8b and 10.
- Frugality suffers in thin worlds: working programs that stop after copying fall from 86-96% to 29-46% in A, but also to 46-66% in C. Much of it
  comes from the extra deaths, not from the matching. Why double-writing fades when the disease stops (its cost, not stopping, or both) was not separated.
- C is matched on A's average, which mixes run 1's two phases. Its rate is one number for all runs.

**In plain English, for a 45-second video**

Day 4's disease killed identical programs, and they dodged it with disguises. So this disease ignores looks. It tests how a program copies itself, and kills two that meet if they copy the same way. Nearly all of them did.
Two thirds of the world died in a single step of time. But it did not go extinct. The survivors lived on at about half their old numbers, until one found a trick: write every byte twice. It is the same way of copying with a
stutter, but my test called it a different one. Better still, only one end of the program stutters, and every copy comes out mirrored. So a parent stutters, its child does not, its grandchild does, and a program
almost never matches its own child. All four worlds found that trick. Switch the disease off and it fades. They did not find a better way to copy. They found the hole in my test.

The 3 strongest numbers:
1. 64-69% of occupied cells died in the first epoch, in all 4 runs.
2. From 5 cells to nearly half the world (985 cells, 47%) in 40 epochs, in run 2.
3. 4 of 4 runs found the same trick, and then split evenly: 49% stutter, 49% do not.

Don't say on camera:
- "They evolved a new way to copy." They did not. The bytes land in the same places in the same order.
- "They got smarter / better / fitter." With the disease off, plain copying took the world back in all 3 runs that had the trick.
- "The disease can't be dodged." It was, by a hole in the rule that I knew about before the runs.
- "They evolved sexes", "male and female", "they learned to avoid their family". Any two cells can meet, and nobody avoids anyone.
- "They almost went extinct." No run at any rate came close: the lowest count was 1,402 living programs.
- "Parasites appeared." None did.
- "The trick disappears the moment the disease stops." It faded within about 1,000 epochs in 2 runs, and lingered almost to the end in another.
- "It happened right away." In one run it took 10,400 epochs.

## Experiment 12: a disease that matches where the copy lands

- **H12**: experiment 11's disease was dodged by writing every byte twice, because it compared one write with the next. If the disease
  matches where each byte *ends up*, that hole is closed. Then programs must find a functionally different way to copy, find another
  hole, or live on thinly. All three were open, and none was the hoped-for answer.
- **Law**: `[disease] target = "net"` (`src/net.rs`). A cell is run alone against an empty partner. For every partner byte written by a copy, follow
  it back to the byte of the cell it came from (last write wins, copies of copies are followed). From each written byte to the next one along,
  compare the change in source with the change in place: the commonest decides between **mirrored** (the copy comes out back to front), **forward**
  (same way round) and **other**. Fewer than 8 such pairs is no arrangement, and no arrangement never matches. If 1,500 steps show none because the budget ran
  out, it is measured again with the full 8,192. Two non-empty cells with the same arrangement that meet both die.
- **One change from the plan.** The plan counted only writes by the cell's own pointer. The attempts to break the rule (below) showed that to be a cheap
  label: one or two mutations of seed 1's winners let the *partner's* pointer do the copying while the cell's own writes nothing, or scribbles something that looks forward first. So writes by
  either pointer count. Next to an empty partner, the other pointer has nothing to run but this cell's code.
- **Instrument**: columns `net_mirrored`, `net_forward`, `net_other`, `net_none` in `metrics.csv` (cells), and `net` in `compute profile`.
- **Configs**: 4 `long_death` seeds, disease from 30,000, to 50,000. A: `universes/disease_net.toml`, rate 1.0. C: random pairs at rate 0.645, matched to A's mean disease
  deaths over 31,000-50,000 (A 558.4 per epoch, C realised 547.4, 2% low). No disease: replayed for the new columns.
- **Commands**: `scripts/net_disease.py` with `gate` (binary `runs/bin/compute-4ae681d-ec0704e1`), then with `runs/bin/compute-2d86a87-de7cf946`: `same`, `check`, `screen`, `arms 1.0`, `report`, `hidden`,
  `near`, `handed on`, `handed off`, `resist`, `shield`, `assay`, `second`. Rule-breaking: `examples/net_escapes.rs`. Clips: `scripts/day6_clips.py`. Everything is in `runs/net/`, with the two criteria written before their runs
  (`gate/CRITERION.md`, `screen/CRITERION.md`).

**Gate: can a forward copier persist at all, if it is handed over?** Yes.
- `FORWARDS`, the test program of `src/method.rs`, cannot. A trace confirms the suspicion: it finds the partner by looking for a zero byte there, makes its first write at step 650 of a
  solo run, and never halts. Head-on with 300 residents of seed 2's crashed world, 0.07 cells per duel come out copying its way.
- Two sturdier ones were written by hand (by Claude, using duels against the crashed worlds). `[}}}}}}}}-]` walks the write head 64 bytes on, counted down by a data byte, without looking at the partner. `++++++++` restores the
  counter, `[.>}]` copies from the front, `.<]` finishes and halts. `whole` copies all 64 bytes; `short` ends after 36 and leaves the rest empty. Both give exact copies for two generations, and halt.
- 40 copies in the crashed world of epoch 30,100, experiment 11's disease on, 16 forks. w is paired lineage fitness; "cells" counts `+1/+1` copiers, which also catches hybrids. The criterion
  (w >= 0 at t = 20 and 50, and cells at t = 50 at least 40, in 3 of 4 seeds) was written first.

| seed | unchanged, w at 20 / 50 | double-writer | `FORWARDS`; cells at 50 | `whole`; cells at 50 | `short`; cells at 50 |
|---|---|---|---|---|---|
| 0 | +0.11 / +0.40 | +2.44 / +3.74 | +0.06 / +0.60; 7 | +2.89 / +3.78; 1,234 | +2.87 / +3.90; 1,234 |
| 1 | -0.09 / +0.47 | +3.27 / +4.44 | +0.02 / -0.05; 13 | +1.19 / +1.98; 627 | +1.41 / +1.82; 661 |
| 2 | +0.11 / +0.17 | +2.75 / +3.57 | +0.37 / -0.10; 14 | +2.47 / +2.39; 1,115 | +2.35 / +2.71; 1,205 |
| 3 | -0.13 / +0.07 | +0.14 / +0.43 | +0.14 / +0.20; 15 | +3.25 / +3.99; 974 | +3.15 / +4.04; 1,248 |

  `whole` and `short` pass in 4 of 4 seeds, `FORWARDS` in 0. At 400 copies the cell counts still rise in all 4 seeds, but w at t = 50 is negative in seeds 1 and 2 (-0.15 to -0.55): two cells that
  take each other's code swap lineages, so w misses part of the spread.

**Trying to break the rule before the screen**
- `examples/net_escapes.rs` mutates the 3 commonest programs of each crashed world and 3 hand-made variants (double write, every other byte, unrolled): all one-byte changes, then random sets of
  2 to 4 changes, keeping mutants that still copy themselves for two generations. Under the final rule 8.0 million such mutants gave no "none" and no "other". Seed 1 gave 215 forward copiers, seeds 0, 2 and 3 none.
- Tests: double-writing, junk, respacing, reordering, unrolling, swapped heads, slow copying and copying every other byte stay mirrored; five forward copiers are forward; 1 and 8 threads and a snapshot give the same history; `none`, `same`,
  `random` and `method` keep their hashes (also checked on the stored runs of experiments 8b, 10 and 11, and `bff_grid.toml`: `78acc97513f9bcc1`).
- A second implementation in Python gives the same census, cell count for cell count, on 4 snapshots.
- Cost: 11.2 ms per epoch against 12.4 for `method` (4 runs side by side, one timing).
- **Known hole**: a program that copies only next to a live partner shows no arrangement and is never matched (pinned in the test `known_hole`). It was never used (see below).

**Check: the old escape is closed.** Same invasions, worlds crashed by the new law, 40 copies, w at t = 20: one end doubled -0.05 / +0.25 / +0.16 / +0.35, against +0.05 / +0.30 / +0.10 / +0.29 for the unchanged
program (it was up to +3.3). The hand-made forward copier still spreads: +2.59 / +1.26 / +2.62 / +3.55.

**Screen**: 3,000 epochs at rates 1.0, 0.5, 0.25 and 0.1. All 16 runs survived, so the full runs use 1.0. Mean live cells over the last 1,000 epochs: 1,534-1,548, 1,995-2,053, 2,417-2,454 and 2,739-2,782. No forward copier in any sampled row.

**Full runs**, epochs 31,000-50,000. Rows are seeds 0 / 1 / 2 / 3.

| | no disease | A: same arrangement | C: random pairs |
|---|---|---|---|
| survived | 4 of 4 | 4 of 4 | 4 of 4 |
| live cells | 2,810 / 2,797 / 2,810 / 2,808 | 1,538 / 1,532 / 1,535 / 1,513 | 1,821 / 1,811 / 1,819 / 1,815 |
| disease deaths per epoch | 0 | 564 / 561 / 561 / 548 | 551 / 544 / 548 / 546 |
| mirrored (% of occupied) | 99 / 99 / 99 / 99 | 95 / 95 / 95 / 94 | 97 / 97 / 97 / 97 |
| most forward cells in any row (201 rows) | 0 / 0 / 0 / 0 | 0 / 0 / 0 / 2 | 0 / 0 / 0 / 0 |
| other (%) | under 0.1 | under 0.1 | under 0.1 |
| no arrangement (%) | 0.9 / 1.2 / 0.9 / 1.0 | 5.0 / 5.1 / 4.9 / 5.5 | 3.0 / 3.4 / 3.1 / 3.4 |
| effective genotypes | 4 / 15 / 4 / 16 | 7 / 11 / 9 / 10 | 12 / 26 / 13 / 16 |
| copy fidelity | 0.84 / 0.81 / 0.86 / 0.74 | 1.00 / 0.99 / 1.00 / 0.99 | 0.92 / 0.89 / 0.91 / 0.91 |
| working programs that stop after copying (%) | 87 / 93 / 86 / 96 | 31 / 12 / 11 / 16 | 54 / 37 / 41 / 31 |

**Outcome: thin survival, in 4 of 4 seeds.** Half the world is gone after one epoch (live cells 2,797 / 2,743 / 2,791 / 2,865 to 1,464 / 1,529 / 1,428 / 1,404), and it stays at 55% of normal for
20,000 epochs. No new way to copy, no new loophole, no extinction. No class took hold, so there was no arm B.

**Attempts to disprove "nobody found a way out"**
- *Did the 100-epoch rows miss it?* In the first 600 epochs of arm A, sampled every epoch, there is no forward copier in any seed.
- *Did somebody use the known hole?* Programs with no arrangement and at least 4 cells: 30 in arm A's snapshots, 1 of them already there 1,000 epochs before (without disease: 36, 9 of them).
- *Was there a way out?* Yes. 40 hand-made forward copiers put into arm A at 50,000 are 1,231 / 1,221 / 1,389 / 1,170 cells 50 epochs later. After 20,000 epochs under the disease, the worlds were still open to it.
- *Then why was it not found?* The near ones do not work well enough. 13 forward mutants of seed 1's winners, put into 400 cells of its crashed world, fall to 71 cells in 50 epochs and to none within 500, in 4 of 4 longer forks (a first batch of 84 mutants
  did the same). They work like `FORWARDS`. The hand-made copier needs a counter, a walk and a restore at once. How rare the working ones are was not measured.
- *Did the disease at least breed better copiers?* No. Winners at 50,000 with and without a history of disease, disease off: A_d = -3.60, -1.98, -2.49, -2.82. The healthy winners also beat the diseased ones in the diseased ones' own world, by 0.6 to 1.6. Whether that comes from
  the matching or from thin worlds in general was not tested (C was not assayed).

**Handing the way out over (not planned; added after the gate)**
- *Healthy worlds, no disease* (`handed off`): 40 copies of `short` at epoch 30,000. After 20 epochs they are 3,001 / 0 / 3,010 / 2,990 cells. In seeds 0, 2 and 3 no backwards copier is left within 50 epochs and none is back by
  33,000. In seed 1 the forward copiers are gone within 20. So in 3 of 4 worlds, a program written by hand wiped out what 30,000 epochs of evolution had made.
- *Crashed worlds, disease on* (`handed on`, to 50,000): at first the same, 1,284 / 465 / 1,341 / 1,326 forward cells after 100 epochs. **Then the backwards copiers came back**, in 4 of 4 worlds. The forward ones die out by 34,600 in seed 2 and 44,300 in seed 1, and
  hold 18-20% of cells at the end in seeds 0 and 3. This is the first time here that two ways of copying lived side by side for 20,000 epochs. It is held up by a law that punishes being common.
- **What changed: they moved their copy loop inward.** Median byte (0-63) at which the first `[{.>` of a cell starts. The 12 controls are the same four worlds under three conditions.

| | epoch 36,000 | epoch 50,000 |
|---|---|---|
| forward copiers handed over | 24 / 22 / 20 / 25 | 23 / 22 / 15 / 25 |
| no disease | 2 / 6 / 2 / 5 | 2 / 6 / 2 / 3 |
| A | 2 / 4 / 3 / 3 | 4 / 5 / 4 / 5 |
| C | 2 / 7 / 10 / 5 | 3 / 10 / 2 / 5 |

- *Is it a defence?* The forward copier overwrites its partner from byte 0 on, so a loop at the edge is hit first. A loop at 20-25 is still in its path (it writes bytes 0-35), only later. Tested with an
  intervention, disease on, 40 copies: the dominant of 30,000 as it was (**edge**), and the same instructions in the same order packed into the middle (**middle**). Packing also makes the program run on
  for all 8,192 steps where the original halts after about 370, so a third version keeps the edge and the spacing and only loses the halt (**edge, no halt**: one instruction blanked). w at t = 20 / 50:

| seed | rival there: edge | edge, no halt | middle | no rival: edge | middle |
|---|---|---|---|---|---|
| 0 | +1.60 / +2.25 | +0.08 / -0.73 | +3.58 / +3.60 | +0.05 / -0.36 | -0.12 / -0.57 |
| 1 | +0.50 / +0.84 | +0.47 / +0.97 | +0.66 / +2.04 | +0.30 / +0.02 | +0.35 / +1.11 |
| 2 | +0.78 / +2.02 | -0.54 / -0.74 | +3.61 / +4.39 | +0.10 / -0.68 | +0.14 / -0.50 |
| 3 | -0.42 / -0.05 | -3.43 / -2.75 | +3.62 / +5.15 | +0.29 / +0.63 | +0.12 / +0.47 |

  In seeds 0, 2 and 3 the middle pays only where the rival is, and running on without halting does not explain it (alone it is a handicap there). In seed 1, the world that had resisted from the start, the middle version gains
  about as much without the rival by t = 50, so there it is not shown to be a defence. Packing also closes the gaps between the instructions; that was not separated from the position.
  In single collisions the edge version loses both cells to the forward copier in seeds 0, 2 and 3 (in seed 1 both are wrecked), and the middle version keeps its own and takes the other in all 4, in both orders.
- *Do these worlds resist a second time?* 40 more forward copiers put into each at 50,000 (`resist`); forward cells at t = 0 / 20 / 50: 436 / 341 / 331, 40 / 745 / 538, 40 / 1,432 / 1,364, 427 / 374 / 396. **Seed 2 does not
  resist**: it is as open as arm A. Seed 1 resists in part. In seeds 0 and 3, where the rival never left, its numbers do not rise. A likely reading, not tested: in seed 2 the rival was gone by 34,600, and the loop drifted back outward (20 to 15).
- **So: with the rival there, the same directional change in 4 of 4 worlds, shown to be a defence in 3 of them, and not kept in the one of those where the rival died out.** It needed the rival and the disease together: without the disease the same rival had
  wiped the residents out in 3 of 4 worlds before anything could evolve. It is one step, not an arms race: no counter-move by the forward copiers was seen or looked for. The opponent did not evolve; it was put there.

**Limits and failures**
- Ordinary copying has two arrangements, so a two-way split is the most this law could give. It would not have been open-ended evolution, and neither is the defence.
- "Never found" means in 4 worlds of 4,096 cells for 20,000 epochs, starting from close relatives of one mirrored copy loop.
- The handing-over arms and the defence were not in the plan. The idea came from looking at `handed on`, and the intervention that tests it uses the same four worlds.
- The hand-made copiers were designed against these worlds' residents, so their success is not a fair sample of forward copiers.
- C's rate is 2% short of A's deaths. At equal deaths A has fewer living cells than C (about 1,530 against 1,817), because its deaths come from fewer meetings that are nearly always fatal.
- In A, 12-31% of working programs stop after copying (C: 31-54%). Thin worlds relax the selection for frugality, as in experiment 11. The middle-loop programs mostly do not stop either.
- Double-writing still turns up by drift (382 cells in seed 3 at 48,000) and goes again (1 cell at 50,000). It no longer buys anything.

**In plain English, for a 45-second video**

Every program in this world copies itself backwards. Day 5's disease killed programs that copy the same way, and evolution cheated: it wrote every byte twice, and the test fell for it. So the new test only looks at where the bytes land.
Half of each world died in one step, and this time nobody got around it. Four worlds, twenty thousand steps, nothing. Was there a way out at all? There was. We wrote a program that copies itself forwards and put forty in each world. In three of the four they
took over in about twenty steps. But then the old programs came back. By the end all four worlds were mostly theirs. They had moved the part that does the copying further in, away from the edge, where the newcomer hits first. Evolution never found our answer. It found an answer to us.

The 3 strongest numbers:
1. 0 of 4 worlds found a way out in 20,000 steps.
2. 40 hand-written programs became about 3,000, everyone alive, in 20 steps (3 of 4 healthy worlds; 1,400-1,500 with the disease on).
3. The copy loop moved from the first few bytes to about byte 23 of 64 in 4 of 4 worlds with the rival (medians 20-25, against 2-10 in the 12 runs without it, epoch 36,000).

Don't say on camera:
- "Evolution couldn't solve it." It did not, in four worlds and 20,000 steps.
- "Nothing can cheat this test." One hole is known (programs that copy only next to a live partner). Nobody used it.
- "My program is better than evolution." It was built against these very worlds, it failed in one healthy world, and with the disease on it ended as a minority or died out.
- "They learned", "they figured it out", "they decided to hide". Programs with the loop further in survived the meetings more often.
- "Now they are immune." One of the four worlds lost the defence again after the rival died out there.
- "An arms race" or "open-ended evolution". One move, against an opponent that was put there.
- "It took over all four worlds." Three of four.
- "I wrote it" without saying that Claude did the writing.
- "They almost went extinct." The lowest count was 1,331 living programs.

## Experiment 13: does the defence repeat, and does the rival answer?

- **Question**: in experiment 12 a hand-written forward copier (the **rival**) invaded, and the evolved programs (the **residents**) moved their copy loop inward in 4 of 4 worlds. That was found and tested on the same four worlds.
  Does it repeat in new ones? And does the rival ever evolve an answer?
- **Law and worlds**: `universes/answer.toml`: `long_death` with starvation, a new master seed (20261223), 8 replicates, the `net` disease at rate 1.0 from epoch 30,000. None of the 8 seeds is an old one.
  (`runs/long_death/run_0004` to `run_0007` were not used: they reuse the old seeds and have starvation off.)
- **Arms**, all from the same snapshot of epoch 30,100, to 50,000: **R** 40 copies of `short` planted, as in `handed on`; **N** nothing; **S** every non-empty cell replaced by `short`, the control for rivals that evolve
  without ever meeting a resident.
- **Criteria**: `runs/answer/CRITERION.md`, written before any run and before opening any saved snapshot. In short:
  - *Test 1*: at 36,000, the median byte of the first `[{.>` loop is at least 8 further in with R than with N, in at least 7 of 8 worlds.
  - *Test 2*: 40 rivals into a world of residents, disease on, 16 forks, a fresh random sample of rivals per fork, forward cells at t = 50. Against late residents the R rivals must beat both the original and the S rivals (2 SE, paired by
    fork), and their gain over the original (log ratio) must be larger against late than against early residents. In at least 4 worlds and three quarters of the testable ones.
  - Added before the runs: the last condition is repeated at t = 10, because the original fills undefended worlds by t = 20, so its gain there has a ceiling.
- **Amended after Test 1 was read, before any result of Test 2**: the plan had a fallback for worlds where the rivals die out, none for worlds where the residents do. Both now use the last snapshot with at least 40 cells of each kind.
  No threshold changed. The code of both tests was also tried on experiment 12's four worlds before the new ones were in (Test 1 gives its published medians).
- **Commands**: `uv run scripts/answer.py BIN` with `worlds`, `arms`, `test1`, `test2`, `rivals`, `halves`, `futures`, `doubled` (and `pilot`, `saved` on experiment 12's runs), BIN = `runs/bin/compute-2d86a87-de7cf946`. A fresh build
  gives the same hashes. Clips: `scripts/day7_clips.py`. Data: `runs/answer/`. Worlds 18 minutes, arms 28 minutes, 8 runs side by side.

**Test 1: 3 of 8 worlds. It does not repeat by the rule.** Rows are worlds 0-7. The rival took hold in all 8 (at least 400 cells at 30,200; it outnumbered the residents in every one), so there is no smaller subset to report.

| world | rivals at 30,200 | loop at 36,000, R / N | pass | loop at 50,000, R / N | residents / rivals at 50,000 |
|---|---|---|---|---|---|
| 0 | 1,313 | 18 / 5 | yes | 23 / 3 | 1,346 / 107 |
| 1 | 1,370 | 1 / 1 | no | - / 1 | **0** / 1,356 |
| 2 | 1,228 | 3 / 5 | no | 17 / 6 | 1,046 / 763 |
| 3 | 906 | 11 / 3 | yes | 14 / 2 | 1,520 / 0 |
| 4 | 1,393 | 2 / 2 | no | 25 / 2 | 1,217 / 305 |
| 5 | 1,340 | 1 / 1 | no | - / 1 | **0** / 1,389 |
| 6 | 1,213 | 19 / 3 | yes | 30 / 3 | 1,215 / 471 |
| 7 | 1,374 | 3 / 2 | no | - / 1 | **0** / 1,421 |

- What the rule missed: in worlds 2 and 4 the same change came later (by 49,000 and 38,000). By 50,000 it is there in 5 of 8. In the other 3 the residents are gone (by 37,000, 41,000 and 40,000).
- Before the change the residents are a remnant, mostly 60-260 cells among about 1,350 rivals, for up to 18,000 epochs (world 2). Then the loop moves and their number jumps past 1,000 within the same 1,000 epochs.

**A pattern seen after the fact, then tested: the residents live exactly where the loop moved.** To try to break it, every R world was run twice more from the same start with other random futures (16 runs; the rule was fixed before they
started: at most 2 may be neither "defended", loop at least 8 further in than N at 50,000, nor "wiped out", under 40 residents). It held: **9 defended, 6 wiped out, 1 neither.** Over all 24 runs:

| | runs | the furthest the loop ever got beyond N's (snapshots every 1,000 epochs) |
|---|---|---|
| residents alive at 50,000 | 15 | +12 to +32 |
| residents wiped out | 9 | -1 to +1 |

- These are 8 worlds with 3 futures each, not 24 worlds. The right-hand column was chosen after seeing the runs.
- It is a correlation. The intervention that shows a defence is experiment 12's, in its own worlds. Here the crosses of Test 2 agree: the original rival reaches 41 / 720 / 200 / 394 cells against the late residents of worlds 0, 2, 4 and 6, and 1,357 / 1,228 /
  1,407 / 908 against the early ones. In world 3 the difference is small (778 against 845).
- **The one exception**: in world 0, future 101, both kinds hold about 1,000 cells each for 19,000 epochs with the residents' loop back at byte 4 (it had been 22 further in at 34,000). About half of those residents write their loop in another order (`[.{>]`), which the
  measure does not match. Not followed up.
- **Luck decides, not the world**: in 4 of the 8 worlds (2, 5, 6, 7) the same start ends defended in one future and wiped out in another. At 36,000 the 16 new runs have 8 defended, so the 3 of 8 above is not a freak, and neither is it 7 of 8.

**Test 2: 3 of 8 worlds. The rival is not shown to answer.** All 8 were testable. Forward cells at t = 50, mean of 16 forks, from 40.

| world | rivals of epoch | late residents: original / R / S | early residents: original / R / S | R beats original / beats S / gains more late | verdict |
|---|---|---|---|---|---|
| 0 | 50,000 | 41 / 72 / 33 | 1,357 / 61 / 25 | yes / yes / yes | pass |
| 2 | 50,000 | 720 / 691 / 44 | 1,228 / 1,195 / 24 | no / yes / no | fail |
| 4 | 50,000 | 200 / 194 / 67 | 1,407 / 1,291 / 17 | no / yes / no | fail |
| 6 | 50,000 | 394 / 403 / 19 | 908 / 946 / 12 | no / yes / no | fail |
| 1 | 36,000 (residents died out) | 1,414 / 1,433 / 1,331 | 1,403 / 1,432 / 1,332 | no / no / no | fail |
| 3 | 37,000 (rivals died out) | 778 / 120 / 523 | 845 / 862 / 591 | no / no / no | fail |
| 5 | 40,000 (residents died out) | 1,205 / 1,423 / 77 | 1,406 / 1,449 / 43 | yes / yes / yes | pass |
| 7 | 39,000 (residents died out) | 1,401 / 1,454 / 748 | 1,424 / 1,426 / 1,327 | yes / yes / yes | pass, but not at t = 10 |

- With the t = 10 check it is 2 of 8. Of the four worlds that still held both kinds at 50,000, 1 passes.
- The passes are weak. In worlds 5 and 7 the "late residents" are the last remnant before extinction, with the loop still at the edge: there was no defence to answer. In world 0 the rivals gain 31 cells over the original against late residents, and have
  lost nearly everything against early ones (61 against 1,357).
- In world 3 the rivals did much worse than the original against the residents they had lived with, and died out soon after.
- Trying the code on experiment 12's worlds, their late rivals beat the original in 3 of 4 (by 120, 361 and 123 cells). That run had no S rivals to compare with, so it cannot say why.
- **What a miss could hide**: an answer slower than 20,000 epochs; one that shows only after 50 epochs, or only at high numbers; one carried by few cells of the sample; damaged mutants in the evolved samples (82-100% copy themselves for two
  generations alone, the original always). And S is a poor yardstick (next paragraph), so "beats S" says little.
- So there is no counter-move to trace, no change was put into the original by hand, and the R worlds were not run on to 70,000. **It is not an arms race.** Only one side is shown to move.

**What the rivals did instead (seen after the fact, then predicted and tested)**
- Left alone (S), the rivals became another program in **7 of 8 worlds**, in 6 of them by 32,000: the walk is halved from 8 to 4 (`[}}}}-]`), the program fits in 32 bytes, and it sits **twice** in each cell (6 of the 7 kept the rest of the code; world 2
  also swapped the roles of the two heads: `[}}}}-],[>}.]`). It never halts.
- With residents around it stayed rare: at most 7% of forward cells in any snapshot of the 8 R runs while at least 40 residents were left. In the 3 worlds where the residents had died out, it then took over (74-100% at 50,000).
- Predictions written before the snapshots of the 16 new futures were opened: never the majority while residents live, **held in 16 of 16 runs** (at most 4%); the majority at 50,000 where the residents were gone by 42,000, **held in 6 of 6**.
- Intervention (`doubled`): 40 copies of each S world's doubled program. Against early residents they end at 16-29 cells where the original reaches 814-1,414: worse in **7 of 7** worlds. Among rivals only they spread, from 40 to 107-389 cells in 100 epochs, in
  **6 of 7** by the 2 SE rule (world 1: 107, SE 35).
- So the same program, under the same law, evolves into something else depending on whether the other kind is there. Living alone rewards a form that cannot invade. The presence of residents keeps the original walk in place: that is selection against
  losing an ability, not a new one.

**Saved runs of experiment 12** (`saved`, exploratory, two worlds): in worlds 0 and 3 of `H_on`, 99-100% of the forward cells keep the original walk and copy loop at byte 20 in every snapshot to 50,000, and still write upward from byte 0. In nearly every snapshot the commonest program is still the
one that was planted. Copies got shorter, about 30 bytes instead of 37, which saves about 28 of 320 steps. No sign of an answer.

**Limits and failures**
- Experiment 12's "4 of 4" was the lucky end of this: the new worlds give 3 of 8 at the same epoch and 5 of 8 by 50,000. The defence is common, not certain.
- The rival is one program, written by Claude against experiment 12's residents. Another rival could fare differently.
- The first fallback for Test 2 did not foresee residents dying out, and the amendment came after Test 1 was read.
- `loop_at` measures one way of writing the loop. It matched 97-100% of mirrored cells in all R and N worlds at 36,000, but not in the exception above.
- Snapshots are 1,000 epochs apart, so "the loop moves, then the residents come back" cannot be ordered more finely than that.
- "Doubled" was defined after seeing it: both 32-byte halves of the cell hold the same instructions.
- **Arm N repeats experiment 12's main result** in 8 new worlds: 20,000 epochs under the disease, no extinction (1,475-1,585 live cells at the end) and no other way of copying takes hold. World 7 had up to 25 forward cells at once (35,400), more than
  experiment 12's 2; they did not last.
- In N's world 1, cells that copy nothing alone jump from about 80 to 750 at 49,970-50,080, fall back, and do it again at 51,380 (run on to 51,500, still high at the end). At 50,000 about half are scraps with one instruction or none, the rest mutants with a broken loop
  (`{{{.>]`) that keep a cell when they meet a copier but were not seen to gain one (3 programs, 6 partners, both orders). Such cells never match the disease. It looks like debris, not an escape, but it was not traced further.
- Skipped, because Test 2 failed: the hand-made transplant of a rival's change, and the runs to 70,000.

**In plain English, for a 45-second video**

We put two kinds of program in the same world. One had evolved there. The other was written by Claude. Each reproduces by writing itself over whatever it meets, and two of the same kind that meet both die. We did it in eight new worlds. Within a hundred steps Claude's kind was the
majority in all eight. In three worlds the old kind was wiped out. In five it came back, and in all five it came back with the part that does the copying moved away from the edge, where Claude's program hits first. Did Claude's program find an answer to that? Not that we can show.
When it had a world to itself it did change, into a half-size version packed in twice. That version is hopeless against the old kind, and it never took over while the old kind was alive.

The 3 strongest numbers:
1. 24 runs (8 worlds, 3 futures each): the old kind survived in 15 and was wiped out in 9. In all 15 the copy part had moved at least 12 bytes further in at some point; in the 9 it never moved more than 1.
2. Alone, Claude's program turned into the doubled one in 7 of 8 worlds. With the old kind alive it did so in 0 of 24 runs.
3. 40 copies became the majority of a world in 100 steps, in 8 of 8 worlds.

Don't say on camera:
- "The defence always works" or "it happened every time". 3 of 8 worlds by the rule set beforehand, 5 of 8 by the end.
- "They survived because they moved it." They came back with it moved. The test that shows a cause is from Day 6's worlds.
- "Claude's program fought back" or "it evolved an answer". 3 of 8, and the bar was three quarters.
- "Claude's program can't adapt." It was not shown to in 20,000 steps, in 8 worlds.
- "Arms race" or "open-ended evolution".
- "24 worlds". 8 worlds, 3 futures each.
- "They learned", "they decided", "they hid it". Programs with the copy part further in are the ones that were left.
- "Species" as a scientific claim. They are two kinds that copy in opposite directions; the project's own species count mostly reads them as one.
- "I wrote the rival." Claude did.
- "The old kind won." It lost three of eight worlds, and in four of the other five Claude's kind is still there.

## Synthesis

**Why dominant replicators converge (supported).** Under BFF's sequential schedule only the
first cell of a collision ever acts:
- 100% of detected copies go first → second;
- every pair of common genotypes is a coin flip in the assay.

So once any competent replicator exists, selection among replicators is neutral. Nothing can
favour defence, efficiency or new strategies, and the population drifts as a quasispecies around
the first winner. Death and free-space scarcity (the reaper) change how fast cells turn over,
not this neutrality.

**What the laws do, in terms of three ingredients:**
- **agency**: both partners act;
- **heredity**: copies stay intact;
- **contact**: live cells can affect each other.

| law | agency | heredity | contact | what happened |
|---|---|---|---|---|
| sequential BFF | no | yes (0.95) | yes | neutral drift, one species |
| + death | no | yes | yes | less diversity; reclaimed cells go to the commonest genotype |
| + copy into zeros + death (reaper) | no | yes (0.9) | no | Tierra-like turnover, 5–8× program diversity, all of it neutral |
| concurrent schedule | yes | **no (0.05–0.15)** | yes | mutual destruction, cloud of hybrids |
| concurrent reaper | yes | yes (0.98) | no | neutral; competes only for free space |
| + `zero` primitive (predation) | yes | yes | possible | predation never evolved in 10,000 epochs |
| energy + starvation | either | 0.83 into empty cells, 0.29 into occupied (run 6) | yes | cheaper copying (5–25×) and loop unrolling: **the only directional adaptation seen** |
| + background death 0.2 (exp. 8b, 9a) | yes | yes (0.69–0.83 for 50,000 epochs) | yes | selection on cost kept; streamlining, then stasis; no replicated directional adaptation (exp. 7) |
| + disease: identical pairs die (exp. 10) | yes | partly (0.39–0.69) | yes | no program above ~4% after the first few hundred epochs; constant turnover of disguises around one unchanged copy loop; the old winner returns when it stops |
| + disease: programs that copy the same way die (exp. 11) | yes | yes (0.90–0.96) | yes | a quarter fewer live cells; one extra write per byte passes as a new method in 4 of 4 runs (loophole); it fades when the disease stops |
| + disease: programs whose copies land the same way die (exp. 12) | yes | yes (0.99–1.00) | yes | 55% of normal live cells for 20,000 epochs; nobody finds another way to copy in 4 of 4 runs, though one exists |
| the same, with a hand-made forward copier added (exp. 12) | yes | not measured | yes | it spreads, then the residents move their copy loop inward in 4 of 4 runs and win back most or all of the world: **the first evolved answer to an opponent** (shown to be a defence in 3 of 4, lost again in 1) |
| the same in 8 new worlds (exp. 13) | yes | yes (0.82–0.99) | yes | the loop moves inward in 3 of 8 by epoch 36,000 and 5 of 8 by 50,000; in the other 3 the residents are wiped out. No answer by the rival is shown (3 of 8, bar 6 of 8) |

**Discoveries**
1. **The first-mover asymmetry** of sequential execution explains neutral convergence.
2. **The concurrent schedule creates genome-dependent interactions but destroys heredity.** Two
   pointers copying into each other's cells produce hybrids.
3. **Starvation produces directional adaptation:**
   - replicators that make one copy and stop, for 5–25× less energy than their ancestors
     (energy-free controls spin until the budget runs out);
   - a convergent loop-unrolling innovation that swept to about 80% of the population;
   - larger programs (up to 26 instructions against 10–12, possibly partly junk).

   This is the first case in this engine of evolution improving something beyond "copies at
   all".
4. **Two-phase life cycles recur:** mirror forms whose offspring is their reversal (experiments
   1 and 4). The interaction assay mistakes them for parasites, so assay output needs checking
   with a trace.
5. **Pressure alone did not produce a new way to copy; an opponent produced a defence** (experiment 12). Under a disease that
   only another way of copying escapes, 4 of 4 worlds stayed stuck for 20,000 epochs. Given a rival that copies the other way,
   4 of 4 moved their copy loop inward, away from where it strikes first (shown to be a defence in 3). It took rival and disease
   together: without the disease the same rival wiped out 3 of 4 worlds. In 8 new worlds (experiment 13) it was less certain:
   3 of 8 by the epoch of the test, 5 of 8 by the end, and in the other 3 the residents died out. Over 24 runs of those worlds
   the residents survived in 15, all with the loop moved at some point, and died out in 9, none with it moved.
6. **Company decides what a program turns into** (experiment 13). The same hand-written copier, under the same law, became a
   half-length program packed twice into each cell in 7 of 8 worlds of its own, and in 0 of 24 runs while residents were alive.
   The doubled form is far worse at invading residents (7 of 7 worlds). This was predicted before the runs that confirmed it.

**Not achieved.** No condition showed:
- coexisting species: the effective number never exceeded 1.92 and averaged 1.01 (experiments 0–5). In experiment 13 two kinds that
  copy in opposite directions share 4 of 8 worlds at 50,000, but the law kills like by like, which props up the rarer kind, and one
  of the two was put there by hand. The species measure reads them as about one (1.00–1.13);
- confirmed parasitism or symbiosis;
- an arms race (no time-shift trend; one evolved defence against a hand-made rival in experiments 12 and 13; a
  counter-move by the rival was looked for in 8 worlds and not shown);
- open-ended growth of complexity.

**Instrument failures** caught and corrected, kept here so they are not repeated:
- **Position-sensitive genotypes** inflated diversity about tenfold.
- **Window-overlap species** split respacings of one program.
- **A 4-mer-based assay** credited hybrids to their parent. It produced a false "ancestors beat
  descendants" time shift and a false anti-correlation with spread.
- **The detector misses sparse programs.** A dominant sparse replicator was invisible to the
  life detector and the `live` count (experiment 1, run 2).
- **Assay payoff does not predict spread** (r ≈ 0). Pairwise duels describe interactions, not
  fitness.

## Next experiments, ranked

Status 2026-12-17: items 1–3 below were run as experiments 6–9a. Starvation alone decays into L (free space lost to a
selected frugal genotype); local income did not prevent it; background death holds heredity but evolution then stalls.
The project ended with experiment 13; open questions are in `HANDOFF.md`.

1. **Start from the energy regime that adapts.** Concurrent schedule, regen 2,048 or 3,072,
   starvation. Run longer (50,000+ epochs), at larger scale, and on a grid. Then:
   - snapshot, and track `{.>{.>`-style innovations and the size of programs over time;
   - measure fitness by invasion rather than duels: seed a past genotype into a present
     population and check whether it spreads.

   That separates real adaptation from drift and could show an arms race if one starts.
2. **Make energy local.** Starvation selects for efficiency, but income is the same everywhere.
   A per-site resource that regenerates slowly and is depleted by execution would make energy a
   spatial resource. That allows niches (rich and poor patches) and could support species
   coexistence, which no law here produced.
3. **Explain the bistability of the energy runs.** The concurrent runs fall into either a
   high-turnover state with heredity or a low-turnover state without it. Finding what decides
   the basin (early takeover, the founding genotype) would let a run be steered into the
   productive regime without changing the laws.
4. **Predation needs longer runs or a higher mutation rate.** A `[_>]` clearing loop paired with
   a copy loop is a multi-step innovation. Seeding one hand-written predator would show whether
   predation can persist at all, before waiting for it to evolve.
5. **Copy errors.** All variation here comes from background mutation, applied to every cell.
   Errors made during copying would tie mutation to reproduction, as in biology. That needs a
   seeded random source inside the machine, derived per collision so runs stay deterministic.
