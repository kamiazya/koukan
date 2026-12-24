import KoukanEvident.EnvelopePond
import KoukanEvident.Gen.Support
import Evidentc

/-!
The pond area of the generator (`lake exe generate pond-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.EnvelopePond`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## The reflection of sky and cloud on a pond seen from above -/

section PondGen
open KoukanEvident.EnvelopePond

def pondRustModule : String :=
  "//! The reflection of sky and cloud on still water seen from above, of the \"envelope\" technique\n" ++
  "//! of koukan-art's impressionist painting-style shaders (`impression.wgsl`): `envelope_pond_r`,\n" ++
  "//! `_g`, `_b`, the components of the reflected colour; `pond_y` is floored to 0.001 where\n" ++
  "//! `0 <= pond_y < 0.001` or it is a NaN. Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: pond-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def pondWeslModule : String :=
  "// The reflection of sky and cloud on still water seen from above, of the \"envelope\" technique of\n" ++
  "// koukan-art's impressionist painting-style shaders (impression.wgsl): envelope_pond_r, _g, _b, the\n" ++
  "// components of the reflected colour; pond_y is floored to 0.001 where 0 <= pond_y < 0.001 or it\n" ++
  "// is a NaN. Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not\n" ++
  "// edit. Claims: pond-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- 12 values of `pond_y` around the floor: `+0`, `-0`, the smallest subnormal, `1e-38`, the
smallest normal, the `f32` below `0.001`, `0.001`, the `f32` above it, two NaNs, `-1e-38` and
`-0.5`. -/
def pondEdges : List (BitVec 32) :=
  [0x00000000, 0x80000000, 0x00000001, 0x006CE3EE, 0x00800000, 0x3A83126E, 0x3A83126F, 0x3A831270,
   0x7FC00000, 0xFFC00000, 0x806CE3EE, 0xBF000000]

#guard pondEdges.length = 12

/-- `pond <function> <cr> <cg> <cb> <px> <py> <pond_x> <pond_y> <night> <result>` in hex bits: the
model's results under `Binary32.rne` on a grid (see `crate/tests/pond.rs`): colour components in
`{0, 1/4, 1/2, 1}`, `p` in `{(0, 0), (517.25, 1033.5)}`, `(pond_x, pond_y)` in
`{(1/2, 1), (1, 24)}`, `night` in `{0, 1}`; three functions (1536 lines); and the 12 values of
`pondEdges` as `pond_y`, with the colour `(1/2, 1/4, 1)`, both `p`, `pond_x = 1` and `night = 0`
(72 lines). -/
def pondVectorLines (_ : Unit) : List String :=
  let cs := [colorArg 0 0, colorArg 1 2, colorArg 1 1, colorArg 1 0]
  let ps := [(colorArg 0 0, colorArg 0 0), (colorArg 2069 2, colorArg 2067 1)]
  let ws := [(colorArg 1 1, colorArg 1 0), (colorArg 1 0, colorArg 24 0)]
  let ns := [colorArg 0 0, colorArg 1 0]
  let o := Binary32.rne
  let lines (r g b px py wx wy n : BitVec 32) : List String :=
    let args := s!"{hex32 r} {hex32 g} {hex32 b} {hex32 px} {hex32 py} {hex32 wx} {hex32 wy} {hex32 n}"
    [s!"pond envelope_pond_r {args} {hex32 (pondR o r g b px py wx wy n)}",
     s!"pond envelope_pond_g {args} {hex32 (pondG o r g b px py wx wy n)}",
     s!"pond envelope_pond_b {args} {hex32 (pondB o r g b px py wx wy n)}"]
  (cs.flatMap fun r => cs.flatMap fun g => cs.flatMap fun b => ps.flatMap fun (px, py) =>
    ws.flatMap fun (wx, wy) => ns.flatMap fun n => lines r g b px py wx wy n) ++
  (pondEdges.flatMap fun wy => ps.flatMap fun (px, py) =>
    lines (colorArg 1 1) (colorArg 1 2) (colorArg 1 0) px py (colorArg 1 0) wy (colorArg 0 0))

example := @programs_checked
example := @rProgram_evalWith
example := @gProgram_evalWith
example := @bProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @not_negative
example := @zero_weight
example := @KoukanEvident.Color.maxZero_not_lt
example := @floorY_of_kept
example := @floorY_of_low
example := @pond_kept_of_le_half
example := @pond_kept_of_neg
example := @pond_floor_of_low
example := @pond_floor_of_nan

def pondClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.EnvelopePond.rProgram_evalWith, gProgram_evalWith, bProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the three Evidentc.Ir.F32Program programs envelope_pond_r, _g, _b return the f32 readings pondR, pondG, pondB of KoukanEvident.EnvelopePond on every input, with one rounding per literal and operation: pond_y floored as (0.001 < pond_y) ? pond_y : ((pond_y < 0) ? pond_y : 0.001) before it is used, max(x, 0) as (x < 0) ? 0 : x, oklab and from_oklab as KoukanEvident.Color's (dot left to right, the cube root cbrtR in place of pow(x, 1/3), negative coefficients as subtractions), value_noise as Color's (floor as the IR's floor, fract(x) = x - floor(x)), smoothstep(0.45, 0.75, x) = (u * u) * (3 - 2 * u) with u = clamp((x - 0.45) / (0.75 - 0.45), 0, 1), clamp(x, lo, hi) as (hi < x) ? hi : ((x < lo) ? lo : x), mix(a, b, t) = a * (1 - t) + b * t, and -0.07 as the negation of 0.07"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.EnvelopePond.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the three functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"checked_cost", .tested,
    "measured once by hand, not by check.sh: lake build KoukanEvident.EnvelopePond (Lean v4.19.0, x86_64 Linux, one run): about 110 s and a peak resident memory of 10.2 GB; the module up to programs_checked alone (decide +kernel on the three programs), a peak of 10.0 GB. check.sh builds the module but does not measure its time or memory; not re-measured on the current Lean",
    "the kernel check of evidentc's F32Program.checked on these programs (about 200 declarations each) is the heaviest part of the module; check.sh builds it alone (GAPS.md 43)"⟩,
  ⟨"not_negative", .proven, "KoukanEvident.EnvelopePond.not_negative (through Color.maxZero_not_lt; no Lean.ofReduceBool)",
    "on every interface on which 0 < 0 is false (Binary32.rne among them), no component is below 0 on any input (a component may be -0 or a NaN)"⟩,
  ⟨"zero_weight", .proven, "KoukanEvident.EnvelopePond.zero_weight (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, with pond_x = 0 the three components equal from_oklab(oklab(c)) for c in {0, 1/4, ..., 1}^3, p in {(0, 0), (37, 123)}, pond_y in {1, 8} and night in {0, 1} (1000 points)"⟩,
  ⟨"floor_unchanged_from_half", .proven, "KoukanEvident.EnvelopePond.floorY_of_kept (every Evidentc.Binary32Ops), pond_kept_of_le_half (Binary32.rne)",
    "where 0.001 < pond_y or pond_y < 0 the floor changes nothing. Under Binary32.rne, for every pond_y with 0.5 <= pond_y (IEEE 754 compareQuietLessEqual), so on the tests' [0.5, 64], the three components are those of the reading without the floor (pondAt, the program before koukan #33), bit for bit"⟩,
  ⟨"floor_negative_unchanged", .proven, "KoukanEvident.EnvelopePond.pond_kept_of_neg (Binary32.rne)",
    "for every pond_y < 0 (negative numbers and -inf) the components are those of the reading without the floor, a NaN where it gives one (for example pond_y = -1e-38 with p = (517.25, 1033.5)). No claim that a negative pond_y gives a meaningful or finite colour"⟩,
  ⟨"floor_low", .proven, "KoukanEvident.EnvelopePond.floorY_of_low (every Evidentc.Binary32Ops), pond_floor_of_low, pond_floor_of_nan (Binary32.rne)",
    "for every pond_y with 0 <= pond_y < 0.001 (+0, -0, the subnormal numbers, 1e-38, up to the f32 below 0.001) and for every NaN pond_y, the three components are those at pond_y = 0.001, bit for bit. The original and the earlier program give a NaN in every component at pond_y = ±0 and at tiny positive values (koukan #33). pond_y has no range in the original (a field of a parameter struct the library does not set), so the floor is a choice of the port, like the floor 0.001 of the brush's half length"⟩,
  ⟨"floor_finite", .tested, "crate/tests/pond.rs floor_boundary (rustc 1.97.1, x86_64-unknown-linux-gnu): pond_y in {+0, -0, 0x00000001, 1e-38, 0x00800000, the f32 below 0.001, the NaNs 0x7fc00000, 0xffc00000, 0x7f800001, 0xffffffff} (floored) and {0.001, the f32 after it, 0.5, 64, -1e-38, -0.5} (kept), with colours on {-0.25, 0, 1/2, 1, 1.25}^3, p in {(0, 0), (517.25, 1033.5), (4095, 4095)}, pond_x in {0, 1}, night in {0, 1}",
    "on these inputs the components at the floored pond_y equal those at 0.001 bit for bit and are not NaN, while the reading of the original gives a NaN in every component at pond_y = ±0 (asserted); at the kept pond_y they equal the reading with the generated cube root bit for bit (NaN: both NaN). Not tested: p far beyond 4096, where p / 0.001 may overflow and give a NaN"⟩,
  ⟨"negative_literals_rewritten", .assumed,
    "argument, not proven (GAPS.md 32): round to nearest even is symmetric",
    "the original's dot products with negative coefficients in oklab and from_oklab equal the generated subtractions under Binary32.rne except, possibly, in the sign of a zero result. Tested through the whole function by reading_with_generated_cbrt_cpu"⟩,
  ⟨"reading_with_generated_cbrt_cpu", .tested,
    "crate/tests/pond.rs matches_reading_with_generated_cbrt (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): the grid of 65,536 inputs (colours on k / 15, p in {(0, 0), (517.25, 1033.5)}, pond_x in {0.5, 1}, pond_y in {1, 24}, night in {0, 1}) and 10^7 random inputs with c in [-0.25, 1.25]^3, p in [0, 4096)^2, pond_x in [0, 1], pond_y in [0.5, 64], night in [0, 1]",
    "the three functions equal, bit for bit on every component, the CPU reading of the original (crate/tests/common/pond_reading.rs) with its cube root line replaced by the generated cube root oklab_cbrt"⟩,
  ⟨"reading_cpu", .tested,
    "crate/tests/pond.rs against_reading (same toolchain and inputs) against the CPU reading of the original with pow(x, 1/3) as Rust's powf",
    "no NaN on either side, and every component within 6.0e-6 of the reading (asserted; the measured maximum, rounded up, not a bound). The counts and the ULP distances are measurements in README.md, not claims"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/pond.rs model_vectors_equal_generated against `lake exe generate pond-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these 1608 results (536 inputs, three functions; 24 of the inputs with pond_y around the floor), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, floor, negation and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs pond_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: the grid of 65,536 inputs of crate/tests/pond.rs and 2^20 random inputs in its ranges (1,114,112 inputs, 3,342,336 results)",
    "the generated WESL is within 1.5e-6 of the generated Rust on every component, with no NaN on one side alone (asserted; the measured maximum, rounded up, not a bound). The original on lavapipe is a measurement in README.md, not a claim"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/pond.wesl and on crate/tests/color_original.wgsl followed by crate/tests/pond_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: 911. -> 912. in the noise point of envelope_pond_g fails exactly matches_reading_with_generated_cbrt, against_reading, floor_boundary and model_vectors_equal_generated; 0.6 -> 0.6000001 in the night weight of envelope_pond_b fails exactly matches_reading_with_generated_cbrt, floor_boundary and model_vectors_equal_generated; dividing px by pond_y instead of the floored ys in envelope_pond_r fails exactly model_vectors_equal_generated and floor_boundary. GPU: 0.6 -> 0.61 in the night weight of envelope_pond_r in src/pond.wesl fails pond_on_gpu on envelope_pond_r alone"⟩,
  ⟨"texture_decision_not_modelled", .unknown, "not ported",
    "the original's texture reads (textureDimensions, bundle_at, kind_of, sb_base, sb_under), the decision whether to apply the reflection, and the computation of p from uv and the texture size; the caller supplies them"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"real_error_bound", .unknown, "not proved", "no bound of the f32 result against the same formula over the real numbers; the test prints the measured largest difference only"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed pondClaims []

def pondManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the reflection of sky and cloud on still water seen from above, of the envelope technique of koukan-art's impressionist painting-style shaders (impression.wgsl, the arithmetic of the reflection branch of its pond function): with lab = oklab(max(c, 0)), cloud = smoothstep(0.45, 0.75, value_noise(p / (pond_y, 0.45 * pond_y) + 911)), water = (clamp(lab.L + 0.12, 0.35, 0.7), 0.012, -0.07), sky = (0.86, 0.025, 0.012), refl = mix(water, sky, cloud), the result is max(from_oklab(mix(lab, refl, pond_x * (1 - 0.6 * night))), 0), one function per component (envelope_pond_r, _g, _b), over f32 with one rounding per literal and operation; oklab, from_oklab and value_noise are those of the colour helpers (KoukanEvident.Color: the cube root cbrtR in place of pow(x, 1/3), dot left to right, negative coefficients as subtractions, fract(x) = x - floor(x)), smoothstep, clamp and mix by their WGSL definitions. The texture reads of the original, and the decision whether to apply the reflection, are not modelled: the caller makes it. p, pond_x, pond_y (fields of a parameter struct the library does not set) and night (a uniform in the original) are arguments. The port floors pond_y to 0.001 where 0 <= pond_y < 0.001 or pond_y is a NaN (the original divides by it); elsewhere pond_y is used as given"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/impression.wgsl (git blob ec1883573f2cfb8efbf79edce6a994f7e19b2e7b; the reflection branch of its pond function after its texture reads, with p, pond and night as arguments; a hand copy is crate/tests/pond_original.wgsl, which needs crate/tests/color_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 pondClaims)]

end PondGen

/-- The commands `pond-rust`, `pond-wesl`, `pond-manifest` and `pond-vectors`. -/
def pondCommands : List (String × IO UInt32) :=
  areaCommands "pond" pondRustModule pondWeslModule pondManifest pondVectorLines
