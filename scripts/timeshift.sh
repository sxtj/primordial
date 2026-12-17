#!/bin/sh
# Invasion time-shift matrix (Experiment 7): every source snapshot of RUN into each PRESENT snapshot.
# usage: scripts/timeshift.sh BIN RUN OUT "PRESENT..." "SOURCE..." [THREADS] [COPIES]
# Env E = epochs per invasion (default 100). One CSV per (present, source) pair in OUT; pairs already done are skipped, so reruns resume.
B=$1 R=$2 O=$3 P=$4 S=$5 T=${6:-2} C=${7:-}
mkdir -p "$O"
for p in $P; do
  for s in $p $S; do
    o=$O/p${p}_s${s}.csv
    [ -f "$o" ] && continue
    $B invade $R/snap_$(printf %07d $p).bin --from $R/snap_$(printf %07d $s).bin --top 3 --reps 16 --epochs ${E:-100} \
      --every 10 --threads $T ${C:+--copies $C} --out $o.tmp 2> $O/p${p}_s${s}.log && mv $o.tmp $o
  done
done
