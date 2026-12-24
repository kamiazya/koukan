import KoukanEvident.Brush
import KoukanEvident.Gen.Support
import Evidentc

/-!
The brush area of the generator (`lake exe generate brush-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.Brush`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## The width shape of one brush stroke -/

section BrushGen
open KoukanEvident.Brush

def brushRustModule : String :=
  "//! The width shape of one brush stroke of koukan-art's painting-style shaders (`brush.wgsl`):\n" ++
  "//! `cv_stroke_lift` and `cv_stroke_width`. Generated from a Lean model by koukan-evident through\n" ++
  "//! the shared IR of evidentc; do not edit. Claims: brush-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def brushWeslModule : String :=
  "// The width shape of one brush stroke of koukan-art's painting-style shaders (brush.wgsl):\n" ++
  "// cv_stroke_lift and cv_stroke_width. Generated from a Lean model by koukan-evident through the\n" ++
  "// shared IR of evidentc; do not edit. Claims: brush-manifest.json. WGSL only; no WESL-only\n" ++
  "// syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `brush <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` (`liftR`, `widthR`) on grids (see `crate/tests/brush.rs`). -/
def brushVectorLines (_ : Unit) : List String :=
  let line (n : String) (args : List (BitVec 32)) (r : BitVec 32) : String :=
    s!"brush {n} {" ".intercalate (args.map hex32)} {hex32 r}"
  let speeds := (List.range 33).map fun i => colorArg i 5
  let ts := (List.range 25).map fun i => if i ≥ 12 then colorArg (i - 12) 3 else colorArg (12 - i) 3 true
  let sp := (List.range 5).map fun i => colorArg i 2
  let wides := [colorArg 0 0, colorArg 1 3, colorArg 1 0, colorArg 4 0]
  let halves := [colorArg 0 0, colorArg 1 10, colorArg 1 0, colorArg 8 0]
  let edges : List (BitVec 32) := [0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000]
  (speeds ++ edges).map (fun s => line "cv_stroke_lift" [s] (liftR Binary32.rne s)) ++
  (ts ++ edges).flatMap fun t => sp.flatMap fun s => wides.flatMap fun w => halves.map fun h =>
    line "cv_stroke_width" [t, s, w, h] (widthR Binary32.rne t s w h)

example := @programs_checked
example := @liftProgram_evalWith
example := @widthProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @clamp01_cases
example := @lift_ends
example := @width_at_entry

def brushClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Brush.liftProgram_evalWith, widthProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the Evidentc.Ir.F32Program programs cv_stroke_lift and cv_stroke_width return the f32 readings liftR and widthR of KoukanEvident.Brush on every input, with one rounding per literal and operation: mix(a, b, t) = a * (1 - t) + b * t, smoothstep(lo, hi, x) = (u * u) * (3 - 2 * u) with u = clamp((x - lo) / (hi - lo), 0, 1), clamp and max by their WGSL definitions with <, t - (-1) as t + 1, (-0.6) - (-1) as 1 - 0.6, and pow(w, 2.0) as w * w"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Brush.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the two functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"clamp_cases", .proven, "KoukanEvident.Brush.clamp01_cases (every Evidentc.Binary32Ops)",
    "each clamp of cv_stroke_width returns 1, 0, or its argument when that is neither above 1 nor below 0 by the interface's <"⟩,
  ⟨"lift_ends", .proven, "KoukanEvident.Brush.lift_ends (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, cv_stroke_lift(0) is the f32 0.5 and cv_stroke_lift(1) the f32 0.05"⟩,
  ⟨"width_at_entry", .proven, "KoukanEvident.Brush.width_at_entry (native_decide)",
    "under Binary32.rne, cv_stroke_width(-1, speed, wide, half_len) = 0x3F25E355 (about 0.648, the f32 product 1.08 * 0.6) for speed in {0, 1/8, ..., 1} and wide, half_len in {1/8, ..., 4} (9216 points)"⟩,
  ⟨"negated_operands_rewritten", .assumed,
    "argument, not proven: IEEE 754 defines a - b as a + (-b), and Rust and WGSL read the literal -c as the negated f32 of c",
    "t - (-1.0) equals t + 1.0 and (-0.6) - (-1.0) equals 1.0 - 0.6 under round to nearest even, bit for bit. Tested through cv_stroke_width against the reading of the original (width_rewrite_cpu)"⟩,
  ⟨"pow_two_as_square", .assumed,
    "a modelling choice, not a claim about the original: WGSL bounds pow(x, y) only through exp2(y * log2(x)); the IR has no real power (GAPS.md 30)",
    "the generated code computes pow(w, 2.0) as the correctly rounded w * w; the original's pow is whatever the target's pow gives"⟩,
  ⟨"width_rewrite_cpu", .tested, "crate/tests/brush.rs width_rewrite_matches_reading (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): the grid of the test and 10^7 random inputs (xorshift64*) and every f32 bit pattern t with (speed, wide, half_len) = (0.5, 1, 2)",
    "cv_stroke_lift and cv_stroke_width equal the CPU reading of the original (crate/tests/common/brush_reading.rs) with pow(w, 2.0) read as w * w, bit for bit on every input (NaN: both NaN)"⟩,
  ⟨"width_measured_cpu", .tested, "crate/tests/brush.rs width_matches_original_reading (same toolchain; the grid of the test and 10^7 random inputs; and every f32 w in [0, 1] for powf(w, 2) against w * w; glibc 2.39)",
    "cv_stroke_width is within MAX_POWF_ULP = 4 ULP of the CPU reading of the original with pow as Rust's powf on these inputs, and powf(w, 2) within MAX_SQUARE_ULP = 1 ULP of w * w on every f32 w in [0, 1] (asserted; the measured maxima, not bounds). Printed, not asserted: the widths differ on 484 of 10,732,088 inputs, the squares on 386,499 of 1,065,353,217 w. All are properties of this libm's powf, not of the WGSL pow. Correction: this claim stated 0 ULP and equality on every w, which is false: the compiler had replaced powf(w, 2.0) by w * w, so the test compared w * w with itself"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/brush.rs model_vectors_equal_generated against `lake exe generate brush-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, sqrt and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs brush_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: t in [-1.5, 1.5] by 1/64 x speed in {0, 1/8, ..., 1} x 5 widths x 5 half lengths (43,425), 2^20 random (t, speed, wide, half_len) in [-1.5, 1.5) x [0, 1) x [0, 4)^2, and every 1024th f32 bit pattern of t with (speed, wide, half_len) = (0.5, 1, 2): 5,286,305 inputs",
    "the generated WESL equals the generated Rust bit for bit for both functions on every one of these inputs (NaN: both NaN; the test asserts 0 ULP). Printed, not asserted: the hand copy of the original on lavapipe differs from its CPU reading (pow as Rust powf) on 316,991 results of cv_stroke_lift (at most 6 ULP) and 143,136 of cv_stroke_width, 16,382 of them a NaN t, where lavapipe gives 0.648 and the CPU reading NaN"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/brush.wesl and on crate/tests/brush_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: 0.08 -> 0.09 in cv_stroke_width of src/brush.rs fails exactly model_vectors_equal_generated, width_matches_original_reading and width_rewrite_matches_reading; 0.05 -> 0.06 in cv_stroke_lift fails exactly model_vectors_equal_generated and width_rewrite_matches_reading. GPU: 0.08 -> 0.09 in cv_stroke_width of src/brush.wesl fails brush_on_gpu naming cv_stroke_width alone, with no mismatch in cv_stroke_lift"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed brushClaims []

def brushManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the width shape of one brush stroke of koukan-art's painting-style shaders (brush.wgsl): cv_stroke_lift(speed) = mix(0.5, 0.05, speed) and cv_stroke_width(t, speed, wide, half_len), over f32 with one rounding per literal and operation; mix, smoothstep, clamp and max by their WGSL definitions, and pow(w, 2.0) as w * w"),
    ("original", Json.str "original koukan-art sources, koukan-art/shaders/brush.wgsl (git blob bb3bef853ab110349114935d0cd362b42cf100f5; both functions; a hand copy is crate/tests/brush_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 brushClaims)]

end BrushGen

/-- The commands `brush-rust`, `brush-wesl`, `brush-manifest` and `brush-vectors`. -/
def brushCommands : List (String × IO UInt32) :=
  areaCommands "brush" brushRustModule brushWeslModule brushManifest brushVectorLines
