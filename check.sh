#!/usr/bin/env bash
# Runs the checks of this repository. Usage: bash check.sh [--no-gpu] [STEP...]
#
# Without STEP, runs every step in this order (all but the GPU steps with --no-gpu):
#
#   lean     Builds the proofs (lean/) and prints their axioms; fails on sorryAx, and on
#            Lean.ofReduceBool or a native_decide axiom (<theorem>._native.*) in a theorem
#            that does not use bv_decide or native_decide (the
#            list below; each must be printed by lean/Axioms.lean).
#   energy   The package lean/energy (the stability of the exact water step, mathlib): fetches
#            the mathlib build cache, builds it and prints its axioms; fails on any axiom but
#            propext, Classical.choice and Quot.sound.
#   km-real  The package lean/km-real (the Kubelka–Munk reflectance over the real numbers,
#            mathlib): as energy, with every theorem that Axioms.lean prints.
#   gen      Regenerates the outputs into out/gen and fails if they differ from
#            crates/generated, including cost.json (the static cost of the functions on words);
#            compares, both ways, the generator's commands, lean/gen.sh, the generated files in
#            crates/generated and this script's lists of them; negative controls: a copy of each
#            with one row omitted, and a stray generated file, must fail that comparison.
#            Negative control: a copy of cost.json with one count changed must differ. The
#            manifests record the evidentc commit of lean/lake-manifest.json; negative controls:
#            the generator must record another commit there, and fail without the file.
#   naga     Validates the WESL modules with naga, and the hand copies of the original sumi line,
#            colour helpers, brush stroke, stroke marks, tone steps, pond reflection and pigment
#            mixing (crates/generated/tests/sumi_original.wgsl, color_original.wgsl,
#            brush_original.wgsl, marks_original.wgsl after the two it imports, print_original.wgsl,
#            pond_original.wgsl after color_original.wgsl, pigment_original.wgsl); then counts the
#            operations of both with naga (tests/wgsl_cost.rs, feature wgsl-cost) and fails if
#            crates/generated/wgsl-cost.json differs; negative control: a copy of wgsl-cost.json
#            with one count changed must differ.
#   cpu      cargo test --release with -D warnings: the generated code against the original
#            (crates/original) and the vectors of the Lean model; the sky and water tests also in
#            the debug profile (the original's sky coefficients depend on the optimization level).
#   cpu-neg  CPU negative controls: copies of the crate, each with one change to a generated
#            file, must fail the CPU test.
#   gpu      The GPU test on Mesa lavapipe.
#   gpu-neg  GPU negative controls on Mesa lavapipe: copies of the WESL modules, each with one
#            change, must make the GPU test fail, with mismatches only in the expected kernels.
#   speed    Speed of the generated code against the original: on the CPU (cargo bench) and,
#            unless --no-gpu, the sumi ink, the colour helpers, the brush stroke and the stroke marks
#            on lavapipe. Writes the Markdown table to
#            out/speed.md. A measurement, not a check: it fails only if it cannot run.
#
# Needs: elan (the Lean of lean/lean-toolchain), Rust 1.97.1, naga-cli 30.0.2, the crates of
# crates/generated/Cargo.lock in the cargo cache (cargo fetch --locked; cargo runs with
# --offline), for energy and km-real the network (the mathlib cache), and for the GPU steps the Vulkan
# loader and lavapipe (LVP_ICD overrides the ICD path).
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.elan/bin:$PATH"
export RUSTUP_TOOLCHAIN=1.97.1
gpu=1
steps=()
for a in "$@"; do
  case "$a" in
    --no-gpu) gpu=0 ;;
    lean|energy|km-real|gen|naga|cpu|cpu-neg|gpu|gpu-neg|speed) steps+=("$a") ;;
    *) echo "unknown argument: $a" >&2; exit 2 ;;
  esac
done
if [ "${#steps[@]}" = 0 ]; then
  steps=(lean energy km-real gen naga cpu cpu-neg)
  [ "$gpu" = 1 ] && steps+=(gpu gpu-neg)
  steps+=(speed)
fi
mkdir -p out
# Keep the cargo target directories (out/target*) between runs; remove everything else.
find out -mindepth 1 -maxdepth 1 ! -name 'target*' -exec rm -rf {} +

lavapipe() {
  icd="${LVP_ICD:-/usr/share/vulkan/icd.d/lvp_icd.json}"
  [ -f "$icd" ] || { echo "lavapipe ICD not found: $icd" >&2; exit 2; }
  export VK_DRIVER_FILES="$icd" VK_ICD_FILENAMES="$icd"
}

step_lean() {
  echo "== proofs and axioms"
  # Grading (about 10 GiB), EnvelopePond (about 10 GiB) and Marks (about 7 GiB), measured when the
  # project built on Lean v4.19.0 and not since, are the heaviest modules, all from the kernel
  # checking evidentc's F32Program.checked. Lake builds independent modules in parallel and has
  # no job limit, so any two of them together exceed a 16 GiB runner; build Grading, then
  # EnvelopePond, first so that no two of them run at once.
  (cd lean && lake build KoukanEvident.Grading && lake build KoukanEvident.EnvelopePond && lake build)
  (cd lean && lake env lean Axioms.lean) > out/axioms.txt 2>&1
  cat out/axioms.txt
  if grep -q sorryAx out/axioms.txt; then echo "sorryAx found" >&2; exit 1; fi
  # Theorems that must not depend on Lean.ofReduceBool (no bv_decide on their path).
  for t in Evidentc.Ir.Program.toRust_eval Evidentc.Ir.Program.toWgsl_eval \
    Evidentc.Ir.Program.toWgsl_noConstArith \
    KoukanEvident.mix32Program_eval \
    Evidentc.Ir.U64.Pair.eval_add Evidentc.Ir.U64.Pair.eval_mul Evidentc.Ir.U64.Pair.eval_shr \
    Evidentc.Ir.U64.Pair.eval_shl KoukanEvident.xorShr_eq_zero KoukanEvident.eq_zero_of_lo_hi \
    Evidentc.Ir.U64.Pair.eval_xor Evidentc.Ir.U64.Pair.eval_hi Evidentc.Ir.U64.Pair.eval_lo \
    Evidentc.Ir.U64.execStmts_pairDecl KoukanEvident.hi_eq KoukanEvident.hi_xor_shr \
    KoukanEvident.lo_xor_shl KoukanEvident.rawSeedState_ne_zero KoukanEvident.mix64_eq_zero \
    KoukanEvident.seedState_eq_raw KoukanEvident.mixBody_exec KoukanEvident.mixLo_tail \
    KoukanEvident.mixHi_tail KoukanEvident.unitOf_tail KoukanEvident.seedS0Program_eval \
    KoukanEvident.seedS1Program_eval KoukanEvident.seedS2Program_eval KoukanEvident.seedS3Program_eval \
    KoukanEvident.mixLoProgram_eval KoukanEvident.mixHiProgram_eval KoukanEvident.unitOfProgram_eval \
    KoukanEvident.xorshift64LoProgram_eval KoukanEvident.xorshift64HiProgram_eval \
    KoukanEvident.seedS0Rust_eval KoukanEvident.seedS3Wgsl_eval KoukanEvident.mixHiWgsl_eval \
    KoukanEvident.unitOfRust_eval KoukanEvident.xorshift64HiWgsl_eval \
    KoukanEvident.nextS0Program_eval KoukanEvident.nextS1Program_eval KoukanEvident.nextS2Program_eval \
    KoukanEvident.nextS3Program_eval KoukanEvident.outputProgram_eval \
    KoukanEvident.xorshift32Program_eval KoukanEvident.nextS0Rust_eval KoukanEvident.nextS0Wgsl_eval \
    KoukanEvident.nextS3Rust_eval KoukanEvident.nextS3Wgsl_eval KoukanEvident.outputRust_eval \
    KoukanEvident.outputWgsl_eval KoukanEvident.mix32Rust_eval KoukanEvident.mix32Wgsl_eval \
    KoukanEvident.Sky.skyPrograms_checked KoukanEvident.Sky.bandProgram_eval \
    KoukanEvident.Sky.nmProgram_eval KoukanEvident.Sky.bandRust_evalF32 KoukanEvident.Sky.bandWgsl_evalF32 \
    KoukanEvident.Sky.nmRust_evalF32 KoukanEvident.Sky.nmWgsl_evalF32 KoukanEvident.Sky.skyWgsl_noConstArith \
    KoukanEvident.F32.f32Programs_checked KoukanEvident.F32.unitProgram_evalWith \
    KoukanEvident.F32.signedProgram_evalWith KoukanEvident.F32.unitOfF32Program_evalWith \
    KoukanEvident.F32.unitRust_evalF32 KoukanEvident.F32.unitWgsl_evalF32 \
    KoukanEvident.F32.signedRust_evalF32 KoukanEvident.F32.signedWgsl_evalF32 \
    KoukanEvident.F32.unitOfF32Rust_evalF32 KoukanEvident.F32.unitOfF32Wgsl_evalF32 \
    KoukanEvident.F32.f32Wgsl_noConstArith KoukanEvident.F32.roundMag_int \
    KoukanEvident.F32.exactRat_mul KoukanEvident.F32.unit_exact KoukanEvident.F32.unit_value \
    KoukanEvident.F32.signed_exact KoukanEvident.F32.signed_value KoukanEvident.F32.signed_half \
    KoukanEvident.F32.unitOf_exact KoukanEvident.F32.unitOf_value \
    KoukanEvident.F32.unitOfNumerator_lt KoukanEvident.F32.unitF32_rounding \
    KoukanEvident.F32.signedF32_rounding KoukanEvident.F32.unitOfF32_rounding \
    KoukanEvident.F32.f32Asts_rounding \
    KoukanEvident.Water.program_runWith KoukanEvident.Water.side_checked \
    KoukanEvident.Water.stepRust_next KoukanEvident.Water.stepWgsl_next \
    Evidentc.Ir.ArrayProgram.rewrite_eval Evidentc.Ir.ArrayProgram.rewrite_checked \
    Evidentc.Ir.ArrayProgram.toRust_eval Evidentc.Ir.ArrayProgram.toWgsl_eval \
    Evidentc.Ir.ArrayProgram.toWgsl_noConstArith KoukanEvident.mixBodyN_exec KoukanEvident.mixOut_eval \
    KoukanEvident.seedWordsSource_eval KoukanEvident.mixWordsSource_eval \
    KoukanEvident.xorshift64WordsSource_eval KoukanEvident.arraySources_checked \
    KoukanEvident.arrayPrograms_checked KoukanEvident.seedWordsProgram_eval \
    KoukanEvident.mixWordsProgram_eval KoukanEvident.xorshift64WordsProgram_eval \
    KoukanEvident.seedWordsRust_eval KoukanEvident.seedWordsWgsl_eval KoukanEvident.mixWordsRust_eval \
    KoukanEvident.mixWordsWgsl_eval KoukanEvident.xorshift64WordsRust_eval \
    KoukanEvident.xorshift64WordsWgsl_eval KoukanEvident.arrayWgsl_noConstArith \
    Evidentc.Ir.Exp.program_evalWith KoukanEvident.Sumi.programs_checked KoukanEvident.Sumi.program_checked \
    KoukanEvident.Sumi.program_evalWith KoukanEvident.Sumi.program_eval KoukanEvident.Sumi.rust_evalF32 \
    KoukanEvident.Sumi.wgsl_evalF32 KoukanEvident.Sumi.wgsl_noConstArith \
    KoukanEvident.Sumi.ink_of_within KoukanEvident.Sumi.ink_of_not_above KoukanEvident.Sumi.exp_limits \
    KoukanEvident.Sumi.ink_zero_below KoukanEvident.Sumi.ink_of_nan KoukanEvident.Sumi.notNeg_ofNat \
    KoukanEvident.Sumi.mul_notNeg KoukanEvident.Sumi.ink_not_negative \
    KoukanEvident.Color.programs_checked KoukanEvident.Color.program_checked \
    KoukanEvident.Color.oklabLProgram_evalWith KoukanEvident.Color.oklabAProgram_evalWith \
    KoukanEvident.Color.oklabBProgram_evalWith KoukanEvident.Color.fromOklabRProgram_evalWith \
    KoukanEvident.Color.fromOklabGProgram_evalWith KoukanEvident.Color.fromOklabBProgram_evalWith \
    KoukanEvident.Color.lumaProgram_evalWith KoukanEvident.Color.hashProgram_evalWith \
    KoukanEvident.Color.noiseProgram_evalWith KoukanEvident.Color.cbrtProgram_evalWith \
    KoukanEvident.Color.rust_evalF32 KoukanEvident.Color.wgsl_evalF32 KoukanEvident.Color.wgsl_noConstArith \
    KoukanEvident.Color.fromOklab_not_negative KoukanEvident.Color.cbrt_of_not_pos \
    KoukanEvident.Color.maxZero_not_lt KoukanEvident.Color.rne_zero_not_lt \
    KoukanEvident.Brush.programs_checked KoukanEvident.Brush.program_checked \
    KoukanEvident.Brush.liftProgram_evalWith KoukanEvident.Brush.widthProgram_evalWith \
    KoukanEvident.Brush.rust_evalF32 KoukanEvident.Brush.wgsl_evalF32 KoukanEvident.Brush.wgsl_noConstArith \
    KoukanEvident.Brush.clamp01_cases \
    KoukanEvident.Grading.programs_checked KoukanEvident.Grading.gradingInProgram_evalWith \
    KoukanEvident.Grading.gradingOutProgram_evalWith KoukanEvident.Grading.whiteBalanceProgram_evalWith \
    KoukanEvident.Grading.vMidProgram_evalWith KoukanEvident.Grading.vRadiusProgram_evalWith \
    KoukanEvident.Grading.vAspectProgram_evalWith KoukanEvident.Grading.rust_evalF32 \
    KoukanEvident.Grading.wgsl_evalF32 KoukanEvident.Grading.wgsl_noConstArith \
    KoukanEvident.Grading.gradingK_of_unordered KoukanEvident.Grading.gradingIn_of_above \
    KoukanEvident.Grading.gradingIn_of_below KoukanEvident.Grading.gradingIn_of_unordered \
    KoukanEvident.Grading.gradingIn_unordered \
    KoukanEvident.Grading.vRadius_of_not_neg KoukanEvident.Grading.vRadius_of_neg \
    KoukanEvident.Grading.vRadius_of_not_lt_half KoukanEvident.Grading.lt_asymm \
    KoukanEvident.Grading.vRadius_of_nonneg KoukanEvident.Grading.vRadius_of_lt_zero \
    KoukanEvident.Grading.vRadius_of_above_one KoukanEvident.Grading.vRadius_of_nan \
    KoukanEvident.Marks.bend_checked KoukanEvident.Marks.split_checked KoukanEvident.Marks.outline_checked \
    KoukanEvident.Marks.along_checked KoukanEvident.Marks.exponent_checked KoukanEvident.Marks.startHeap_checked \
    KoukanEvident.Marks.endHeap_checked KoukanEvident.Marks.phase_checked KoukanEvident.Marks.compose_checked \
    KoukanEvident.Marks.programs_checked KoukanEvident.Marks.program_checked \
    KoukanEvident.Marks.bendProgram_evalWith KoukanEvident.Marks.splitProgram_evalWith \
    KoukanEvident.Marks.outlineProgram_evalWith KoukanEvident.Marks.alongProgram_evalWith \
    KoukanEvident.Marks.exponentProgram_evalWith KoukanEvident.Marks.phaseProgram_evalWith \
    KoukanEvident.Marks.composeProgram_evalWith KoukanEvident.Marks.heap_chain \
    KoukanEvident.Marks.startHeapProgram_evalWith KoukanEvident.Marks.endHeapProgram_evalWith \
    KoukanEvident.Marks.rust_evalF32 KoukanEvident.Marks.wgsl_evalF32 KoukanEvident.Marks.wgsl_noConstArith \
    KoukanEvident.Marks.absR_cases KoukanEvident.Marks.step_edge_bits \
    KoukanEvident.PrintSteps.programs_checked KoukanEvident.PrintSteps.program_checked \
    KoukanEvident.PrintSteps.program_evalWith KoukanEvident.PrintSteps.rust_evalF32 \
    KoukanEvident.PrintSteps.wgsl_evalF32 KoukanEvident.PrintSteps.wgsl_noConstArith \
    KoukanEvident.EnvelopePond.programs_checked KoukanEvident.EnvelopePond.program_checked \
    KoukanEvident.EnvelopePond.rProgram_evalWith KoukanEvident.EnvelopePond.gProgram_evalWith \
    KoukanEvident.EnvelopePond.bProgram_evalWith KoukanEvident.EnvelopePond.rust_evalF32 \
    KoukanEvident.EnvelopePond.wgsl_evalF32 KoukanEvident.EnvelopePond.wgsl_noConstArith \
    KoukanEvident.EnvelopePond.not_negative \
    KoukanEvident.EnvelopePond.floorY_of_kept KoukanEvident.EnvelopePond.floorY_of_low \
    KoukanEvident.EnvelopePond.pond_of_floorY KoukanEvident.EnvelopePond.lt_asymm \
    KoukanEvident.EnvelopePond.pond_kept_of_le_half KoukanEvident.EnvelopePond.pond_kept_of_neg \
    KoukanEvident.EnvelopePond.floorY_floor KoukanEvident.EnvelopePond.pond_floor_of_low \
    KoukanEvident.EnvelopePond.pond_floor_of_nan \
    KoukanEvident.Pigment.programs_checked KoukanEvident.Pigment.program_checked \
    KoukanEvident.Pigment.ksProgram_evalWith KoukanEvident.Pigment.kmRProgram_evalWith \
    KoukanEvident.Pigment.kmGProgram_evalWith KoukanEvident.Pigment.kmBProgram_evalWith \
    KoukanEvident.Pigment.bodyProgram_evalWith KoukanEvident.Pigment.rust_evalF32 \
    KoukanEvident.Pigment.wgsl_evalF32 KoukanEvident.Pigment.wgsl_noConstArith \
    KoukanEvident.Pigment.scale_of_unordered_first KoukanEvident.Pigment.scale_of_unordered_last \
    KoukanEvident.Pigment.kmStableRProgram_evalWith KoukanEvident.Pigment.kmStableGProgram_evalWith \
    KoukanEvident.Pigment.kmStableBProgram_evalWith KoukanEvident.Pigment.bodyStableProgram_evalWith \
    KoukanEvident.Pigment.stable_edges KoukanEvident.Pigment.stable_counterexample; do
    grep -qE "'$t' (depends on axioms|does not depend on any axioms)" out/axioms.txt \
      || { echo "$t is not printed by Axioms.lean" >&2; exit 1; }
    # From Lean v4.36, native_decide prints an auxiliary axiom <theorem>._native.native_decide.ax_*
    # in place of Lean.ofReduceBool; both are the trust in the compiler that these theorems exclude.
    # The printed list may span several lines, so the theorem's whole entry is read.
    if awk -v t="'$t'" '$1 == t { on = 1 } on { print } on && /\]/ { exit }' out/axioms.txt \
        | grep -E 'ofReduceBool|\._native\.'; then
      echo "$t unexpectedly depends on Lean.ofReduceBool or a native_decide axiom" >&2; exit 1
    fi
  done
}

step_energy() {
  echo "== lean/energy (mathlib): stability of the exact water step"
  (cd lean/energy && lake exe cache get > /dev/null && lake build && lake env lean Axioms.lean) > out/energy-axioms.txt 2>&1 \
    || { cat out/energy-axioms.txt; echo "lean/energy failed" >&2; exit 1; }
  grep 'depends on axioms' out/energy-axioms.txt
  [ "$(grep -c 'depends on axioms' out/energy-axioms.txt)" = 6 ] || { echo "expected 6 energy theorems" >&2; exit 1; }
  if grep 'depends on axioms' out/energy-axioms.txt | grep -v 'axioms: \[propext, Classical.choice, Quot.sound\]$'; then
    echo "an energy theorem depends on another axiom" >&2; exit 1
  fi
}

step_km_real() {
  echo "== lean/km-real (mathlib): the Kubelka–Munk reflectance over the reals"
  (cd lean/km-real && lake exe cache get > /dev/null && lake build && lake env lean Axioms.lean) \
    > out/km-real-axioms.txt 2>&1 \
    || { cat out/km-real-axioms.txt; echo "lean/km-real failed" >&2; exit 1; }
  grep 'depends on axioms' out/km-real-axioms.txt
  local n
  n=$(grep -c '^#print axioms' lean/km-real/Axioms.lean)
  [ "$(grep -cE 'depends on axioms|does not depend on any axioms' out/km-real-axioms.txt)" = "$n" ] \
    || { echo "expected $n km-real theorems" >&2; exit 1; }
  # Any subset of the three standard axioms is allowed; anything else (sorryAx included) fails.
  if grep 'depends on axioms' out/km-real-axioms.txt | sed 's/.*depends on axioms: \[\(.*\)\]$/\1/' \
      | tr ',' '\n' | tr -d ' ' | grep -vxE 'propext|Classical\.choice|Quot\.sound'; then
    echo "a km-real theorem depends on another axiom" >&2; exit 1
  fi
}

# The generated files that step_gen compares, the manifest commands of its evidentc negative
# controls, and the generated WESL modules that step_naga validates. step_gen checks each list
# against the generator's command table, lean/gen.sh and crates/generated (lists_agree).
gen_files="src/lib.rs src/rng.wesl manifest.json tests/vectors.txt cost.json
  src/sky.rs src/sky.wesl sky-manifest.json tests/sky-vectors.txt
  src/water.rs src/water.wesl water-manifest.json tests/water-vectors.txt
  src/sumi.rs src/sumi.wesl sumi-manifest.json tests/sumi-vectors.txt
  src/color.rs src/color.wesl color-manifest.json tests/color-vectors.txt
  src/brush.rs src/brush.wesl brush-manifest.json tests/brush-vectors.txt
  src/grading.rs src/grading.wesl grading-manifest.json tests/grading-vectors.txt
  src/marks.rs src/marks.wesl marks-manifest.json tests/marks-vectors.txt
  src/print.rs src/print.wesl print-manifest.json tests/print-vectors.txt
  src/pond.rs src/pond.wesl pond-manifest.json tests/pond-vectors.txt
  src/pigment.rs src/pigment.wesl pigment-manifest.json tests/pigment-vectors.txt"
manifest_cmds="manifest sky-manifest water-manifest sumi-manifest color-manifest brush-manifest
  grading-manifest marks-manifest print-manifest pond-manifest pigment-manifest"
naga_wesl="src/rng.wesl src/sky.wesl src/water.wesl src/sumi.wesl src/color.wesl src/brush.wesl
  src/grading.wesl src/marks.wesl src/print.wesl src/pond.wesl src/pigment.wesl"

# same_set NAME_A FILE_A NAME_B FILE_B: prints each line that is in one file and not the other;
# fails if there is one.
same_set() {
  local a b
  a=$(LC_ALL=C comm -23 <(LC_ALL=C sort -u "$2") <(LC_ALL=C sort -u "$4"))
  b=$(LC_ALL=C comm -13 <(LC_ALL=C sort -u "$2") <(LC_ALL=C sort -u "$4"))
  if [ -n "$a" ]; then printf '%s\n' "$a" | sed "s|^|in $1, not in $3: |" >&2; fi
  if [ -n "$b" ]; then printf '%s\n' "$b" | sed "s|^|in $3, not in $1: |" >&2; fi
  [ -z "$a$b" ]
}

# lists_agree USAGE GEN_SH TREE GEN_FILES MANIFEST_CMDS NAGA_WESL: compares, in both directions,
# the command names of the generator's usage message (file USAGE, printed from the table it
# dispatches on) with the commands of GEN_SH; the files GEN_SH writes with the generated files
# under TREE (src/*, *manifest.json, cost.json, tests/*vectors.txt) and with GEN_FILES; the
# manifest commands of the usage message with MANIFEST_CMDS; and the WESL modules under TREE
# with NAGA_WESL. Prints every difference and fails if there is one. Called in a condition by
# the negative controls, so it does not rely on set -e.
lists_agree() {
  local d=out/lists ok=0
  mkdir -p "$d"
  sed -n 's/^usage: generate (\(.*\))$/\1/p' "$1" | tr '|' '\n' | tr -d ' ' | sed '/^$/d' > "$d/generator"
  if [ ! -s "$d/generator" ]; then echo "lists: no usage message in $1" >&2; return 1; fi
  grep 'lake exe generate' "$2" > "$d/gen-sh-lines"
  sed -n 's/^lake exe generate \([^ ]*\) > "\$dir\/\([^"]*\)"$/\1 \2/p' "$d/gen-sh-lines" > "$d/gen-sh"
  if [ "$(wc -l < "$d/gen-sh-lines")" != "$(wc -l < "$d/gen-sh")" ]; then
    echo "lists: a generate line of gen.sh is not of the form: lake exe generate CMD > \"\$dir/PATH\"" >&2; ok=1
  fi
  cut -d' ' -f1 "$d/gen-sh" > "$d/gen-sh-commands"
  cut -d' ' -f2 "$d/gen-sh" > "$d/gen-sh-files"
  { (cd "$3" && find src -type f && find . -maxdepth 1 -type f \( -name '*manifest.json' -o -name cost.json \) \
      && find tests -maxdepth 1 -type f -name '*vectors.txt') || echo "lists: cannot list $3" >&2; } \
    | sed 's|^\./||' > "$d/tree"
  printf '%s\n' $4 > "$d/gen-files"
  grep 'manifest$' "$d/generator" > "$d/generator-manifests"
  printf '%s\n' $5 > "$d/manifest-cmds"
  grep '^src/.*\.wesl$' "$d/tree" > "$d/tree-wesl"
  printf '%s\n' $6 > "$d/naga-wesl"
  same_set "the generator's usage message" "$d/generator" "gen.sh" "$d/gen-sh-commands" || ok=1
  same_set "gen.sh" "$d/gen-sh-files" "crates/generated" "$d/tree" || ok=1
  same_set "gen.sh" "$d/gen-sh-files" "check.sh's gen_files" "$d/gen-files" || ok=1
  same_set "the generator's manifest commands" "$d/generator-manifests" "check.sh's manifest_cmds" "$d/manifest-cmds" || ok=1
  same_set "crates/generated's WESL" "$d/tree-wesl" "check.sh's naga_wesl" "$d/naga-wesl" || ok=1
  return "$ok"
}

# lists_control NAME MESSAGE ARGS...: lists_agree ARGS... must fail and print MESSAGE.
lists_control() {
  local name="$1" want="$2"
  shift 2
  if lists_agree "$@" 2> out/lists/neg-err.txt; then
    echo "lists negative control ($name): the omission was not detected" >&2; exit 1
  fi
  grep -qF "$want" out/lists/neg-err.txt \
    || { echo "lists negative control ($name): failed for another reason" >&2; cat out/lists/neg-err.txt >&2; exit 1; }
  echo "lists negative control ($name): detected"
}

# without WORD LIST: LIST without the word WORD. words LIST: the number of words of LIST.
without() { printf '%s\n' $2 | grep -vxF "$1" | tr '\n' ' '; }
words() { printf '%s\n' $1 | wc -l; }

step_gen() {
  echo "== generated files are up to date"
  bash lean/gen.sh "$PWD/out/gen"
  local f
  for f in $gen_files; do
    cmp "out/gen/$f" "crates/generated/$f" || { echo "crates/generated/$f differs from the generator output" >&2; exit 1; }
  done

  echo "== the area lists agree"
  # The generator's commands, gen.sh, crates/generated and the lists above are compared both
  # ways, so a row dropped from one of them fails here instead of silently losing its check.
  local gen="$PWD/lean/.lake/build/bin/generate" st=0
  "$gen" > /dev/null 2> out/usage.txt || st=$?
  [ "$st" = 2 ] || { echo "the generator without arguments exited $st, not 2" >&2; cat out/usage.txt >&2; exit 1; }
  lists_agree out/usage.txt lean/gen.sh crates/generated "$gen_files" "$manifest_cmds" "$naga_wesl" \
    || { echo "the area lists differ" >&2; exit 1; }
  echo "area lists: $(wc -l < out/lists/generator) commands, $(wc -l < out/lists/gen-sh-files) files, $(wc -l < out/lists/manifest-cmds) manifests, $(wc -l < out/lists/naga-wesl) WESL modules"
  # Negative controls: one omission of each kind, planted in a copy, must fail the comparison.
  local neg=out/lists/neg
  mkdir -p "$neg"
  local less applied="lists negative control: the change was not applied"
  sed 's/ | sky-wesl | / | /' out/usage.txt > "$neg/usage.txt"
  cmp -s "$neg/usage.txt" out/usage.txt && { echo "$applied (usage)" >&2; exit 1; }
  lists_control "command missing from the generator" "in gen.sh, not in the generator's usage message: sky-wesl" \
    "$neg/usage.txt" lean/gen.sh crates/generated "$gen_files" "$manifest_cmds" "$naga_wesl"
  grep -v 'generate water-manifest ' lean/gen.sh > "$neg/gen-row.sh"
  [ "$(wc -l < "$neg/gen-row.sh")" = "$(( $(wc -l < lean/gen.sh) - 1 ))" ] || { echo "$applied (gen.sh row)" >&2; exit 1; }
  lists_control "row missing from gen.sh" "in crates/generated, not in gen.sh: water-manifest.json" \
    out/usage.txt "$neg/gen-row.sh" crates/generated "$gen_files" "$manifest_cmds" "$naga_wesl"
  less=$(without src/pond.rs "$gen_files")
  [ "$(words "$less")" = "$(( $(words "$gen_files") - 1 ))" ] || { echo "$applied (gen_files)" >&2; exit 1; }
  lists_control "row missing from gen_files" "in gen.sh, not in check.sh's gen_files: src/pond.rs" \
    out/usage.txt lean/gen.sh crates/generated "$less" "$manifest_cmds" "$naga_wesl"
  # An area dropped from both gen.sh and gen_files leaves its committed files behind.
  grep -v 'generate marks-' lean/gen.sh > "$neg/gen-area.sh"
  less=$(printf '%s\n' $gen_files | grep -v '^src/marks\.\|marks-' | tr '\n' ' ')
  [ "$(wc -l < "$neg/gen-area.sh")" = "$(( $(wc -l < lean/gen.sh) - 4 ))" ] \
    && [ "$(words "$less")" = "$(( $(words "$gen_files") - 4 ))" ] || { echo "$applied (area)" >&2; exit 1; }
  lists_control "area missing from gen.sh and gen_files" "in crates/generated, not in gen.sh: src/marks.rs" \
    out/usage.txt "$neg/gen-area.sh" crates/generated "$less" "$manifest_cmds" "$naga_wesl"
  rm -rf "$neg/tree"
  cp -r crates/generated "$neg/tree"
  : > "$neg/tree/src/zzz.rs"
  lists_control "stray generated file" "in crates/generated, not in gen.sh: src/zzz.rs" \
    out/usage.txt lean/gen.sh "$neg/tree" "$gen_files" "$manifest_cmds" "$naga_wesl"
  rm -rf "$neg/tree"
  less=$(without color-manifest "$manifest_cmds")
  [ "$(words "$less")" = "$(( $(words "$manifest_cmds") - 1 ))" ] || { echo "$applied (manifest_cmds)" >&2; exit 1; }
  lists_control "row missing from manifest_cmds" \
    "in the generator's manifest commands, not in check.sh's manifest_cmds: color-manifest" \
    out/usage.txt lean/gen.sh crates/generated "$gen_files" "$less" "$naga_wesl"
  less=$(without src/print.wesl "$naga_wesl")
  [ "$(words "$less")" = "$(( $(words "$naga_wesl") - 1 ))" ] || { echo "$applied (naga_wesl)" >&2; exit 1; }
  lists_control "row missing from naga_wesl" "in crates/generated's WESL, not in check.sh's naga_wesl: src/print.wesl" \
    out/usage.txt lean/gen.sh crates/generated "$gen_files" "$manifest_cmds" "$less"

  echo "== static cost (cost.json) drift check, negative control"
  # cost.json is compared with the generator output above, so a change of the emitted code that
  # changes the counts fails there. Negative control: the committed file with one count changed
  # must differ from the generator output.
  sed '0,/"u32.mul": 28/s//"u32.mul": 27/' crates/generated/cost.json > out/neg-cost.json
  cmp -s out/neg-cost.json crates/generated/cost.json && { echo "cost negative control: the change was not applied" >&2; exit 1; }
  if cmp -s out/neg-cost.json out/gen/cost.json; then
    echo "cost negative control: a changed count was not detected" >&2; exit 1
  fi
  echo "cost negative control: detected"

  echo "== evidentc commit in the manifests, negative controls"
  # The generator records in each manifest the evidentc commit of lean/lake-manifest.json, read at
  # run time from its working directory, so the comparison above fails when crates/generated names
  # another commit than Lake resolved. Negative controls: run where lake-manifest.json names
  # another commit, the generator must record that commit; without a readable one it must fail.
  local other=0123456789abcdef0123456789abcdef01234567
  mkdir -p out/neg-rev
  sed "0,/\"rev\": \"[0-9a-f]\{40\}\"/s//\"rev\": \"$other\"/" lean/lake-manifest.json > out/neg-rev/lake-manifest.json
  grep -q "\"rev\": \"$other\"" out/neg-rev/lake-manifest.json \
    || { echo "evidentc negative control: the change was not applied" >&2; exit 1; }
  local m
  for m in $manifest_cmds; do
    (cd out/neg-rev && "$gen" "$m") > "out/neg-rev/$m.json"
    grep -q "\"evidentc\": \"git $other\"" "out/neg-rev/$m.json" \
      || { echo "evidentc negative control: $m does not record the commit of lake-manifest.json" >&2; exit 1; }
  done
  rm out/neg-rev/lake-manifest.json
  for m in $manifest_cmds; do
    if (cd out/neg-rev && "$gen" "$m") > /dev/null 2> out/neg-rev/err.txt; then
      echo "evidentc negative control: the generator wrote $m without lake-manifest.json" >&2; exit 1
    fi
    grep -q "cannot read the evidentc commit from lake-manifest.json" out/neg-rev/err.txt \
      || { echo "evidentc negative control: $m failed for another reason" >&2; cat out/neg-rev/err.txt >&2; exit 1; }
  done
  echo "evidentc negative controls: detected"
}

step_naga() {
  echo "== naga"
  naga --version
  local f
  for f in $naga_wesl; do
    naga --input-kind wgsl "crates/generated/$f"
  done
  # The original line of sumi.wgsl, copied by hand into a WGSL function (the GPU comparison uses it).
  naga --input-kind wgsl crates/generated/tests/sumi_original.wgsl
  # The colour helpers of the original, copied by hand (the GPU comparison uses them).
  naga --input-kind wgsl crates/generated/tests/color_original.wgsl
  # The brush stroke of the original, copied by hand (the GPU comparison uses it).
  naga --input-kind wgsl crates/generated/tests/brush_original.wgsl
  # The stroke marks of the original, copied by hand, after the two files it imports (the GPU
  # comparison composes them the same way).
  cat crates/generated/tests/brush_original.wgsl crates/generated/tests/color_original.wgsl \
    crates/generated/tests/marks_original.wgsl > out/marks_original_full.wgsl
  naga --input-kind wgsl out/marks_original_full.wgsl
  # The tone steps of the original, copied by hand (the GPU comparison uses it).
  naga --input-kind wgsl crates/generated/tests/print_original.wgsl
  # The pond reflection of the original, copied by hand, after the colour helpers it calls (the
  # GPU comparison composes them the same way).
  cat crates/generated/tests/color_original.wgsl crates/generated/tests/pond_original.wgsl > out/pond_original_full.wgsl
  naga --input-kind wgsl out/pond_original_full.wgsl
  # The pigment mixing of the original, copied by hand (the GPU comparison uses it).
  naga --input-kind wgsl crates/generated/tests/pigment_original.wgsl

  echo "== static operation counts of the WGSL (wgsl-cost.json) drift check, negative control"
  # tests/wgsl_cost.rs counts the operations of the generated and the original WGSL with naga (the
  # library, the version of naga-cli) and writes them to out/wgsl-cost.json; the committed file
  # must equal it. Negative control: the committed file with one count changed must differ.
  RUSTFLAGS="-D warnings" WGSL_COST_OUT="$PWD/out/wgsl-cost.json" cargo test --release --locked --offline \
    --manifest-path crates/generated/Cargo.toml --target-dir out/target --features wgsl-cost --test wgsl_cost \
    > out/wgsl-cost.txt 2>&1 || { cat out/wgsl-cost.txt; echo "the WGSL operation count failed" >&2; exit 1; }
  grep -E '^test |test result' out/wgsl-cost.txt
  cmp out/wgsl-cost.json crates/generated/wgsl-cost.json \
    || { echo "crates/generated/wgsl-cost.json differs from the counter output" >&2; exit 1; }
  sed '0,/"f32.mul": 42/s//"f32.mul": 41/' crates/generated/wgsl-cost.json > out/neg-wgsl-cost.json
  cmp -s out/neg-wgsl-cost.json crates/generated/wgsl-cost.json && { echo "wgsl-cost negative control: the change was not applied" >&2; exit 1; }
  if cmp -s out/neg-wgsl-cost.json out/wgsl-cost.json; then
    echo "wgsl-cost negative control: a changed count was not detected" >&2; exit 1
  fi
  echo "wgsl-cost negative control: detected"
}

step_cpu() {
  echo "== CPU tests"
  rustc --version
  RUSTFLAGS="-D warnings" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target -- --nocapture 2>&1 | tee out/cpu.txt | grep -E '^test |test result|compared|model vectors|^sky|^water|^sumi|^color|^brush|^grading|^marks|^print|^pond|^pigment'
  echo "== CPU sky test, debug profile"
  RUSTFLAGS="-D warnings" cargo test --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target-debug --test sky -- --nocapture 2>&1 | tee out/cpu-debug.txt | grep -E '^sky|test result'
  grep -q 'test result: ok. 3 passed' out/cpu-debug.txt
  echo "== CPU water test, debug profile"
  RUSTFLAGS="-D warnings" cargo test --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target-debug --test water -- --nocapture 2>&1 | tee out/water-debug.txt | grep -E '^water|test result'
  # flush_every_f32 (all 2^32 bit patterns) is ignored in the debug profile.
  grep -q 'test result: ok. 9 passed; 0 failed; 1 ignored' out/water-debug.txt
}

step_cpu_neg() {
  echo "== CPU negative controls"
  # name | sed expression on src/lib.rs | text that must appear after the change
  mutants=(
    "state-shift|s/(s2 ^ s0) ^ (s1 << 9u32)/(s2 ^ s0) ^ (s1 << 10u32)/|(s1 << 10u32)"
    "output-rotation|s/rotate_left(7u32)/rotate_left(6u32)/|rotate_left(6u32)"
    "seed-constant|0,/seed_lo.wrapping_add(2135587861u32)/s//seed_lo.wrapping_add(2135587860u32)/|seed_lo.wrapping_add(2135587860u32)"
    "seed-carry|0,/{ 1u32 } else { 0u32 }/s//{ 0u32 } else { 0u32 }/|{ 0u32 } else { 0u32 }"
    "mulhi-digit|0,/(58809u32)/s//(58808u32)/|(58808u32)"
    "f32-shift|s/(u >> 8u32) as f32/(u >> 7u32) as f32/g|(u >> 7u32) as f32"
  )
  for m in "${mutants[@]}"; do
    IFS='|' read -r name expr mark <<< "$m"
    d="out/neg-cpu/$name"
    mkdir -p "$d"
    cp -r crates/generated/Cargo.toml crates/generated/Cargo.lock crates/generated/src crates/generated/tests crates/generated/benches "$d/"
    sed -i "s#path = \"../original/#path = \"$PWD/crates/original/#" "$d/Cargo.toml"
    sed -i "$expr" "$d/src/lib.rs"
    if ! grep -qF -- "$mark" "$d/src/lib.rs"; then
      echo "negative control $name: the change was not applied" >&2; exit 1
    fi
    if cargo test --release --locked --offline --manifest-path "$d/Cargo.toml" --target-dir out/target-neg \
      --test original > "out/neg-cpu-$name.txt" 2>&1; then
      echo "negative control $name: the CPU test passed on the changed code" >&2; exit 1
    fi
    grep -qE '^test .* FAILED$' "out/neg-cpu-$name.txt" \
      || { cat "out/neg-cpu-$name.txt"; echo "negative control $name: no failing test (did the copy build?)" >&2; exit 1; }
    echo "negative control $name: detected ($(grep -cE '^test .* FAILED$' "out/neg-cpu-$name.txt") failing tests)"
  done

  echo "== CPU sky negative controls"
  # name | sed expression on src/sky.rs | text that must appear after the change | the failing tests
  smutants=(
    "sky-k|/fn rayleigh_band/,/^}/s/(0.00124062)/(0.00124063)/|(0.00124063)|bands_against_original model_vectors_equal_generated"
    "sky-nm-thousand|/fn rayleigh_nm/,/^}/s/((wavelength_nm) \/ (1000.))/((wavelength_nm) \/ (999.))/|(999.)|bands_against_original nm_error_against_real"
  )
  for m in "${smutants[@]}"; do
    IFS='|' read -r name expr mark want <<< "$m"
    d="out/neg-cpu/$name"
    mkdir -p "$d"
    cp -r crates/generated/Cargo.toml crates/generated/Cargo.lock crates/generated/src crates/generated/tests crates/generated/benches "$d/"
    sed -i "s#path = \"../original/#path = \"$PWD/crates/original/#" "$d/Cargo.toml"
    sed -i "$expr" "$d/src/sky.rs"
    if ! grep -qF -- "$mark" "$d/src/sky.rs"; then
      echo "negative control $name: the change was not applied" >&2; exit 1
    fi
    if cargo test --release --locked --offline --manifest-path "$d/Cargo.toml" --target-dir out/target-neg \
      --test sky > "out/neg-cpu-$name.txt" 2>&1; then
      echo "negative control $name: the CPU test passed on the changed code" >&2; exit 1
    fi
    got=$(grep -E '^test .* FAILED$' "out/neg-cpu-$name.txt" | sed -E 's/^test ([a-z_]+) .*/\1/' | sort | tr '\n' ' ')
    [ "${got% }" = "$want" ] \
      || { cat "out/neg-cpu-$name.txt"; echo "negative control $name: failing tests '${got% }', expected '$want'" >&2; exit 1; }
    echo "negative control $name: detected ($got)"
  done

  echo "== CPU water negative controls"
  # name | sed expression on src/water.rs | text that must appear after the change
  wmutants=(
    "water-half|s/\* (0.5)/* (0.51)/|* (0.51)"
    "water-north|s/wrapping_add(4294967168u32)/wrapping_add(4294967169u32)/|wrapping_add(4294967169u32)"
    "water-flush-off|/fn water_flush/,/^}/s/heights\[k as usize\] = if .*;\$/heights[k as usize] = x;/|heights[k as usize] = x;"
    "water-flush-edge|/fn water_flush/,/^}/s/if (x) < (0.0000/if (x) <= (0.0000/|if (x) <= (0.0000"
  )
  for m in "${wmutants[@]}"; do
    IFS='|' read -r name expr mark <<< "$m"
    d="out/neg-cpu/$name"
    mkdir -p "$d"
    cp -r crates/generated/Cargo.toml crates/generated/Cargo.lock crates/generated/src crates/generated/tests crates/generated/benches "$d/"
    sed -i "s#path = \"../original/#path = \"$PWD/crates/original/#" "$d/Cargo.toml"
    sed -i "$expr" "$d/src/water.rs"
    if ! grep -qF -- "$mark" "$d/src/water.rs"; then
      echo "negative control $name: the change was not applied" >&2; exit 1
    fi
    if cargo test --release --locked --offline --manifest-path "$d/Cargo.toml" --target-dir out/target-neg \
      --test water > "out/neg-cpu-$name.txt" 2>&1; then
      echo "negative control $name: the CPU test passed on the changed code" >&2; exit 1
    fi
    grep -qE '^test .* FAILED$' "out/neg-cpu-$name.txt" \
      || { cat "out/neg-cpu-$name.txt"; echo "negative control $name: no failing test (did the copy build?)" >&2; exit 1; }
    echo "negative control $name: detected ($(grep -E '^test .* FAILED$' "out/neg-cpu-$name.txt" | sed -E 's/^test ([a-z_]+) .*/\1/' | tr '\n' ' '))"
  done

  echo "== CPU sumi negative controls"
  # name | sed expression on src/sumi.rs | text that must appear after the change
  umutants=(
    "sumi-k|/fn sumi_ink_r/,/^}/s/(3.2470467)/(3.2470472)/|(3.2470472)"
    "sumi-sign|/fn sumi_ink_b/,/^}/s/(-v) \* /(v) * /|(v) * (2.8779492)"
    "sumi-clamp-top|/fn sumi_ink_b/,/^}/s/{ a } else { 87. }/{ a } else { a }/|{ a } else { a }"
    "sumi-zero-sign|/fn sumi_ink_g/,/^}/s/} else { 0. }/} else { -0. }/|} else { -0. }"
  )
  for m in "${umutants[@]}"; do
    IFS='|' read -r name expr mark <<< "$m"
    d="out/neg-cpu/$name"
    mkdir -p "$d"
    cp -r crates/generated/Cargo.toml crates/generated/Cargo.lock crates/generated/src crates/generated/tests crates/generated/benches "$d/"
    sed -i "s#path = \"../original/#path = \"$PWD/crates/original/#" "$d/Cargo.toml"
    sed -i "$expr" "$d/src/sumi.rs"
    if ! grep -qF -- "$mark" "$d/src/sumi.rs"; then
      echo "negative control $name: the change was not applied" >&2; exit 1
    fi
    if cargo test --release --locked --offline --manifest-path "$d/Cargo.toml" --target-dir out/target-neg \
      --test sumi > "out/neg-cpu-$name.txt" 2>&1; then
      echo "negative control $name: the CPU test passed on the changed code" >&2; exit 1
    fi
    grep -qE '^test .* FAILED$' "out/neg-cpu-$name.txt" \
      || { cat "out/neg-cpu-$name.txt"; echo "negative control $name: no failing test (did the copy build?)" >&2; exit 1; }
    echo "negative control $name: detected ($(grep -E '^test .* FAILED$' "out/neg-cpu-$name.txt" | sed -E 's/^test ([a-z_]+) .*/\1/' | tr '\n' ' '))"
  done

  echo "== CPU colour negative controls"
  # name | sed expression on src/color.rs | text that must appear after the change | the test of
  # tests/color.rs that must fail (each test of that file takes up to a minute or two, so only the
  # one that the change is aimed at runs)
  cmutants=(
    "color-oklab-coef|/fn oklab_a/,/^}/s/(2.4285922050)/(2.4285932050)/|(2.4285932050)|oklab_on_srgb_grid"
    "color-floor|/fn hash21/,/^}/s/(vx.floor())/(vx.trunc())/|(vx.trunc())|hash_and_noise_on_grid"
    "color-cbrt-scale|/fn oklab_cbrt/,/^}/s/(s5) \* (4.)/(s5) * (3.)/|(s5) * (3.)|cbrt_every_f32"
    "color-oklab-ppm|/fn oklab_l/,/^}/s/(((l_c) \* (0.2104542553)) + ((m_c) \* (0.7936177850))) - ((s_c) \* (0.0040720468))/((l_c) * (0.2104542553)) + (((m_c) * (0.7936177850)) - ((s_c) * (0.0040720468)))/|(((m_c) * (0.7936177850)) - ((s_c) * (0.0040720468)))|oklab_rewrite_on_srgb_grid"
  )
  for m in "${cmutants[@]}"; do
    IFS='|' read -r name expr mark test <<< "$m"
    d="out/neg-cpu/$name"
    mkdir -p "$d"
    cp -r crates/generated/Cargo.toml crates/generated/Cargo.lock crates/generated/src crates/generated/tests crates/generated/benches "$d/"
    sed -i "s#path = \"../original/#path = \"$PWD/crates/original/#" "$d/Cargo.toml"
    sed -i "$expr" "$d/src/color.rs"
    if ! grep -qF -- "$mark" "$d/src/color.rs"; then
      echo "negative control $name: the change was not applied" >&2; exit 1
    fi
    if cargo test --release --locked --offline --manifest-path "$d/Cargo.toml" --target-dir out/target-neg \
      --test color "$test" -- --exact > "out/neg-cpu-$name.txt" 2>&1; then
      echo "negative control $name: the CPU test passed on the changed code" >&2; exit 1
    fi
    grep -qE "^test $test .* FAILED$" "out/neg-cpu-$name.txt" \
      || { cat "out/neg-cpu-$name.txt"; echo "negative control $name: $test did not fail (did the copy build?)" >&2; exit 1; }
    echo "negative control $name: detected ($test)"
  done

  echo "== CPU brush, grading, marks, print, pond and pigment negative controls"
  # name | file under src/ | sed expression on it | text that must appear after the change | the
  # test file | the failing tests
  bmutants=(
    "brush-entry|brush.rs|/fn cv_stroke_width/,/^}/s/(0.08)/(0.09)/|(0.09)|brush|model_vectors_equal_generated width_matches_original_reading width_rewrite_matches_reading"
    "brush-lift|brush.rs|/fn cv_stroke_lift/,/^}/s/(0.05)/(0.06)/|(0.06)|brush|model_vectors_equal_generated width_rewrite_matches_reading"
    "grading-wb-coef|grading.rs|/fn white_balance_01/,/^}/s/= -0.6666738;/= -0.6666739;/|= -0.6666739;|grading|matrices_against_original model_vectors_equal_generated"
    "grading-vignette|grading.rs|/fn vignette_radius/,/^}/s/(4.)/(4.01)/|(4.01)|grading|model_vectors_equal_generated radius_every_roundness vignette_against_original"
    "grading-radius-clamp|grading.rs|/fn vignette_radius/,/^}/s/{ 0. } else { roundness }/{ roundness } else { roundness }/|{ roundness } else { roundness }|grading|model_vectors_equal_generated radius_every_roundness vignette_against_original"
    "marks-split-tip|marks.rs|/fn cv_stroke_split/,/^}/s/((0.7) \\* (speed))/((0.71) * (speed))/|((0.71) * (speed))|marks|marks_match_reading model_vectors_equal_generated"
    "marks-outline|marks.rs|/fn cv_stroke_outline/,/^}/s/(41.)/(42.)/|(42.)|marks|marks_match_reading model_vectors_equal_generated"
    "marks-compose|marks.rs|/fn cv_stroke_paint_compose/,/^}/s/(0.14)/(0.15)/|(0.15)|marks|model_vectors_equal_generated paint_matches_reading"
    "print-lower-edge|print.rs|/fn print_steps/,/^}/s/(0.5) - (soft)/(0.51) - (soft)/|(0.51) - (soft)|print|matches_reading model_vectors_equal_generated"
    "pond-noise-point|pond.rs|/fn envelope_pond_g/,/^}/s/(911.)/(912.)/|(912.)|pond|against_reading floor_boundary matches_reading_with_generated_cbrt model_vectors_equal_generated"
    "pond-night-weight|pond.rs|/fn envelope_pond_b/,/^}/s/(0.6) \\* (night)/(0.6000001) * (night)/|(0.6000001) * (night)|pond|floor_boundary matches_reading_with_generated_cbrt model_vectors_equal_generated"
    "pond-floor|pond.rs|/fn envelope_pond_r/,/^}/s/((px) \\/ (ys))/((px) \\/ (pond_y))/|((px) / (pond_y))|pond|floor_boundary model_vectors_equal_generated"
    "pigment-ks-clamp|pigment.rs|/fn pg_ks/,/^}/s/(r) < (0.005)/(r) < (0.0051)/|(r) < (0.0051)|pigment|ks_every_bit_pattern model_vectors_equal_generated"
    "pigment-km-scale|pigment.rs|/fn pg_km_g/,/^}/s/let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };/let m4: f32 = b_g;/|let m4: f32 = b_g;|pigment|km_matches_reading model_vectors_equal_generated"
    "pigment-body-floor|pigment.rs|/fn pg_body(/,/^}/s/(s) < (0.0001)/(s) < (0.0002)/|(s) < (0.0002)|pigment|body_matches_reading model_vectors_equal_generated"
    "pigment-body-stable-guard|pigment.rs|/fn pg_body_stable(/,/^}/s/if (q) < (0.) {/if (q) < (-3.) {/|if (q) < (-3.) {|pigment|model_vectors_equal_generated stable_guard stable_matches_candidate_c"
    "pigment-km-stable-root|pigment.rs|/fn pg_km_stable_g(/,/^}/s/((k) + (2.))/((k) + (2.01))/|((k) + (2.01))|pigment|model_vectors_equal_generated stable_matches_candidate_c"
  )
  for m in "${bmutants[@]}"; do
    IFS='|' read -r name file expr mark test want <<< "$m"
    d="out/neg-cpu/$name"
    mkdir -p "$d"
    cp -r crates/generated/Cargo.toml crates/generated/Cargo.lock crates/generated/src crates/generated/tests crates/generated/benches "$d/"
    sed -i "s#path = \"../original/#path = \"$PWD/crates/original/#" "$d/Cargo.toml"
    sed -i 's#"\.\./\.\./original/#"'"$PWD"'/crates/original/#' "$d/tests/$test.rs"
    sed -i "$expr" "$d/src/$file"
    if ! grep -qF -- "$mark" "$d/src/$file"; then
      echo "negative control $name: the change was not applied" >&2; exit 1
    fi
    if cargo test --release --locked --offline --manifest-path "$d/Cargo.toml" --target-dir out/target-neg \
      --test "$test" > "out/neg-cpu-$name.txt" 2>&1; then
      echo "negative control $name: the CPU test passed on the changed code" >&2; exit 1
    fi
    got=$(grep -E '^test .* FAILED$' "out/neg-cpu-$name.txt" | sed -E 's/^test ([a-z_]+) .*/\1/' | sort | tr '\n' ' ')
    [ "${got% }" = "$want" ] \
      || { cat "out/neg-cpu-$name.txt"; echo "negative control $name: failing tests '${got% }', expected '$want'" >&2; exit 1; }
    echo "negative control $name: detected ($got)"
  done
}

step_gpu() {
  lavapipe
  echo "== GPU test on lavapipe ($icd)"
  if command -v dpkg-query > /dev/null; then
    dpkg-query -W -f='package: ${Package} ${Version}\n' mesa-vulkan-drivers libvulkan1 || true
  fi
  cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml --target-dir out/target \
    --features gpu-test --test gpu -- --nocapture 2>&1 | tee out/gpu.txt | grep -E '^adapter|^gpu |test result'
  grep -q 'test result: ok. 14 passed' out/gpu.txt
}

step_gpu_neg() {
  lavapipe
  echo "== GPU negative controls"
  # name | sed expression on src/rng.wesl | expected mismatch flags for sequence, free, f32 (1 = some, 0 = none)
  gmutants=(
    "state-shift|s/(s2 ^ s0) ^ (s1 << 9u)/(s2 ^ s0) ^ (s1 << 10u)/|1 0 0"
    "f32-shift|s/f32(u >> 8u)/f32(u >> 7u)/g|1 0 1"
    "mix-constant|/fn splitmix64_mix(/,/^}/s/321982955u/321982954u/|0 1 0"
  )
  for m in "${gmutants[@]}"; do
    IFS='|' read -r name expr want <<< "$m"
    f="out/neg-gpu-$name.wesl"
    sed "$expr" crates/generated/src/rng.wesl > "$f"
    cmp -s "$f" crates/generated/src/rng.wesl && { echo "GPU negative control $name: the change was not applied" >&2; exit 1; }
    if RNG_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
      --target-dir out/target --features gpu-test --test gpu wesl_on_gpu_equals_reference -- --nocapture \
      > "out/neg-gpu-$name.txt" 2>&1; then
      echo "GPU negative control $name: the GPU test passed on the changed WESL" >&2; exit 1
    fi
    got=""
    for k in sequence free f32; do
      n=$(sed -nE "s/^gpu $k: [0-9]+ words, ([0-9]+) mismatched.*/\1/p" "out/neg-gpu-$name.txt")
      [ -n "$n" ] || { cat "out/neg-gpu-$name.txt"; echo "GPU negative control $name: no line for $k" >&2; exit 1; }
      if [ "$n" -gt 0 ]; then got="$got 1"; else got="$got 0"; fi
    done
    if [ "${got# }" != "$want" ]; then
      grep '^gpu ' "out/neg-gpu-$name.txt"
      echo "GPU negative control $name: mismatch pattern ${got# }, expected $want" >&2; exit 1
    fi
    echo "GPU negative control $name: detected ($(grep '^gpu ' "out/neg-gpu-$name.txt" | sed -E 's/^gpu ([a-z0-9]+): ([0-9]+) words, ([0-9]+) mismatched.*/\1 \3\/\2/' | tr '\n' ' '))"
  done
  echo "== GPU sky negative control"
  f="out/neg-gpu-sky-nm-thousand.wesl"
  sed '/fn rayleigh_nm/,/^}/s/((wavelength_nm) \/ (1000.))/((wavelength_nm) \/ (999.))/' crates/generated/src/sky.wesl > "$f"
  cmp -s "$f" crates/generated/src/sky.wesl && { echo "GPU sky negative control: the change was not applied" >&2; exit 1; }
  if SKY_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target --features gpu-test --test gpu sky_on_gpu -- --nocapture > out/neg-gpu-sky.txt 2>&1; then
    echo "GPU sky negative control: the GPU test passed on the changed WESL" >&2; exit 1
  fi
  nm=$(sed -nE 's/^gpu sky-nm: .* max ([0-9]+) ULP.*/\1/p' out/neg-gpu-sky.txt)
  band=$(sed -nE 's/^gpu sky-band: .* max ([0-9]+) ULP.*/\1/p' out/neg-gpu-sky.txt)
  if [ -z "$nm" ] || [ "$nm" -le 42 ] || [ "$band" != 0 ]; then
    cat out/neg-gpu-sky.txt; echo "GPU sky negative control: expected sky-nm beyond 42 ULP and sky-band 0" >&2; exit 1
  fi
  echo "GPU sky negative control: detected (sky-nm max $nm ULP, sky-band max $band ULP)"
  echo "== GPU water negative control"
  f="out/neg-gpu-water-half.wesl"
  sed 's/\* (0.5)/* (0.51)/' crates/generated/src/water.wesl > "$f"
  cmp -s "$f" crates/generated/src/water.wesl && { echo "GPU water negative control: the change was not applied" >&2; exit 1; }
  if WATER_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target --features gpu-test --test gpu water_on_gpu -- --nocapture > out/neg-gpu-water.txt 2>&1; then
    echo "GPU water negative control: the GPU test passed on the changed WESL" >&2; exit 1
  fi
  grep '^gpu water' out/neg-gpu-water.txt
  grep -qE '^gpu water: [0-9]+ words, [1-9][0-9]* mismatched' out/neg-gpu-water.txt \
    || { cat out/neg-gpu-water.txt; echo "GPU water negative control: no mismatch reported" >&2; exit 1; }
  echo "== GPU sumi negative control"
  f="out/neg-gpu-sumi-k.wesl"
  sed '/fn sumi_ink_g/,/^}/s/(3.1575754)/(3.1575760)/' crates/generated/src/sumi.wesl > "$f"
  cmp -s "$f" crates/generated/src/sumi.wesl && { echo "GPU sumi negative control: the change was not applied" >&2; exit 1; }
  if SUMI_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target --features gpu-test --test gpu sumi_on_gpu -- --nocapture > out/neg-gpu-sumi.txt 2>&1; then
    echo "GPU sumi negative control: the GPU test passed on the changed WESL" >&2; exit 1
  fi
  grep '^gpu sumi:' out/neg-gpu-sumi.txt
  grep -qE '^gpu sumi: [0-9]+ words, [1-9][0-9]* mismatched' out/neg-gpu-sumi.txt \
    || { cat out/neg-gpu-sumi.txt; echo "GPU sumi negative control: no mismatch reported" >&2; exit 1; }
  echo "== GPU colour negative controls"
  # name | sed expression on src/color.wesl | the function that must report mismatches | a function
  # that must report none
  cgmutants=(
    "color-hash|/fn hash21/,/^}/s/(33.33)/(33.34)/g|hash21|value_noise"
    "color-oklab|/fn oklab_l/,/^}/s/(0.7936177850)/(0.7936187850)/|oklab_l|luma"
    "color-cbrt-sign|/fn oklab_cbrt/,/^}/s/return c;/return 0. - c;/|oklab_cbrt|luma"
  )
  for m in "${cgmutants[@]}"; do
    IFS='|' read -r name expr bad good <<< "$m"
    f="out/neg-gpu-$name.wesl"
    sed "$expr" crates/generated/src/color.wesl > "$f"
    cmp -s "$f" crates/generated/src/color.wesl && { echo "GPU negative control $name: the change was not applied" >&2; exit 1; }
    if COLOR_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
      --target-dir out/target --features gpu-test --test gpu color_on_gpu -- --nocapture > "out/neg-gpu-$name.txt" 2>&1; then
      echo "GPU negative control $name: the GPU test passed on the changed WESL" >&2; exit 1
    fi
    grep -qE "^gpu color [a-z]+ generated-gpu-vs-cpu $bad: [0-9]+ words, [1-9][0-9]* mismatched" "out/neg-gpu-$name.txt" \
      || { grep '^gpu color' "out/neg-gpu-$name.txt"; echo "GPU negative control $name: no mismatch in $bad" >&2; exit 1; }
    grep -qE "^gpu color [a-z]+ generated-gpu-vs-cpu $good: [0-9]+ words, 0 mismatched" "out/neg-gpu-$name.txt" \
      || { grep '^gpu color' "out/neg-gpu-$name.txt"; echo "GPU negative control $name: unexpected mismatch in $good" >&2; exit 1; }
    grep -q "beyond the tolerance from the generated Rust: \[\"$bad\"\]" "out/neg-gpu-$name.txt" \
      || { cat "out/neg-gpu-$name.txt"; echo "GPU negative control $name: the failure does not name $bad alone" >&2; exit 1; }
    echo "GPU negative control $name: detected ($(grep -E "^gpu color [a-z]+ generated-gpu-vs-cpu $bad:" "out/neg-gpu-$name.txt" | sed -E 's/.*: ([0-9]+ words, [0-9]+ mismatched).*/\1/'))"
  done
  echo "== GPU brush, grading and marks negative controls"
  # name | kernel | sed expression on src/<kernel>.wesl | the function that must report mismatches
  # and be the only one named by the failure | a function that must report none
  bgmutants=(
    "brush-entry|brush|/fn cv_stroke_width/,/^}/s/(0.08)/(0.09)/|cv_stroke_width|cv_stroke_lift"
    "grading-wb-coef|grading|/fn white_balance_01/,/^}/s/= 1.7166634;/= 1.7176634;/|white_balance_01|grading_out_00"
    "grading-vignette|grading|/fn vignette_radius/,/^}/s/(4.)/(4.01)/|vignette_radius|vignette_mid_point"
    "marks-outline|marks|/fn cv_stroke_outline/,/^}/s/(41.)/(42.)/|cv_stroke_outline|cv_stroke_bend"
  )
  for m in "${bgmutants[@]}"; do
    IFS='|' read -r name kernel expr bad good <<< "$m"
    f="out/neg-gpu-$name.wesl"
    sed "$expr" "crates/generated/src/$kernel.wesl" > "$f"
    cmp -s "$f" "crates/generated/src/$kernel.wesl" && { echo "GPU negative control $name: the change was not applied" >&2; exit 1; }
    var="$(echo "$kernel" | tr a-z A-Z)_WESL"
    if env "$var=$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
      --target-dir out/target --features gpu-test --test gpu "${kernel}_on_gpu" -- --nocapture > "out/neg-gpu-$name.txt" 2>&1; then
      echo "GPU negative control $name: the GPU test passed on the changed WESL" >&2; exit 1
    fi
    grep -qE "^gpu $kernel generated-gpu-vs-cpu $bad: [0-9]+ words, [1-9][0-9]* mismatched" "out/neg-gpu-$name.txt" \
      || { grep "^gpu $kernel" "out/neg-gpu-$name.txt"; echo "GPU negative control $name: no mismatch in $bad" >&2; exit 1; }
    grep -qE "^gpu $kernel generated-gpu-vs-cpu $good: [0-9]+ words, 0 mismatched" "out/neg-gpu-$name.txt" \
      || { grep "^gpu $kernel" "out/neg-gpu-$name.txt"; echo "GPU negative control $name: unexpected mismatch in $good" >&2; exit 1; }
    grep -q "beyond the tolerance from the generated Rust: \[\"$bad\"\]" "out/neg-gpu-$name.txt" \
      || { cat "out/neg-gpu-$name.txt"; echo "GPU negative control $name: the failure does not name $bad alone" >&2; exit 1; }
    echo "GPU negative control $name: detected ($(grep -E "^gpu $kernel generated-gpu-vs-cpu $bad:" "out/neg-gpu-$name.txt" | sed -E 's/.*: ([0-9]+ words, [0-9]+ mismatched).*/\1/'))"
  done
  echo "== GPU negative controls of the tests on further inputs"
  # test | variable | changed module, written above | the line that must report mismatches
  fmutants=(
    "sumi_points_on_gpu|SUMI_WESL|sumi-k|sumi-points"
    "vignette_radius_fine_on_gpu|GRADING_WESL|grading-vignette|grading-fine generated-gpu-vs-cpu vignette_radius"
  )
  for m in "${fmutants[@]}"; do
    IFS='|' read -r t var name line <<< "$m"
    if env "$var=$PWD/out/neg-gpu-$name.wesl" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
      --target-dir out/target --features gpu-test --test gpu "$t" -- --exact --nocapture > "out/neg-gpu-$t.txt" 2>&1; then
      echo "GPU negative control $t: the GPU test passed on the changed WESL" >&2; exit 1
    fi
    grep -qE "^gpu $line: [0-9]+ words, [1-9][0-9]* mismatched" "out/neg-gpu-$t.txt" && grep -q 'ULP from the generated Rust' "out/neg-gpu-$t.txt" \
      || { cat "out/neg-gpu-$t.txt"; echo "GPU negative control $t: it did not fail on the distance" >&2; exit 1; }
    echo "GPU negative control $t: detected ($(sed -nE "s/^gpu $line: ([0-9]+ words, [0-9]+ mismatched, max [0-9]+ ULP).*/\1/p" "out/neg-gpu-$t.txt"))"
  done
  echo "== GPU print negative control"
  # One function only, so there is no function that must report no mismatch.
  f="out/neg-gpu-print-lower-edge.wesl"
  sed '/fn print_steps/,/^}/s/(0.5) - (soft)/(0.51) - (soft)/' crates/generated/src/print.wesl > "$f"
  cmp -s "$f" crates/generated/src/print.wesl && { echo "GPU print negative control: the change was not applied" >&2; exit 1; }
  if PRINT_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target --features gpu-test --test gpu print_on_gpu -- --nocapture > out/neg-gpu-print.txt 2>&1; then
    echo "GPU print negative control: the GPU test passed on the changed WESL" >&2; exit 1
  fi
  grep -qE '^gpu print generated-gpu-vs-cpu print_steps: [0-9]+ words, [1-9][0-9]* mismatched' out/neg-gpu-print.txt \
    || { grep '^gpu print' out/neg-gpu-print.txt; echo "GPU print negative control: no mismatch in print_steps" >&2; exit 1; }
  grep -q 'beyond the tolerance from the generated Rust: \["print_steps"\]' out/neg-gpu-print.txt \
    || { cat out/neg-gpu-print.txt; echo "GPU print negative control: the failure does not name print_steps" >&2; exit 1; }
  echo "GPU print negative control: detected ($(grep -E '^gpu print generated-gpu-vs-cpu print_steps:' out/neg-gpu-print.txt | sed -E 's/.*: ([0-9]+ words, [0-9]+ mismatched).*/\1/'))"
  echo "== GPU pond negative control"
  f="out/neg-gpu-pond-night.wesl"
  sed '/fn envelope_pond_r/,/^}/s/(0.6) \* (night)/(0.61) * (night)/' crates/generated/src/pond.wesl > "$f"
  cmp -s "$f" crates/generated/src/pond.wesl && { echo "GPU pond negative control: the change was not applied" >&2; exit 1; }
  if POND_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target --features gpu-test --test gpu pond_on_gpu -- --nocapture > out/neg-gpu-pond.txt 2>&1; then
    echo "GPU pond negative control: the GPU test passed on the changed WESL" >&2; exit 1
  fi
  grep -q 'beyond the tolerance from the generated Rust: \["envelope_pond_r"\]' out/neg-gpu-pond.txt \
    || { cat out/neg-gpu-pond.txt; echo "GPU pond negative control: the failure does not name envelope_pond_r alone" >&2; exit 1; }
  echo "GPU pond negative control: detected ($(grep -E '^gpu pond generated-gpu-vs-cpu envelope_pond_r:' out/neg-gpu-pond.txt | sed -E 's/.*: ([0-9]+ words, [0-9]+ mismatched, .*)/\1/'))"
  echo "== GPU pigment negative controls"
  # name | kernel of the test | sed expression on src/pigment.wesl | the function that must be the
  # only one named by the failure
  pgmutants=(
    "pigment-km-ks|km|/fn pg_km_r/,/^}/s/((2.) \* (a_c))/((2.01) * (a_c))/|pg_km_r"
    "pigment-body-floor|body|/fn pg_body(/,/^}/s/(s) < (0.0001)/(s) < (0.0002)/|pg_body"
  )
  for m in "${pgmutants[@]}"; do
    IFS='|' read -r name kernel expr bad <<< "$m"
    f="out/neg-gpu-$name.wesl"
    sed "$expr" crates/generated/src/pigment.wesl > "$f"
    cmp -s "$f" crates/generated/src/pigment.wesl && { echo "GPU negative control $name: the change was not applied" >&2; exit 1; }
    if PIGMENT_WESL="$PWD/$f" cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
      --target-dir out/target --features gpu-test --test gpu pigment_on_gpu -- --nocapture > "out/neg-gpu-$name.txt" 2>&1; then
      echo "GPU negative control $name: the GPU test passed on the changed WESL" >&2; exit 1
    fi
    grep -q "beyond the tolerance from the generated Rust: \[\"$bad\"\]" "out/neg-gpu-$name.txt" \
      || { cat "out/neg-gpu-$name.txt"; echo "GPU negative control $name: the failure does not name $bad alone" >&2; exit 1; }
    echo "GPU negative control $name: detected ($(grep -E "^gpu pigment $kernel in-range generated-gpu-vs-cpu $bad: max" "out/neg-gpu-$name.txt" | sed -E 's/.*: (max .*)/\1/'))"
  done
}

step_speed() {
  echo "== speed: generated / original"
  RUSTFLAGS="-D warnings" cargo bench --locked --offline --manifest-path crates/generated/Cargo.toml \
    --target-dir out/target --bench speed > out/speed-cpu.txt 2> out/speed-cpu.err \
    || { cat out/speed-cpu.err; echo "the CPU speed comparison failed" >&2; exit 1; }
  {
    echo "### CPU ($(uname -m), rustc $(rustc --version | cut -d' ' -f2))"
    echo
    sed -n '/^CPU speed/,$p' out/speed-cpu.txt
  } > out/speed.md
  if [ "$gpu" = 1 ]; then
    lavapipe
    cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml --target-dir out/target \
      --features gpu-test --test gpu sumi_speed_on_gpu -- --ignored --exact --nocapture > out/speed-gpu.txt 2>&1 \
      || { cat out/speed-gpu.txt; echo "the GPU speed comparison failed" >&2; exit 1; }
    cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml --target-dir out/target \
      --features gpu-test --test gpu color_speed_on_gpu -- --ignored --exact --nocapture >> out/speed-gpu.txt 2>&1 \
      || { cat out/speed-gpu.txt; echo "the GPU speed comparison failed" >&2; exit 1; }
    cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml --target-dir out/target \
      --features gpu-test --test gpu brush_speed_on_gpu -- --ignored --exact --nocapture >> out/speed-gpu.txt 2>&1 \
      || { cat out/speed-gpu.txt; echo "the GPU speed comparison failed" >&2; exit 1; }
    cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml --target-dir out/target \
      --features gpu-test --test gpu marks_speed_on_gpu -- --ignored --exact --nocapture >> out/speed-gpu.txt 2>&1 \
      || { cat out/speed-gpu.txt; echo "the GPU speed comparison failed" >&2; exit 1; }
    {
      echo
      echo "### GPU (Mesa lavapipe)"
      echo
      echo "Median of 31 dispatches (ns per item: for sumi a pixel, the three channels; for the colour helpers, the brush stroke and the stroke marks one input of the kernel, all its functions; shader compilation and upload not timed). The other generated WESL kernels have no GPU original to compare with."
      echo
      echo "| kernel | original | generated ns | original ns | generated / original |"
      echo "|---|---|---:|---:|---:|"
      sed -nE 's/^gpu speed: //p' out/speed-gpu.txt
    } >> out/speed.md
  fi
  cat out/speed.md
}

for s in "${steps[@]}"; do
  "step_${s//-/_}"
done
echo "all requested checks passed: ${steps[*]}"
