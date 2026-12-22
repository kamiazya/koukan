#!/usr/bin/env bash
# Reproduces the numbers of docs/research/reflectance-error-measures.md.
#
#     bash run.sh OUT         CPU only (rustc and python3, two threads)
#     bash run.sh OUT --gpu   also the comparison on a Vulkan adapter; VK_DRIVER_FILES selects it
#
# OUT receives the tables (*.md) and the working files. Every phase stops on the first error.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
[ $# -ge 1 ] || { echo "usage: run.sh OUT [--gpu]" >&2; exit 2; }
mkdir -p "$1"
out="$(cd "$1" && pwd)"

python3 -I "$here/oracle.py" thresholds "$out/thresholds.tsv"
cmp "$out/thresholds.tsv" "$here/results/thresholds.tsv"
rustc --edition 2021 -O -D warnings -o "$out/measure" "$here/measure.rs"

for phase in controls gains q paths explore; do
  "$out/measure" "$phase" "$out/thresholds.tsv" "$out"
done

for f in check-q check-paths; do
  python3 -I "$here/oracle.py" check "$out/$f.txt"
done | tee "$out/check.txt"
# Control: one code changed in the first line must be reported.
awk 'NR == 1 { $5 += 1 } NR <= 100' "$out/check-q.txt" > "$out/check-broken.txt"
if python3 -I "$here/oracle.py" check "$out/check-broken.txt" > "$out/check-broken.log"; then
  echo "the check accepted a changed line" >&2
  exit 1
fi
echo "control: the changed line was reported" | tee -a "$out/check.txt"

if [ "${2:-}" = --gpu ]; then
  "$out/measure" gpu-inputs "$out/thresholds.tsv" "$out"
  (cd "$here/../../crates/generated" && REFLECTANCE_MEASURES_DIR="$out" cargo test --release \
    --offline --locked --features gpu-test --test reflectance_measures_gpu -- --ignored --nocapture) \
    | tee "$out/gpu.log"
  "$out/measure" gpu "$out/thresholds.tsv" "$out"
fi
