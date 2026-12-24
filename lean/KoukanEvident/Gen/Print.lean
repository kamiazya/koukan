import KoukanEvident.PrintSteps
import KoukanEvident.Gen.Support
import Evidentc

/-!
The print area of the generator (`lake exe generate print-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.PrintSteps`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## Tone steps of a woodblock print -/

section PrintGen
open KoukanEvident.PrintSteps

def printRustModule : String :=
  "//! The tone steps of a woodblock print, from koukan-art's painting-style shaders\n" ++
  "//! (`shin_hanga.wgsl`): `print_steps(l, steps, soft)`. Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: print-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def printWeslModule : String :=
  "// The tone steps of a woodblock print, from koukan-art's painting-style shaders (shin_hanga.wgsl):\n" ++
  "// print_steps(l, steps, soft). Generated from a Lean model by koukan-evident through the shared IR\n" ++
  "// of evidentc; do not edit. Claims: print-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `print print_steps <l> <steps> <soft> <result>` in hex bits: the model's results under
`Binary32.rne` (`stepsR`) on a grid (see `crate/tests/print.rs`): `l` in `{0, 1/64, ..., 1}` and
`-0`, `1.5`, `-0.25`, `±inf`, NaN; `steps` in `{3, 4, 5, 6, 8}`; `soft` in
`{0, 1/64, 1/16, 1/8, 1/4, 15/32}` (2130 lines). -/
def printVectorLines (_ : Unit) : List String :=
  let ls := (List.range 65).map (fun i => colorArg i 6) ++
    [0x80000000, colorArg 3 1, colorArg 1 2 true, 0x7F800000, 0xFF800000, 0x7FC00000]
  let steps := [3, 4, 5, 6, 8].map fun n => colorArg n 0
  let softs := [colorArg 0 0, colorArg 1 6, colorArg 1 4, colorArg 1 3, colorArg 1 2, colorArg 15 5]
  ls.flatMap fun x => steps.flatMap fun n => softs.map fun w =>
    s!"print print_steps {hex32 x} {hex32 n} {hex32 w} {hex32 (stepsR Binary32.rne x n w)}"

example := @programs_checked
example := @program_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @ends
example := @nan_at_half

def printClaims : List Claim := [
  ⟨"ir_program_denotes_f32_reading", .proven,
    "KoukanEvident.PrintSteps.program_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the Evidentc.Ir.F32Program print_steps returns the f32 reading stepsR of KoukanEvident.PrintSteps on every input, with one rounding per literal and operation: floor(s) as the IR's floor, fract(s) = s - floor(s), smoothstep(lo, hi, x) = (u * u) * (3 - 2 * u) with u = clamp((x - lo) / (hi - lo), 0, 1), clamp by its WGSL definition with <"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.PrintSteps.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of print_steps return what the program returns on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"ends", .proven, "KoukanEvident.PrintSteps.ends (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, print_steps(0, steps, soft) = +0 and print_steps(1, steps, soft) = 1 for steps in {1, ..., 16} and soft in {0, 1/64, ..., 1/2} (1056 points)"⟩,
  ⟨"nan_at_half", .proven, "KoukanEvident.PrintSteps.nan_at_half (native_decide)",
    "under Binary32.rne, print_steps(1/8, 4, 0) is NaN: at soft = 0 the smoothstep formula divides 0 by 0 where fract(s) = 1/2. WGSL leaves the built-in smoothstep indeterminate for soft <= 0 (low >= high), so the original has no defined value there to compare with"⟩,
  ⟨"reading_cpu", .tested, "crate/tests/print.rs matches_reading (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): steps in {3, 4, 5, 6, 8} x soft in {0, 1/256, ..., 127/256} x every f32 l in [0, 1] whose low 16 bits are 0 (10,404,480 inputs), 10^7 random inputs (xorshift64*) with l in [0, 1), steps in {3, 4, 5, 6, 8} and soft in [0, 0.5), and every f32 bit pattern l with (steps, soft) = (5, 1/8)",
    "print_steps equals the CPU reading of the original (crate/tests/common/print_reading.rs, floor as Rust's f32::floor, fract(s) = s - floor(s), smoothstep by its formula) bit for bit on every input (NaN: both NaN)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/print.rs model_vectors_equal_generated against `lake exe generate print-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these 2130 inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, floor and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs print_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: l in [0, 1] by 1/1024 x steps in {3, 4, 5, 6, 8} x soft in {0, 1/64, ..., 31/64} (164,000), 2^20 random (l, steps, soft) in [0, 1) x {3, 4, 5, 6, 8} x [0, 0.5), and every 1024th f32 bit pattern of l with (steps, soft) = (5, 1/8): 5,406,880 inputs",
    "the generated WESL equals the generated Rust bit for bit on every one of these inputs (NaN: both NaN; the test asserts 0 ULP). Printed, not asserted: the hand copy of the original on lavapipe differs from its CPU reading on 118,755 of them: on 77,397 with l in [0, 1], 16 of these at soft = 0 with a NaN on one side, the others by at most 1.2e-7; and on 41,358 with l outside [0, 1], 39,322 of these with a NaN on one side"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/print.wesl and on crate/tests/print_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: 0.5 -> 0.51 in the lower edge of the smoothstep of src/print.rs fails exactly matches_reading and model_vectors_equal_generated. GPU: the same change in src/print.wesl fails print_on_gpu with mismatches in print_steps"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"real_error_bound", .unknown, "not proved", "no bound of the f32 result against the same formula over the real numbers; the test prints the measured largest difference only"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed printClaims []

def printManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the tone steps of a woodblock print, from koukan-art's painting-style shaders (shin_hanga.wgsl): print_steps(l, steps, soft) = (floor(s) + smoothstep(0.5 - soft, 0.5 + soft, fract(s))) / steps with s = l * steps, over f32 with one rounding per literal and operation; fract(s) = s - floor(s), smoothstep and clamp by their WGSL definitions. steps and soft are arguments (in the original, fields of a parameter struct the library does not set)"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/shin_hanga.wgsl (git blob c9d92f4cd0ba1820fdcb565fb320e35ef71c51cc; the tone-step function only, with its two parameters as arguments; a hand copy is crate/tests/print_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 printClaims)]

end PrintGen

/-- The commands `print-rust`, `print-wesl`, `print-manifest` and `print-vectors`. -/
def printCommands : List (String × IO UInt32) :=
  areaCommands "print" printRustModule printWeslModule printManifest printVectorLines
