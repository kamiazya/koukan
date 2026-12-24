import KoukanEvident.Sky
import KoukanEvident.Gen.Support
import Evidentc

/-!
The sky area of the generator (`lake exe generate sky-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.Sky`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## The sky module -/

section SkyGen
open KoukanEvident.Sky

def skyRustModule : String :=
  "//! The Rayleigh scattering coefficient of air, `K / λ⁴` (1/km, λ in µm, K = 0.00124062),\n" ++
  "//! per band of koukan-nature's clear-sky model (`rayleigh_band`, λ = (415 + 30 k) / 1000)\n" ++
  "//! and per wavelength in nm (`rayleigh_nm`). Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: sky-manifest.json.\n\n" ++
  "#[must_use]\n" ++ bandRust.print ++ "\n\n#[must_use]\n" ++ nmRust.print ++ "\n"

def skyWeslModule : String :=
  "// The Rayleigh scattering coefficient of air, K / λ⁴ (1/km, λ in µm, K = 0.00124062), per\n" ++
  "// band (rayleigh_band, λ = (415 + 30 k) / 1000) and per wavelength in nm (rayleigh_nm).\n" ++
  "// Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not\n" ++
  "// edit. Claims: sky-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  bandWgsl.print ++ "\n\n" ++ nmWgsl.print ++ "\n"

/-- `band k bits`: the model's binary32 bits (round to nearest even) of each band. -/
def skyVectorLines (_ : Unit) : List String :=
  (List.range 10).map fun k => s!"band {k} {(bandBits k).toNat}"

example := @skyPrograms_checked
example := @bandProgram_eval
example := @nmProgram_eval
example := @bandRust_evalF32
example := @bandWgsl_evalF32
example := @nmRust_evalF32
example := @nmWgsl_evalF32
example := @skyWgsl_noConstArith
example := @band_error_bound
example := @band_error_bound_tight
example := @Evidentc.Ir.F32Program.toRust_evalF32
example := @Evidentc.Ir.F32Program.toWgsl_evalF32

def skyClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Sky.bandProgram_eval, nmProgram_eval (and _evalWith for every Evidentc.Binary32Ops); skyPrograms_checked (decide)",
    "the Evidentc.Ir.F32Program programs rayleigh_band(k: u32) and rayleigh_nm(wavelength_nm: f32) return the model's f32 reading K / ((λ / 1000)²)² (λ = 415 + 30 k for the band) with one rounding per literal and per operation, on every input; under the IR's semantics that is IEEE 754 binary32 with round to nearest, ties to even (Evidentc.Binary32.rne)"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Sky.bandRust_evalF32, bandWgsl_evalF32, nmRust_evalF32, nmWgsl_evalF32, skyWgsl_noConstArith",
    "the Rust and WGSL ASTs return the f32 reading on every input for every binary32 interface (so in particular for every rounding, as long as each operation is a function of its operands), and no WGSL +, * or / is a const-expression"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes; so the proven statements about Binary32.rne apply to the generated Rust"⟩,
  ⟨"wgsl_f32_is_rne", .unknown, "WGSL § 15.7.4: + and * may round up or down, / is accurate to 2.5 ULP, literals go through AbstractFloat",
    "the WGSL code computes the binary32 round-to-nearest-even reading. Not guaranteed by the specification; see cpu_gpu_tolerance"⟩,
  ⟨"ir_printers_faithful", .assumed, "none: the evidentc printers are not proven to print text that parses back to the same AST",
    "the printed rayleigh_band and rayleigh_nm are the ASTs the proofs are about"⟩,
  ⟨"band_error_bound", .proven,
    "KoukanEvident.Sky.band_error_bound (native_decide: trusts the Lean compiler, Lean.ofReduceBool); band_error_bound_tight",
    "for k = 0 .. 9 (every band of the original), the binary32 round-to-nearest-even result is finite, positive and within 4 · 2^-24 (2.4e-7) of the real number K / λ⁴ (λ = (415 + 30 k) / 1000 µm), relative; 3 · 2^-24 does not hold for k = 8. Stated by cross-multiplication in Nat (every quantity is rational); applies to the generated Rust under rust_f32_is_rne"⟩,
  ⟨"nm_error_bound_cpu", .assumed,
    "argument, not proven: the standard model of floating point arithmetic (each correctly rounded operation and literal is x (1 + δ), |δ| ≤ u = 2^-24, when no intermediate is subnormal or overflows; true for 1 ≤ λ ≤ 10^6 nm): one literal and one division in the numerator, four divisions and three multiplications in the denominator give |result / (K / λ⁴) - 1| ≤ (1 + u)² / (1 - u)⁷ - 1 < 9.0001 u (5.4e-7). Needs a theorem relating Evidentc.Binary32.rne to ℝ (takakazu #73)",
    "for every f32 wavelength_nm in [1, 10^6], the generated rayleigh_nm in Rust is within 9.0001 · 2^-24 of K / λ⁴, relative"⟩,
  ⟨"nm_error_measured_cpu", .tested,
    "crate/tests/sky.rs (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 in [360, 830] against K / λ⁴ in f64 (the f64 reference itself is within 1e-15 relative)",
    "over all 10190849 f32 in [360, 830] nm, the generated rayleigh_nm is within 7.9534 · 2^-24 of K / λ⁴, relative, and within 6.9529 ULP of it: the measured maxima (7.9533 and 6.9528) rounded up at the fourth decimal, a margin the f64 reference (1e-15) cannot use up. Where the maxima occur and how many results are the f32 nearest to K / λ⁴ are printed, not asserted (README)"⟩,
  ⟨"rust_matches_original_debug", .tested,
    "crate/tests/sky.rs in the debug profile (cargo test, rustc 1.97.1, x86_64-unknown-linux-gnu): koukan-nature (path dependency, feature sky) Atmosphere::new(..) Debug output, field rayleigh (the private coefficients, printed with Rust's shortest round-trip formatting and parsed back)",
    "built without optimizations, the original's coefficient of every band k = 0 .. 9 (its whole input range) equals rayleigh_band(k) and rayleigh_nm(415 + 30 k) bit for bit: the original's powi(4) squares twice in f32, as the model does. The original has no per-wavelength function, so rayleigh_nm is not compared with it at other wavelengths"⟩,
  ⟨"rust_matches_original_release", .tested,
    "crate/tests/sky.rs in the release profile (cargo test --release, same toolchain), same reading of the original",
    "built with optimizations, the original's coefficient of every band k = 0 .. 9 is within 1 ULP of rayleigh_band(k). Which bands differ, and the errors of both against K / λ⁴, are printed, not asserted (README): LLVM may fold powi(x, 4) of the constant x to one rounding of x⁴ computed in f64, which the IR cannot express (no pow, no f64), and whether it does is a choice of the optimizer, so an assert of the pattern would fail on a correct compiler that folds differently. The generated code's bits are the model's in both profiles (model_matches_generated runs in both)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/sky.rs against `lake exe generate sky-vectors` (compiled Lean evaluation of the f32 reading under Binary32.rne)",
    "the model's bits of the 10 bands equal the generated Rust's, in the release and debug profiles, which tests rust_f32_is_rne on these inputs"⟩,
  ⟨"cpu_gpu_tolerance", .assumed,
    "argument, not proven: the WGSL accuracies (§ 15.7.4: + and * rounded up or down, |δ| ≤ 2^-23; / within 2.5 ULP, |δ| ≤ 2.5 · 2^-23; a literal through AbstractFloat to one of the two nearest f32) in the same standard-model bound give a GPU relative error below (1 + 2^-23)(1 + 2.5 · 2^-23) / ((1 - 2.5 · 2^-23)⁴ (1 - 2^-23)³) - 1 < 33.0001 · 2^-24; with nm_error_bound_cpu the two results differ by less than 42.0001 · 2^-24 of the real value, and since every positive f32 y has ulp(y) > y · 2^-24, by at most 42 ULP (bit distance). Also assumes no reassociation that changes the operation count, no fusion (none applies: the only + adds exact integers), and normal intermediates. Needs takakazu #73 and a model of the WGSL accuracies",
    "for every f32 wavelength_nm in [1, 10^6] and every band k = 0 .. 9, the WGSL result on any implementation that meets these accuracies, does not fuse or reassociate so as to change the operation count, and keeps intermediates normal is within 42 ULP (bit distance) of the generated Rust result"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs sky_on_gpu_within_tolerance (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); check.sh, the GPU sky negative control",
    "on lavapipe only, the WESL rayleigh_nm is within 42 ULP (bit distance, the tolerance of cpu_gpu_tolerance) of the generated Rust on all 10190849 f32 in [360, 830] nm, and so is rayleigh_band on k = 0 .. 9; the GPU sky negative control of check.sh, whose rayleigh_band is unchanged, also requires rayleigh_band at 0 ULP. The largest distance of rayleigh_nm is printed, not asserted (README): WGSL does not fix the rounding, so the specification justifies no tolerance below 42 ULP, and a smaller one would fail on a conforming driver"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/sky.wesl",
    "the emitted Rust compiles without warnings and the emitted WESL validates as a WGSL module with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: changing K from 0.00124062 to 0.00124063 in rayleigh_band of src/sky.rs fails exactly bands_against_original and model_vectors_equal_generated of crate/tests/sky.rs; changing one 1000. to 999. in rayleigh_nm fails exactly bands_against_original and nm_error_against_real (check.sh compares the names of the failing tests). GPU (lavapipe): changing one 1000. to 999. in rayleigh_nm of src/sky.wesl fails crate/tests/gpu.rs (beyond 42 ULP). Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"exact_reading_is_formula", .unknown, "not stated: koukan-evident has no real-number library (no mathlib); takakazu's derive-rayleigh proves it for the same expression over ℝ",
    "read with exact real arithmetic in place of binary32, the ASTs return K / λ⁴. Only the band values are compared with K / λ⁴ (band_error_bound)"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed skyClaims []

def skyManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "Rayleigh scattering coefficient of air K / λ⁴ (1/km, λ in µm, K = 0.00124062), from koukan-nature sky::atmosphere (rayleigh_scatter): per band λ = (415 + 30 k) / 1000, k = 0 .. 9, and per wavelength in nm; evaluated as K / ((λ_nm / 1000)²)²"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 skyClaims)]

end SkyGen

/-- The commands `sky-rust`, `sky-wesl`, `sky-manifest` and `sky-vectors`. -/
def skyCommands : List (String × IO UInt32) :=
  areaCommands "sky" skyRustModule skyWeslModule skyManifest skyVectorLines
