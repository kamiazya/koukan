import KoukanEvident.Color
import KoukanEvident.Gen.Support
import Evidentc

/-!
The colour area of the generator (`lake exe generate color-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.Color`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## The colour and noise helpers of the painting-style shaders -/

section ColorGen
open KoukanEvident.Color

def colorRustModule : String :=
  "//! The colour and noise helpers of koukan-art's painting-style shaders (`color.wgsl`): OKLab\n" ++
  "//! (`oklab_l`, `_a`, `_b`; `from_oklab_r`, `_g`, `_b`, one function per component), `luma`,\n" ++
  "//! `hash21` and `value_noise`, and the cube root that `oklab` inlines (`oklab_cbrt`, for its\n" ++
  "//! tests). Generated from a Lean model by koukan-evident through the shared IR of evidentc; do\n" ++
  "//! not edit. Claims: color-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def colorWeslModule : String :=
  "// The colour and noise helpers of koukan-art's painting-style shaders (color.wgsl): OKLab\n" ++
  "// (oklab_l, _a, _b; from_oklab_r, _g, _b, one function per component), luma, hash21 and\n" ++
  "// value_noise, and the cube root that oklab inlines (oklab_cbrt, for its tests). Generated from\n" ++
  "// a Lean model by koukan-evident through the shared IR of evidentc; do not edit. Claims:\n" ++
  "// color-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `i / 2^s - c` for `i` from `0`, as `f32` bits. -/
def colorGrid (n s c : Nat) : List (BitVec 32) :=
  (List.range n).map fun i =>
    if i ≥ c * 2 ^ s then colorArg (i - c * 2 ^ s) s else colorArg (c * 2 ^ s - i) s true

/-- Positive `f32` bit patterns for the cube root: every 2^23-th pattern up to +∞ (exclusive),
patterns of an LCG, and the edges `±0`, `-1`, `+∞`, the smallest subnormal and the largest
finite value. -/
def cbrtArgs : List (BitVec 32) :=
  let step := (List.range 255).map fun i => BitVec.ofNat 32 (i * 2 ^ 23 + 12345)
  let lcg := (List.range 600).map fun i => BitVec.ofNat 32 ((i * 1103515245 + 12345) * 2654435761 % 0x7F800000)
  [0, 0x80000000, 0xBF800000, 0x7F800000, 1, 0x7F7FFFFF] ++ step ++ lcg

/-- `color <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` on grids of each function (see `crate/tests/color.rs`). -/
def colorVectorLines (_ : Unit) : List String :=
  let unit := colorGrid 9 3 0
  let lab := colorGrid 9 4 0
  let ab := colorGrid 9 4 0 |>.map (fun b => Binary32.rne.sub b (Binary32.rne.ofDecimal 25 2))
  let p := colorGrid 33 1 8
  let line (n : String) (args : List (BitVec 32)) (r : BitVec 32) : String :=
    s!"color {n} {" ".intercalate (args.map hex32)} {hex32 r}"
  let rgb := unit.flatMap fun r => unit.flatMap fun g => unit.map fun b => (r, g, b)
  let labs := lab.flatMap fun l => ab.flatMap fun a => ab.map fun b => (l, a, b)
  let pts := p.flatMap fun x => p.map fun y => (x, y)
  rgb.flatMap (fun (r, g, b) =>
    [line "oklab_l" [r, g, b] (oklabL Binary32.rne r g b),
     line "oklab_a" [r, g, b] (oklabA Binary32.rne r g b),
     line "oklab_b" [r, g, b] (oklabB Binary32.rne r g b),
     line "luma" [r, g, b] (lumaR Binary32.rne r g b)]) ++
  labs.flatMap (fun (l, a, b) =>
    [line "from_oklab_r" [l, a, b] (fromOklabR Binary32.rne l a b),
     line "from_oklab_g" [l, a, b] (fromOklabG Binary32.rne l a b),
     line "from_oklab_b" [l, a, b] (fromOklabB Binary32.rne l a b)]) ++
  pts.flatMap (fun (x, y) =>
    [line "hash21" [x, y] (hashR Binary32.rne x y),
     line "value_noise" [x, y] (noiseR Binary32.rne x y)]) ++
  cbrtArgs.map (fun x => line "oklab_cbrt" [x] (cbrtR Binary32.rne x))

example := @programs_checked
example := @oklabLProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @fromOklab_not_negative
example := @cbrt_of_not_pos
example := @cbrt_powers_of_eight
example := @cbrt_cubes
example := @stage_literals
example := @luma_white
example := @oklab_white
example := @black
example := @noise_at_lattice
example := @oklabAProgram_evalWith
example := @oklabBProgram_evalWith
example := @fromOklabRProgram_evalWith
example := @fromOklabGProgram_evalWith
example := @fromOklabBProgram_evalWith
example := @lumaProgram_evalWith
example := @hashProgram_evalWith
example := @noiseProgram_evalWith
example := @cbrtProgram_evalWith
example := @maxZero_not_lt
example := @rne_zero_not_lt

def colorClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Color.oklabLProgram_evalWith, oklabAProgram_evalWith, oklabBProgram_evalWith, fromOklabRProgram_evalWith, fromOklabGProgram_evalWith, fromOklabBProgram_evalWith, lumaProgram_evalWith, hashProgram_evalWith, noiseProgram_evalWith, cbrtProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the ten Evidentc.Ir.F32Program programs return the f32 readings oklabL, oklabA, oklabB, fromOklabR, fromOklabG, fromOklabB, lumaR, hashR, noiseR and cbrtR of KoukanEvident.Color on every input, with one rounding per literal and operation: dot left to right, max(x, 0) as (x < 0) ? 0 : x, floor as the IR's floor, fract(x) = x - floor(x), mix(a, b, t) = a * (1 - t) + b * t, and the cube root cbrtR in place of pow(x, 1/3)"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Color.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the ten functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or trunc of them is a const-expression"⟩,
  ⟨"negative_literals_rewritten", .assumed,
    "argument, not proven: round to nearest even is symmetric, so x * (-k) = -(x * k), a + (-p) = a - p and (-p) + (-q) = -(p + q) in value",
    "the original's dot products with negative coefficients (oklab rows 1 to 3, from_oklab rows 1 to 3) equal the generated subtractions under Binary32.rne except, possibly, in the sign of a zero result. Tested: from_oklab bit for bit on the Lab grid below, and oklab bit for bit once the original reading's cube root line is replaced by the generated cube root (oklab_rewrite_cpu)"⟩,
  ⟨"from_oklab_not_negative", .proven, "KoukanEvident.Color.fromOklab_not_negative (through maxZero_not_lt, rne_zero_not_lt; no Lean.ofReduceBool)",
    "under Binary32.rne, no component of from_oklab is below 0 on any input (a component may be -0 or a NaN)"⟩,
  ⟨"cbrt_nonpositive", .proven, "KoukanEvident.Color.cbrt_of_not_pos (every Evidentc.Binary32Ops)",
    "the cube root is +0 wherever 0 < x is false: x <= 0 and NaN. The original computes pow(max(x, 0), 1/3), whose value on NaN is implementation-defined"⟩,
  ⟨"cbrt_exact_points", .proven,
    "KoukanEvident.Color.cbrt_powers_of_eight, cbrt_cubes, stage_literals (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, the cube root of 2^(3k) is exactly 2^k for every f32 power of eight (3k from -147 to 126, subnormals included), and the cube root of n^3 is exactly n for every integer 0 <= n < 256; the literals of the scaling stages are the f32 powers of two they stand for"⟩,
  ⟨"white_and_black", .proven, "KoukanEvident.Color.luma_white, oklab_white, black (native_decide)",
    "under Binary32.rne: luma(1, 1, 1) = 1.0; oklab(1, 1, 1) = (1.0, +0, 2^-24); from_oklab(1.0, +0, 2^-24) = (1.0, 1.0 + 2^-23, 1.0 - 7 * 2^-24); oklab, from_oklab and luma of (0, 0, 0) are +0"⟩,
  ⟨"noise_at_lattice", .proven, "KoukanEvident.Color.noise_at_lattice (native_decide)",
    "under Binary32.rne, value_noise(i, j) = hash21(i, j) for every integer i, j in [-16, 16] (1089 points)"⟩,
  ⟨"cbrt_error_measured", .tested,
    "crate/tests/color.rs cbrt_every_f32 (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 bit pattern; on the 2139095039 finite x > 0 against f64::cbrt",
    "the generated cube root is within 0.951 ULP of the real cube root on every finite x > 0 (an approximation, not exact); every x <= 0 and NaN gives +0; cbrt(+inf) is NaN, while the original's reading gives +inf. The measured maximum, the share of nearest results and the comparison with the original's powf are measurements in README.md, not claims"⟩,
  ⟨"oklab_measured_cpu", .tested,
    "crate/tests/color.rs oklab_on_srgb_grid (same toolchain): the sRGB grid k / 255 per channel (16777216 colours) against the CPU reading of the original (crate/tests/common/color_reading.rs: dot left to right, pow as Rust powf) and against the real-number OKLab in f64",
    "every component of the generated oklab is within 3.9e-7 of the original reading and within 4.8e-7 of the real numbers, and from_oklab(oklab(c)) is within 3.0e-6 of c. The per-component maxima, and that the original reading is slightly closer to the real numbers on this grid, are measurements in README.md, not claims"⟩,
  ⟨"oklab_rewrite_cpu", .tested,
    "crate/tests/color.rs oklab_rewrite_on_srgb_grid (same toolchain): the sRGB grid k / 255 against oklab_with(c, oklab_cbrt) of crate/tests/common/color_reading.rs",
    "the generated oklab equals the original's CPU reading with its cube root line replaced by the generated cube root, bit for bit, on every colour and component (asserted): writing the negative coefficients as subtractions changes no bit there"⟩,
  ⟨"from_oklab_measured_cpu", .tested,
    "crate/tests/color.rs from_oklab_on_lab_grid: L in [0, 1], a in [-0.24, 0.28], b in [-0.32, 0.20], 256 values each (16777216 points)",
    "generated equals the original reading bit for bit on every point and component (so no zero of a different sign), and every component is within 2.8e-6 of the real numbers"⟩,
  ⟨"luma_measured_cpu", .tested, "crate/tests/color.rs luma_on_srgb_grid: the sRGB grid",
    "generated equals the original reading bit for bit on all 16777216 colours, and is within 9.8e-8 of the real number"⟩,
  ⟨"noise_measured_cpu", .tested,
    "crate/tests/color.rs hash_and_noise_on_grid (the points (i / 8, j / 8), i, j in -4096 .. 4095: 67108864 points) and noise_every_x (value_noise(x, 0.5) for every f32 bit pattern x)",
    "hash21 and value_noise equal the original reading (fract as x - floor(x), mix by its WGSL definition) bit for bit on every grid point, and every result is in [0, 1]; value_noise(x, 0.5) equals it on every x, NaN where the original is NaN"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/color.rs model_vectors_equal_generated against `lake exe generate color-vectors` (compiled Lean evaluation under Binary32.rne): 8142 inputs over the ten functions",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic and decimal literals are IEEE 754 binary32, round to nearest even; floor, trunc and < as in the IR)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"wgsl_evaluates_as_written", .refuted,
    "crate/tests/gpu.rs color_on_gpu on Mesa lavapipe (below), with wgsl_evalF32, rust_evalF32 and rust_f32_is_rne",
    "lavapipe evaluates the generated WGSL as written, with round to nearest even. False: from_oklab on the GPU differs from the generated Rust on 34 to 40% of the Lab points, while the two ASTs have one value under Binary32.rne. The WGSL theorems above describe the AST, not what this driver computes. The cause in GAPS.md 33 (products with a literal reassociated as (r * (r * k)) * r) is an observation from an experiment that is not in this repository"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs color_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: the sRGB grid k / 127 (2097152 colours), the Lab box at 128 values per axis (2097152), the points (i / 8, j / 8) for i, j in -1024 .. 1023 (4194304), every 256th f32 bit pattern below +inf with -0, -1, +inf, NaN (8355844)",
    "generated WESL against generated Rust on lavapipe: hash21, value_noise and luma bit for bit; oklab within 2.4e-7 and from_oklab within 9.6e-7 per component; the cube root within 1 ULP with the same sign (the measured maxima, rounded up, asserted: a measurement on these inputs, not a bound). The counts of differing results, and the original on lavapipe, are measurements in README.md, not claims"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/color.wesl and on crate/tests/color_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: changing 2.4285922050 to 2.4285932050 in oklab_a fails oklab_on_srgb_grid; floor to trunc in the first fract of hash21 fails hash_and_noise_on_grid; the scale 4 to 3 of the last but one down stage of oklab_cbrt fails cbrt_every_f32; regrouping (l a + m b) - s c as l a + (m b - s c) in oklab_l fails oklab_rewrite_on_srgb_grid (and passes oklab_on_srgb_grid). GPU (lavapipe): 33.33 to 33.34 in hash21 makes color_on_gpu report mismatches in hash21 and none in value_noise; 0.7936177850 to 0.7936187850 in oklab_l makes it fail on oklab_l alone; returning 0 - c in oklab_cbrt (a sign flip) makes it fail on oklab_cbrt alone. Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"not_ported", .unknown, "not ported", "the original returns vec3 and takes vec2 and vec3; the generated functions take and return scalars, one function per component, and recompute the shared parts (GAPS.md 31)"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed colorClaims []

def colorManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the colour and noise helpers of koukan-art's painting-style shaders (color.wgsl): oklab and from_oklab (OKLab, Björn Ottosson 2020; one function per component), luma (Rec. 709), hash21 and value_noise, over f32 with one rounding per literal and operation; dot left to right, mix as a * (1 - t) + b * t, fract(x) = x - floor(x), and pow(x, 1/3) replaced by a cube root from exact scaling, a cubic and Newton steps (KoukanEvident.Color.cbrtR)"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/color.wgsl (all five functions; a hand copy is crate/tests/color_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 colorClaims)]

end ColorGen

/-- The commands `color-rust`, `color-wesl`, `color-manifest` and `color-vectors`. -/
def colorCommands : List (String × IO UInt32) :=
  areaCommands "color" colorRustModule colorWeslModule colorManifest colorVectorLines
