import KoukanEvident.Marks
import KoukanEvident.Gen.Support
import Evidentc

/-!
The marks area of the generator (`lake exe generate marks-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.Marks`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## Four stroke marks -/

section MarksGen
open KoukanEvident.Marks

def marksRustModule : String :=
  "//! Four stroke marks of koukan-art's painting-style shaders (`marks.wgsl`): `cv_stroke_bend`,\n" ++
  "//! `cv_stroke_split`, `cv_stroke_outline`, and the parts `cv_stroke_paint_*` of `cv_stroke_paint`\n" ++
  "//! that the IR can express (the caller supplies `pow` and `sin`; see marks-manifest.json).\n" ++
  "//! Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not edit.\n" ++
  "//! Claims: marks-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def marksWeslModule : String :=
  "// Four stroke marks of koukan-art's painting-style shaders (marks.wgsl): cv_stroke_bend,\n" ++
  "// cv_stroke_split, cv_stroke_outline, and the parts cv_stroke_paint_* of cv_stroke_paint that the\n" ++
  "// IR can express (the caller supplies pow and sin; see marks-manifest.json). Generated from a Lean\n" ++
  "// model by koukan-evident through the shared IR of evidentc; do not edit. Claims:\n" ++
  "// marks-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- The next state of a 64-bit linear congruential generator (Knuth's MMIX constants), only to
spread the arguments of the vectors. -/
def marksNext (s : Nat) : Nat := (s * 6364136223846793005 + 1442695040888963407) % 2 ^ 64

/-- `n` arguments `k / 2^14 - 2` in `[-2, 2)`, `k` the bits 40 to 55 of successive states from
`s`, with the state after them. -/
def marksDraw : Nat → Nat → List (BitVec 32) × Nat
  | 0, s => ([], s)
  | n + 1, s =>
    let s' := marksNext s
    let k := (s' / 2 ^ 40) % 2 ^ 16
    let a := if k ≥ 2 ^ 15 then colorArg (k - 2 ^ 15) 14 else colorArg (2 ^ 15 - k) 14 true
    let (rest, s'') := marksDraw n s'
    (a :: rest, s'')

/-- `rows` random argument lists of `arity` arguments from the seed `seed`. -/
def marksRows (arity rows seed : Nat) : List (List (BitVec 32)) :=
  ((List.range rows).foldl (fun (acc, s) _ =>
    let (a, s') := marksDraw arity s
    (acc ++ [a], s')) ([], seed)).1

/-- The edge rows of a function of `arity` arguments: every argument `+0`, `-0`, `1`, `-1`,
`+inf`, `-inf` or NaN, except the argument at `keep` (if any), which stays random (the `ragged` of
`cv_stroke_outline`). -/
def marksEdges (arity : Nat) (keep : Option Nat) (seed : Nat) : List (List (BitVec 32)) :=
  let edges : List (BitVec 32) :=
    [0x00000000, 0x80000000, 0x3F800000, 0xBF800000, 0x7F800000, 0xFF800000, 0x7FC00000]
  (edges.zip (marksRows arity edges.length seed)).map fun (e, r) =>
    (List.range arity).map fun i => if keep = some i then r.getD i 0 else e

/-- `marks <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` on random arguments in `[-2, 2)` and on edge rows (see `crate/tests/marks.rs`);
`none` where the model has no value. -/
def marksVectorLines : List String :=
  let r := Binary32.rne
  let line (n : String) (args : List (BitVec 32)) (res : Option (BitVec 32)) : String :=
    s!"marks {n} {" ".intercalate (args.map hex32)} {(res.map hex32).getD "none"}"
  let rows (arity seed : Nat) (keep : Option Nat := none) :=
    marksRows arity 300 seed ++ marksEdges arity keep (seed + 1)
  let g (a : List (BitVec 32)) (i : Nat) : BitVec 32 := a.getD i 0
  (rows 4 11).map (fun a => line "cv_stroke_bend" a (some (bendR r (g a 0) (g a 1) (g a 2) (g a 3)))) ++
  (rows 6 12).map (fun a => line "cv_stroke_split" a
    (some (splitR r (g a 0) (g a 1) (g a 2) (g a 3) (g a 4) (g a 5)))) ++
  (rows 8 13 (some 6)).map (fun a => line "cv_stroke_outline" a
    (some (outlineR r (g a 0) (g a 1) (g a 2) (g a 3) (g a 4) (g a 5) (g a 6) (g a 7)))) ++
  (rows 1 14).map (fun a => line "cv_stroke_paint_along" a (some (alongR r (g a 0)))) ++
  (rows 1 15).map (fun a => line "cv_stroke_paint_exponent" a (some (exponentR r (g a 0)))) ++
  (rows 1 16).map (fun a => line "cv_stroke_paint_start_heap" a (startHeapR r (g a 0))) ++
  (rows 2 17).map (fun a => line "cv_stroke_paint_end_heap" a (endHeapR r (g a 0) (g a 1))) ++
  (rows 3 18).map (fun a => line "cv_stroke_paint_phase" a (some (phaseR r (g a 0) (g a 1) (g a 2)))) ++
  (rows 10 19).map (fun a => line "cv_stroke_paint_compose" a
    (some (composeR r (g a 0) (g a 1) (g a 2) (g a 3) (g a 4) (g a 5) (g a 6) (g a 7) (g a 8) (g a 9))))

example := @programs_checked
example := @bendProgram_evalWith
example := @splitProgram_evalWith
example := @outlineProgram_evalWith
example := @alongProgram_evalWith
example := @exponentProgram_evalWith
example := @startHeapProgram_evalWith
example := @endHeapProgram_evalWith
example := @phaseProgram_evalWith
example := @composeProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @absR_cases
example := @heap_chain
example := @step_edge_bits
example := @bend_checked
example := @compose_checked

def marksClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Marks.bendProgram_evalWith, splitProgram_evalWith, outlineProgram_evalWith, alongProgram_evalWith, exponentProgram_evalWith, phaseProgram_evalWith, composeProgram_evalWith (rfl), startHeapProgram_evalWith, endHeapProgram_evalWith (through heap_chain; every Evidentc.Binary32Ops); programs_checked (from bend_checked, ..., compose_checked, each decide +kernel)",
    "the nine Evidentc.Ir.F32Program programs return the f32 readings bendR, splitR, outlineR, alongR, exponentR, startHeapR, endHeapR, phaseR and composeR of KoukanEvident.Marks on every input (the two heaps: none where evidentc's exp program has none), with one rounding per literal and operation: mix, smoothstep, clamp, max and min by their WGSL definitions with <, abs(x) as x < 0 ? -x : x, step(e, 0.5) as e < 0.50000006 ? 1 : 0, length of a vec2 as sqrt(x * x + y * y), x - (-s) as x + s, pow(w, 2.0) as w * w, and exp as evidentc's Exp.program at -min(w * w, 87), the heap 0 from w * w = 87 on"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Marks.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the nine functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"abs_cases", .proven, "KoukanEvident.Marks.absR_cases (every Evidentc.Binary32Ops)",
    "abs as written returns -x where x < 0 holds and x otherwise; under round to nearest even this is abs(x) except on -0 (it returns -0) and in the sign of a NaN"⟩,
  ⟨"step_edge_bits", .proven, "KoukanEvident.Marks.step_edge_bits (decide +kernel)",
    "under Binary32.rne the literal 0.50000006 is 0x3F000001, the f32 after 0.5 (0x3F000000), so e < 0.50000006 holds exactly when e <= 0.5 for every f32 e and is false on a NaN: the value of WGSL's step(e, 0.5) on every f32 e (step_exhaustive_cpu tests the same with rustc's comparisons)"⟩,
  ⟨"negated_operands_rewritten", .assumed,
    "argument, not proven: IEEE 754 defines a - b as a + (-b), and Rust and WGSL read -s as the negation of s",
    "x - (-s) equals x + s and 0 - (-s) equals 0 + s under round to nearest even, bit for bit (smoothstep(-soft, 0.0, sd) of cv_stroke_outline). Tested through cv_stroke_outline against the reading of the original (marks_match_reading_cpu)"⟩,
  ⟨"not_generated", .unknown, "the IR has no real pow and no sin at the pin (GAPS.md 26, 30)",
    "cv_stroke_paint is not one generated function: pow(along, mix(1.2, 0.7, speed)) and sin(v * groove_f + h2 * 6.0) are computed by the caller, with its own pow and sin, between the generated parts cv_stroke_paint_along, _exponent, _phase, _start_heap, _end_heap and _compose (GAPS.md 38). The two exp calls are generated, as evidentc's Exp.program, not the target's exp"⟩,
  ⟨"step_exhaustive_cpu", .tested, "crate/tests/marks.rs step_matches_wgsl_step (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 bit pattern e",
    "e < 0.50000006 (as the generated code compares) is e <= 0.5 for every f32 e, NaN included (false)"⟩,
  ⟨"marks_match_reading_cpu", .tested, "crate/tests/marks.rs marks_match_reading (same toolchain): per function 10^7 random inputs (SplitMix64 of the index), every argument random, half of them in the ranges of the test and half in [-64, 64), and every combination of the edge values +0, -0, 1, -1, +inf, -inf, NaN for every argument but ragged, which is random in [-2, 2) in every row: 10,002,401 inputs of cv_stroke_bend, 10,117,649 of cv_stroke_split, 10,823,543 of cv_stroke_outline",
    "cv_stroke_bend, cv_stroke_split and cv_stroke_outline equal the CPU reading of the original (crate/tests/common/marks_reading.rs, built-ins by their WGSL definitions as in the model, abs as Rust's f32::abs) bit for bit on every input (NaN: both NaN)"⟩,
  ⟨"outline_soft_precondition", .tested, "crate/tests/marks.rs outline_soft_boundary (same toolchain): 0 + soft > 0 on every f32 soft in [-1, 1]; cv_stroke_outline(u, 0, 1, 2, soft, 0, 0, 0.3), where sd = |u| - 2, at soft in {+0, -0, 0x00000001, 0x007FFFFF, 0x00800000, 2^-26, 2^-25} and u in {2, -2, 1.999, 2.001, the f32 on each side of 2, 0, 3} (56 inputs)",
    "smoothstep(-soft, 0.0, sd) has a real-number precondition, soft > 0, and an f32 precondition, that its rounded edges differ: 0 - (-soft) > 0 in f32, written 0 + soft > 0. On [-1, 1] the two hold for the same soft (0 + soft rounds to soft, and to +0 at soft = -0). Where they fail, at soft = +0 or -0, the result is NaN at sd = 0 and the reading of the original is NaN there too, so marks_match_reading_cpu counts those inputs as equal; it is a hard 1 for sd < 0 and 0 for sd > 0. With soft > 0, subnormal included, the result at sd = 0 is 0, and at soft <= 2^-25 it is a hard 1 or 0 at the other points; every result equals the reading bit for bit (NaN: both NaN). A target that flushes subnormal operands to zero, which WGSL allows, would fail the f32 precondition for a subnormal soft: inferred, not run"⟩,
  ⟨"paint_composition_cpu", .tested, "crate/tests/marks.rs paint_matches_reading (same toolchain; 10^7 random inputs as for marks_match_reading and every combination of the seven edge values for all eight arguments: 15,764,801 inputs)",
    "the generated parts composed with Rust's powf and sin equal, bit for bit (NaN: both NaN), the CPU reading of cv_stroke_paint with pow(w, 2.0) read as w * w and exp read as a transcription of evidentc's Exp.program with the clamp at 87 (the model's choices); against the reading with Rust's powf and exp the test asserts no input where exactly one is NaN, at most MAX_PAINT_ULP = 32768 ULP on every input and at most MAX_PAINT_ABS = 1.2e-7 absolute on the inputs in the ranges of the test (the measured maxima, rounded up: a measurement, not a bound; the two exp differ). Printed, not asserted: how many differ (57,769)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/marks.rs model_vectors_equal_generated against `lake exe generate marks-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, negation, sqrt, floor, trunc, as u32 of an f32 in range, from_bits and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs marks_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); 2^20 random inputs per kernel (bend, split, outline, paint), every argument random, every 8th in [-64, 64) (marks_inputs)",
    "the generated WESL equals the generated Rust bit for bit for cv_stroke_bend and the six cv_stroke_paint parts, and is within 571 ULP for cv_stroke_split and 65536 ULP for cv_stroke_outline: the measured maxima, asserted (MARKS_GPU_TOLERANCE), a measurement on these inputs, not a bound; where lavapipe departs from one rounding per operation is not isolated. cv_stroke_paint_compose takes rise and wave computed on the CPU, so that the GPU's pow and sin are not part of this comparison. Printed, not asserted: 3,142 of 2^20 cv_stroke_split results differ (at most 1.07e-6 absolute) and 3,959 cv_stroke_outline results (at most 7.73e-5 absolute); the hand copy of the original on lavapipe differs from its CPU reading on 0 (bend), 31,405 (split), 14,410 (outline) and 356,840 (paint) of 2^20 results"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/marks.wesl and on crate/tests/marks_original.wgsl after the hand copies of brush.wgsl and color.wgsl (which it imports)",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files and of crate/tests/marks.rs", "CPU: 0.7 -> 0.71 in the tip of cv_stroke_split of src/marks.rs fails exactly marks_match_reading and model_vectors_equal_generated; 41 -> 42 in cv_stroke_outline fails exactly marks_match_reading and model_vectors_equal_generated; 0.14 -> 0.15 in cv_stroke_paint_compose fails exactly model_vectors_equal_generated and paint_matches_reading; dropping soft = +0 and -0 from the inputs of outline_soft_boundary fails exactly outline_soft_boundary; dropping the f32 precondition 0 + soft > 0 in crate/tests/marks.rs (taking it as always true) fails exactly outline_soft_boundary. GPU (src/marks.wesl): 41 -> 42 in cv_stroke_outline fails marks_on_gpu naming cv_stroke_outline alone, with no mismatch in cv_stroke_bend"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed marksClaims []

def marksManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "four stroke marks of koukan-art's painting-style shaders (marks.wgsl): cv_stroke_bend, cv_stroke_split and cv_stroke_outline, and cv_stroke_paint as six generated parts that a caller composes with its own pow and sin, over f32 with one rounding per literal and operation; mix, smoothstep, clamp, max, min, abs, step and length by their WGSL definitions, pow(w, 2.0) as w * w and exp as evidentc's Exp.program"),
    ("original", Json.str "original koukan-art sources, koukan-art marks.wgsl (the four functions cv_stroke_bend, cv_stroke_split, cv_stroke_paint and cv_stroke_outline, with the edge wobble of the outline as the argument ragged; a hand copy is crate/tests/marks_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 marksClaims)]

end MarksGen

/-- The commands `marks-rust`, `marks-wesl`, `marks-manifest` and `marks-vectors`. -/
def marksCommands : List (String × IO UInt32) :=
  areaCommands "marks" marksRustModule marksWeslModule marksManifest marksVectorLines
