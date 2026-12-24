import KoukanEvident.Grading
import KoukanEvident.Gen.Support
import Evidentc

/-!
The grading area of the generator (`lake exe generate grading-*`): the Rust and WESL modules, the
test vectors, the claims and the manifest of `KoukanEvident.Grading`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## Colour grading: white balance and vignette parameters -/

section GradingGen
open KoukanEvident.Grading

def gradingRustModule : String :=
  "//! Colour grading of koukan-art (`grading.rs`, derived from Google Filament 1.77, Apache License\n" ++
  "//! 2.0): the white balance matrices `grading_in`, `grading_out` and `white_balance`, one function\n" ++
  "//! per entry (`_ij`: row i, column j), and the vignette parameters `vignette_mid_point`,\n" ++
  "//! `vignette_radius` and `vignette_aspect`. Generated from a Lean model by koukan-evident through\n" ++
  "//! the shared IR of evidentc; do not edit. Claims: grading-manifest.json.\n//!\n" ++
  "//! Derived from Filament (filament/src/details/ColorGrading.cpp and ColorSpaceUtils.h, Copyright\n" ++
  "//! (C) 2020 The Android Open Source Project; PostProcessManager.cpp, Copyright (C) 2016 The\n" ++
  "//! Android Open Source Project; shaders/src/inline_vignette.fs), licensed under the Apache\n" ++
  "//! License, Version 2.0\n" ++
  "//! (crates/original/koukan-art/LICENSE-Apache-2.0). Changed: ported to f32 programs, one\n" ++
  "//! function per matrix entry and vignette parameter; `vignette_radius` takes a negative roundness\n" ++
  "//! as 0.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def gradingWeslModule : String :=
  "// Colour grading of koukan-art (grading.rs, derived from Google Filament 1.77, Apache License\n" ++
  "// 2.0): the white balance matrices grading_in, grading_out and white_balance, one function per\n" ++
  "// entry (_ij: row i, column j), and the vignette parameters vignette_mid_point, vignette_radius\n" ++
  "// and vignette_aspect. Generated from a Lean model by koukan-evident through the shared IR of\n" ++
  "// evidentc; do not edit. Claims: grading-manifest.json. WGSL only; no WESL-only syntax.\n//\n" ++
  "// Derived from Filament (filament/src/details/ColorGrading.cpp and ColorSpaceUtils.h, Copyright\n" ++
  "// (C) 2020 The Android Open Source Project; PostProcessManager.cpp, Copyright (C) 2016 The\n" ++
  "// Android Open Source Project; shaders/src/inline_vignette.fs), licensed under the Apache\n" ++
  "// License, Version 2.0\n" ++
  "// (crates/original/koukan-art/LICENSE-Apache-2.0). Changed: ported to f32 programs, one\n" ++
  "// function per matrix entry and vignette parameter; vignette_radius takes a negative roundness\n" ++
  "// as 0.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- 10 roundness values outside `[0, 1]` or on its edges, for `vignette_radius`: `-0`, `-1e-30`,
`-0.5`, the negative subnormal closest to `0`, `-inf`, the `f32` after `1`, `1.5`, `+inf` and two
NaNs. -/
def radiusEdges : List (BitVec 32) :=
  [0x80000000, 0x8DA24260, 0xBF000000, 0x80000001, 0xFF800000, 0x3F800001, 0x3FC00000, 0x7F800000,
   0x7FC00000, 0xFFC00000]

#guard radiusEdges.length = 10

/-- `grading <function> <arguments> <result>` in hex bits: the programs evaluated under
`Binary32.rne` (equal to the readings by the `_evalWith` theorems), on grids (see
`crate/tests/grading.rs`). The `u32` arguments of `vignette_aspect` are hex words too.
`vignette_radius` also on the 10 roundness values of `radiusEdges`. -/
def gradingVectorLines (_ : Unit) : List String :=
  let line (n : String) (args : List (BitVec 32)) (r : Option (BitVec 32)) : String :=
    s!"grading {n} {" ".intercalate (args.map hex32)} {match r with | some b => hex32 b | none => "none"}"
  let ts := (List.range 49).map (fun i => if i ≥ 24 then colorArg (i - 24) 4 else colorArg (24 - i) 4 true) ++
    [0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000]
  let ij := (List.range 3).flatMap fun i => (List.range 3).map fun j => (i, j)
  let q := (List.range 5).map fun i => colorArg i 2
  let sizes : List (BitVec 32 × BitVec 32) := [(0, 0), (1, 0), (1920, 1080), (1080, 2400), (4096, 1)]
  let ev (p : Evidentc.Ir.F32Program) (args : List (BitVec 32 ⊕ BitVec 32)) := p.evalWith Binary32.rne args
  ts.flatMap (fun t => ij.flatMap fun (i, j) =>
    [line s!"grading_in_{i}{j}" [t] (ev (gradingInProgram i j) [.inr t]),
     line s!"white_balance_{i}{j}" [t] (ev (whiteBalanceProgram i j) [.inr t])]) ++
  ij.map (fun (i, j) => line s!"grading_out_{i}{j}" [] (ev (gradingOutProgram i j) [])) ++
  q.flatMap (fun m => q.flatMap fun r => q.map fun f =>
    line "vignette_mid_point" [m, r, f] (ev vMidProgram [.inr m, .inr r, .inr f])) ++
  (q ++ radiusEdges).flatMap (fun r => q.map fun f =>
    line "vignette_radius" [r, f] (ev vRadiusProgram [.inr r, .inr f])) ++
  q.flatMap (fun r => sizes.map fun (w, h) =>
    line "vignette_aspect" [r, w, h] (ev vAspectProgram [.inr r, .inl w, .inl h]))

example := @programs_checked
example := @gradingInProgram_evalWith
example := @gradingOutProgram_evalWith
example := @whiteBalanceProgram_evalWith
example := @vMidProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @gradingK_of_unordered
example := @gradingIn_unordered
example := @neg_literals_exact
example := @vRadiusProgram_evalWith
example := @vAspectProgram_evalWith
example := @gradingIn_of_above
example := @gradingIn_of_below
example := @white_balance_zero
example := @vRadius_of_not_neg
example := @vRadius_of_neg
example := @vRadius_of_not_lt_half
example := @vRadius_of_nonneg
example := @vRadius_of_lt_zero
example := @vRadius_of_above_one
example := @vRadius_of_nan

def gradingClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Grading.gradingInProgram_evalWith, gradingOutProgram_evalWith, whiteBalanceProgram_evalWith (rfl per entry), vMidProgram_evalWith, vRadiusProgram_evalWith, vAspectProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the 30 Evidentc.Ir.F32Program programs return the entries of the f32 readings gradingIn, gradingOut, whiteBalance, vMid, vRadius and vAspect of KoukanEvident.Grading on every input, with one rounding per literal and operation in glam 0.33's order (Mat3 * Vec3 as (c0 x + c1 y) + c2 z over the columns, Mat3 * Mat3 per column, the literal zeros of from_diagonal multiplied), a negative literal -c as the negation of c, f32::max and f32::min of a value and a literal as one comparison that returns the literal on a NaN, f32::clamp(-1, 1) as FExpr.clamp, and height.max(1) as a u32 select"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Grading.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the 30 functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"neg_literals_exact", .proven, "KoukanEvident.Grading.neg_literals_exact (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, 0 - c is the sign flip of the f32 of c for every negative literal -c of the six matrices: the value Rust gives -c, and the value of the IR's negation of c that the programs use"⟩,
  ⟨"unordered_temperature", .proven,
    "KoukanEvident.Grading.gradingK_of_unordered (every Evidentc.Binary32Ops with 0 < 0 false), gradingIn_of_above, gradingIn_of_below; gradingIn_unordered (Binary32.rne, comparisons by decide)",
    "grading_in depends on the clamped temperature k only through k.max(0) and k.min(0); every k neither above nor below 0 gives the matrix of +0, so under Binary32.rne grading_in of a NaN (0x7FC00000, 0xFFC00000, 0x7F800001, 0xFF800001) and of -0 is grading_in(+0); above 1 it is grading_in(1), below -1 grading_in(-1)"⟩,
  ⟨"white_balance_zero", .proven, "KoukanEvident.Grading.white_balance_zero (native_decide)",
    "under Binary32.rne, white_balance(0) is not the identity: its diagonal is 0x3f800514, 0x3f7ff7d4, 0x3f8011b2 (1 + 1.55e-4, 1 - 5.2e-7, 1 + 5.4e-4) and its largest off-diagonal entry 0x39c78f30 (3.8e-4). The f32 roundings of the original, which the generated code keeps (white_balance_cpu), and the chromaticity x = D65_X through the D-series curve, which does not give the y of D65 exactly, both contribute; how much each does is not measured"⟩,
  ⟨"glam_order", .assumed,
    "glam 0.33.0 and 0.33.12 source (src/f32/mat3.rs mul_vec3, Mul for Mat3, from_diagonal; src/f32/vec3.rs Div, Mul<f32>, Add), read by hand; the version of glam the original builds with is not recorded here",
    "the original computes its matrices in the order described in ir_programs_denote_f32_reading, without fused multiply-add"⟩,
  ⟨"white_balance_cpu", .tested, "crate/tests/grading.rs matrices_against_original (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu), against the copy of the original compiled on the glam stand-in crate/tests/common/glam_shim.rs: every 16th f32 bit pattern in [-1, 1] (both signs), every 2^16-th bit pattern of all 2^32 and the edges (133,234,698 temperatures)",
    "the 9 entries of grading_in and of white_balance equal the original bit for bit on every one of these temperatures (NaN: both NaN), and the 9 of grading_out equal the original too; grading_in of each of the 257 NaN temperatures among them equals grading_in(+0) bit for bit (asserted). That the stand-in computes as glam does is glam_order"⟩,
  ⟨"vignette_cpu", .tested, "crate/tests/grading.rs vignette_against_original (same toolchain and stand-in): (mid_point, roundness, feather) in {-0.5, 0, 0.25, 0.5, 0.75, 1, 1.5, NaN}^3 with 8 sizes including 0 and u32::MAX, and 10^7 random inputs (xorshift64*) in [-0.5, 1.5)^3 with sizes below 2^14 (10,004,096 inputs)", "vignette_mid_point and vignette_aspect equal x and z of the original vignette_parameters bit for bit on these inputs (NaN: both NaN); vignette_radius equals y of the original where roundness < 0 is false, and y of the original at roundness +0 where roundness < 0, where the original gives a NaN (asserted for every such input)"⟩,
  ⟨"radius_unclamped_from_zero", .proven, "KoukanEvident.Grading.vRadius_of_not_neg (every Evidentc.Binary32Ops), vRadius_of_nonneg (Binary32.rne)",
    "where roundness < 0 is false the clamp of the roundness changes nothing: vignette_radius is the reading without it, radiusOf(ovalR(roundness)), the program before koukan #33. Under Binary32.rne this holds for every roundness with 0 <= roundness (IEEE 754 compareQuietLessEqual), so on [0, 1], -0 and +0 included, no bit changes"⟩,
  ⟨"radius_below_zero", .proven, "KoukanEvident.Grading.vRadius_of_neg (every Evidentc.Binary32Ops), vRadius_of_lt_zero (Binary32.rne)",
    "for every roundness < 0 (negative numbers and -inf, not -0) vignette_radius is its value at roundness +0, as upstream Filament's saturate of the roundness gives; the original and the earlier program give a NaN there (the sqrt of a negative oval)"⟩,
  ⟨"radius_above_one_and_nan", .proven, "KoukanEvident.Grading.vRadius_of_not_lt_half (every Evidentc.Binary32Ops), vRadius_of_above_one, vRadius_of_nan (Binary32.rne)",
    "for every roundness above 1 and every NaN roundness vignette_radius is its value at roundness 1: the upper end of a clamp to [0, 1] changes nothing, because ovalR's min(roundness, 0.5) already gives oval = 1 from 0.5 on and for a NaN. Unchanged from the original and the earlier program. Whether upstream's saturate maps a NaN to 0 or 1 is not checked here"⟩,
  ⟨"radius_every_roundness", .tested, "crate/tests/grading.rs radius_every_roundness (same toolchain): every f32 bit pattern of roundness (2^32) with feather in {0, 0.5, 1}",
    "vignette_radius equals the original's y bit for bit where roundness is in [0, 1] (-0 included), its y at roundness +0 where roundness < 0, and its y at roundness 1 above 1 and for every NaN; no result is a NaN. The theorems above cover the same cases; this tests rust_f32_is_rne on them and that the original gives a NaN for every roundness < 0 with these feathers"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/grading.rs model_vectors_equal_generated against `lake exe generate grading-vectors` (compiled Lean evaluation of the programs under Binary32.rne)",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, negation, sqrt, as f32 from u32 and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs grading_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: every 4096th f32 bit pattern in [-1, 1] (both signs), every 2^20-th bit pattern and the edges (524,295 temperatures); 2^20 random (mid_point, roundness, feather) in [-0.5, 1.5)^3 on the grid 2^-15, with width and height below 2^14; vignette_radius_fine_on_gpu: 2^20 random (roundness, feather) in [0, 1)^2 on the grid 2^-24",
    "grading_out equals the generated Rust bit for bit, and so do vignette_mid_point and vignette_radius on the 2^20 random inputs on the grid 2^-15, not tested on every f32: on the grid 2^-24 vignette_radius is within 4 ULP of it (the measured maximum, asserted; not a bound); the entries of grading_in and white_balance are within 1.7e-6 absolute and vignette_aspect within 2.0e-3 absolute (the measured maxima rounded up, asserted), with no mismatch in grading_out: a measurement on these inputs, not a bound. Where lavapipe departs from one rounding per operation is not isolated (fused multiply-add or reassociation of a sum of products). Printed, not asserted: the entries of grading_in and white_balance differ on up to 99% of the temperatures, by at most 1.606e-6 absolute (some entries near 0 change sign); vignette_aspect differs on 118,378 of the 2^20 inputs, by at most 1.953e-3 absolute (one ULP of 16384)"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/grading.wesl",
    "the emitted Rust compiles without warnings, and the emitted WESL validates as a WGSL module with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: -0.6666738 -> -0.6666739 in white_balance_01 of src/grading.rs fails exactly matrices_against_original and model_vectors_equal_generated; 4 -> 4.01 in vignette_radius fails exactly model_vectors_equal_generated, vignette_against_original and radius_every_roundness; removing the clamp of the roundness of vignette_radius fails them too. GPU (src/grading.wesl): 1.7166634 -> 1.7176634 in white_balance_01 fails grading_on_gpu naming white_balance_01 alone, with no mismatch in grading_out_00; 4 -> 4.01 in vignette_radius fails it naming vignette_radius alone, with no mismatch in vignette_mid_point, and fails vignette_radius_fine_on_gpu. A change of a matrix entry below the tolerance 1.7e-6 is not detected on the GPU"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"not_ported", .unknown, "not ported",
    "vignette_at (real powers, GAPS.md 30) and LUMINANCE_REC2020; the original returns Mat3 and Vec4 and takes a Vignette, the generated functions return one entry each and take scalars (GAPS.md 31)"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed gradingClaims []

def gradingManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "colour grading of koukan-art (grading.rs, derived from Google Filament 1.77: ColorGrading.cpp and ColorSpaceUtils.h, Copyright (C) 2020 The Android Open Source Project; PostProcessManager.cpp, Copyright (C) 2016 The Android Open Source Project; inline_vignette.fs; Apache License 2.0): grading_in, grading_out and white_balance (CIECAT16 white balance through linear Rec. 2020) entry by entry, and the vignette parameters mid point, radius and aspect, over f32 with one rounding per literal and operation in glam 0.33's order; the radius takes a negative roundness as 0, the lower end of upstream Filament's clamp of the roundness to [0, 1], which the original lacks"),
    ("original", Json.str "original koukan-art sources, koukan-art/src/grading.rs (git blob 6aeb96daddacfbb636fc8019f988ea77155244e9; a hand copy is crates/original/koukan-art/src/grading.rs)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 gradingClaims)]

end GradingGen

/-- The commands `grading-rust`, `grading-wesl`, `grading-manifest` and `grading-vectors`. -/
def gradingCommands : List (String × IO UInt32) :=
  areaCommands "grading" gradingRustModule gradingWeslModule gradingManifest gradingVectorLines
