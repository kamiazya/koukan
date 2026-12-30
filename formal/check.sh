#!/usr/bin/env bash
# Checks the proofs, what they rest on, and that the file for the Rust tests is the one the model writes. Needs Lean
# (lean-toolchain names the version). The checks of the library itself, ../check.sh, do not need it.
set -euo pipefail
cd "$(dirname "$0")"
# A `sorry` is a warning, and so fails. KoukanFormal/Axioms.lean fails if a theorem rests on another axiom
lake build --wfail
# The kernel looks at the proofs once more. A proof can be built with that step left out, and shows no axiom for it. One
# thread: with several, leanchecker of this version sometimes crashed (exit code 139), which says nothing about the proofs
LEAN_NUM_THREADS=1 lake env leanchecker KoukanFormal
bash generate.sh | diff - ../crates/koukan-nature/tests/water-model.txt
echo "formal: ok"
