#!/usr/bin/env bash
# Reproduces docs/research/km-large-q.md. Usage: bash research/km-large-q/run.sh STEP...
# STEP: python (every numpy phase), rust PART, gpu PART, time; PART: dom, x or e.
# SCRATCH (default /tmp/km-large-q) holds the binary vectors and the diff records (not kept in the
# repository); CARGO_TARGET_DIR is honoured. Needs Python 3 with numpy, Rust 1.97.1 and, for gpu,
# the Vulkan loader and Mesa lavapipe (LVP_ICD overrides the ICD path, as in check.sh).
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
crate=$here/../../crates/generated
out=$here/results
scratch=${SCRATCH:-/tmp/km-large-q}
mkdir -p "$scratch"
export MALLOC_ARENA_MAX=2
py() { python3 -I "$here/measure.py" "$out" "$@"; }
cargo_test() { (cd "$crate" && cargo +1.97.1 test --release --locked --offline -j3 "$@"); }

for step in "$@"; do
  case "$step" in
    python)
      py controls
      py check
      py sweep V2 V4 N V1 V3 T
      py boundaries
      py assemble
      py special
      py check-printed
      py f-vs-f2
      python3 -I "$here/tables.py" "$out" > "$out/tables.md"
      ;;
    rust:dom|rust:x)
      part=${step#rust:}
      py vectors "$scratch/v-$part.bin" "$part"
      KM_LARGE_Q_VECTORS="$scratch/v-$part.bin" KM_LARGE_Q_COUNTS="$scratch/cpu-$part.diff.counts" \
        KM_LARGE_Q_DIFFS="$scratch/cpu-$part.diff" \
        cargo_test --test km_large_q cross_check_vectors -- --ignored --nocapture 2>&1 | tee "$out/rust-$part.log" | tail -n 5
      py crosscheck "$scratch/v-$part.bin" "$scratch/cpu-$part.diff" cpu "$part"
      py unselected "$scratch/v-$part.bin" "$part"
      ;;
    rust:e)
      py vectors "$scratch/v" e
      KM_LARGE_Q_VECTORS="$scratch/v" \
        cargo_test --test km_large_q cross_check_pg_body_samples -- --ignored --nocapture 2>&1 | tee "$out/rust-e.log" | tail -n 5
      rm -f "$scratch/v.e"
      ;;
    gpu:dom|gpu:x)
      part=${step#gpu:}
      [ -f "$scratch/v-$part.bin" ] || py vectors "$scratch/v-$part.bin" "$part"
      icd="${LVP_ICD:-/usr/share/vulkan/icd.d/lvp_icd.json}"
      export VK_DRIVER_FILES="$icd" VK_ICD_FILENAMES="$icd"
      KM_LARGE_Q_VECTORS="$scratch/v-$part.bin" KM_LARGE_Q_GPU_COUNTS="$scratch/gpu-$part.diff.counts" \
        KM_LARGE_Q_GPU_DIFFS="$scratch/gpu-$part.diff" KM_LARGE_Q_WGSL="$scratch/km_large_q.wgsl" \
        cargo_test --features gpu-test --test km_large_q_gpu -- --ignored --nocapture 2>&1 | tee "$out/gpu-$part.log" | tail -n 5
      py crosscheck "$scratch/v-$part.bin" "$scratch/gpu-$part.diff" gpu "$part"
      py gpu-a-factored "$scratch/v-$part.bin" "$scratch/gpu-$part.diff" "$part"
      ;;
    time)
      KM_LARGE_Q_TIMING="$out/cpu-time.tsv" \
        cargo_test --test km_large_q_time -- --ignored --nocapture --test-threads 1 2>&1 | tee "$out/cpu-time.log" | tail -n 3
      ;;
    *) echo "unknown step: $step" >&2; exit 2 ;;
  esac
done
