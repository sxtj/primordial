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

**Not achieved.** No condition showed:
- coexisting species: the effective number never exceeded 1.92 and averaged 1.01;
- confirmed parasitism or symbiosis;
- an arms race (no time-shift trend);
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
