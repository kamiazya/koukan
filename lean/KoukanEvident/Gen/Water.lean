import KoukanEvident.Water
import KoukanEvident.Gen.Support
import Evidentc

/-!
The water area of the generator (`lake exe generate water-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.Water`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## The water surface grid -/

section WaterGen
open KoukanEvident.Water

def waterRustFn : Rust.FIndexedFnDef :=
  match (program side).toRust? fnName with
  | .ok f => f
  | .error _ => ⟨fnName, [], 0, []⟩

def waterWgslFn : Wgsl.FIndexedFnDef :=
  match (program side).toWgsl? fnName with
  | .ok f => f
  | .error _ => ⟨fnName, [], 0, []⟩

/-- Both lowerings succeed for the generated side (`side_checked`); `main` refuses to print
otherwise. -/
def waterLowered : Bool :=
  match (program side).toRust? fnName, (program side).toWgsl? fnName with
  | .ok _, .ok _ => true
  | _, _ => false

def waterRustModule : String :=
  s!"//! One step of koukan-nature's water surface grid (`water::grid::GridWater::tick`: Hugo\n" ++
  s!"//! Elias's 2-D water, C² = 1/2, the cross stencil, the damping factor on the whole new height)\n" ++
  s!"//! on {side} x {side} f32 cells stored row by row. Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: water-manifest.json.\n//!\n" ++
  "//! For every interior cell k, with around = ((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]:\n" ++
  "//! before[k] = (around * 0.5 - before[k]) * keep[k], each f32 operation rounded once. The border\n" ++
  "//! cells of `before` are not written. The caller swaps `now` and `before` to take the next step,\n" ++
  "//! as the original does.\n" ++
  "//! Lean theorem KoukanEvident.Water.stepRust_next: the Rust AST of this function leaves\n" ++
  "//! KoukanEvident.Water.next in `before`, over every binary32 arithmetic; no index panics.\n\n" ++
  waterRustFn.print ++ "\n"

def waterWeslModule : String :=
  s!"// One step of koukan-nature's water surface grid (GridWater::tick: Hugo Elias's 2-D water,\n" ++
  s!"// C² = 1/2, the cross stencil, the damping factor on the whole new height) on {side} x {side} f32\n" ++
  "// cells stored row by row. Generated from a Lean model by koukan-evident through the shared IR\n" ++
  "// of evidentc; do not edit. Claims: water-manifest.json. WGSL only; no WESL-only syntax.\n//\n" ++
  "// water_tick replaces the previous heights behind `before` by the next ones, from `now` and the\n" ++
  "// per-cell factors `keep`; the border cells are not written. The three pointers must point to\n" ++
  "// different variables. Lean theorem KoukanEvident.Water.stepWgsl_next.\n\n" ++
  waterWgslFn.print ++ "\n"

/-- xorshift32, the generator of the vector inputs (also in crate/tests/water.rs). -/
def xs32 (x : BitVec 32) : BitVec 32 :=
  let x := x ^^^ (x <<< 13)
  let x := x ^^^ (x >>> 17)
  x ^^^ (x <<< 5)

/-- `count` successive states of xorshift32 after `seed`. -/
def xsWords (count : Nat) (seed : BitVec 32) : List (BitVec 32) := Id.run do
  let mut x := seed
  let mut out : Array (BitVec 32) := Array.mkEmpty count
  for _ in [0:count] do
    x := xs32 x
    out := out.push x
  return out.toList

open Binary32 in
/-- `(w >> 8) · 2^-23 - 1`, in `[-1, 1)`: exact in binary32. -/
def unitOf (w : BitVec 32) : BitVec 32 :=
  rne.sub (rne.mul (rne.ofU32 (w >>> 8)) (rne.ofDecimal 11920928955078125 23)) (rne.ofDecimal 1 0)

open Binary32 in
/-- `unitOf w` times `2^e` with `e = w % 61 - 30` read from a second word `v`. -/
def scaledOf (w v : BitVec 32) : BitVec 32 :=
  rne.mul (unitOf w) (BitVec.ofNat 32 ((127 + v.toNat % 61 - 30) * 2 ^ 23))

open Binary32 in
/-- A per-cell factor: `0`, `0.97` (koukan-nature's `DAMP`), `0.97 · 0.6` (a damped cell,
`DAMP * UNDER_PAD` in f32) or `(w >> 8) · 2^-24` in `[0, 1)`, chosen by `w % 4`. -/
def factorOf (w : BitVec 32) : BitVec 32 :=
  match w.toNat % 4 with
  | 0 => 0
  | 1 => rne.ofDecimal 97 2
  | 2 => rne.mul (rne.ofDecimal 97 2) (rne.ofDecimal 6 1)
  | _ => rne.mul (rne.ofU32 (w >>> 8)) (rne.ofDecimal 59604644775390625 24)

/-- The vector inputs `(name, now, before, keep)`; crate/tests/water.rs builds the same. A function
of `Unit`, as the vectors of the other areas (see `areaCommands`). -/
def waterInputs (_ : Unit) :
    List (String × List (BitVec 32) × List (BitVec 32) × List (BitVec 32)) :=
  let N := side * side
  let damp := Binary32.rne.ofDecimal 97 2
  let zero := List.replicate N (0 : BitVec 32)
  let spike := (List.range N).map fun k => if k = (side / 2) * side + side / 2 then 0x3F800000 else 0
  [("zero", zero, zero, List.replicate N damp),
   ("spike", spike, zero, List.replicate N damp),
   ("unit", (xsWords N 1).map unitOf, (xsWords N 2).map unitOf, (xsWords N 3).map factorOf),
   ("scaled", ((xsWords N 4).zip (xsWords N 5)).map fun (w, v) => scaledOf w v,
     ((xsWords N 6).zip (xsWords N 7)).map fun (w, v) => scaledOf w v, (xsWords N 8).map factorOf)]

example := @KoukanEvident.Water.program_runWith
example := @KoukanEvident.Water.side_checked
example := @KoukanEvident.Water.stepRust_next
example := @KoukanEvident.Water.stepWgsl_next
example := @Evidentc.Ir.F32IndexedProgram.toWgsl?_noConstArith
example := @Evidentc.Ir.F32IndexedProgram.runWith_eq_run
example := @Evidentc.Ir.Expr.bound_sound

def waterClaims : List Claim := [
  ⟨"indices_in_range", .proven,
    "Evidentc.Ir.F32IndexedProgram.runWith_eq_run, Evidentc.Ir.Expr.bound_sound, Evidentc.Ir.F32IndexedProgram.toRust?_runWith, toWgsl?_runWith; KoukanEvident.Water.side_checked (decide)",
    "every index of water_tick is below 16384: the checked lowering computes the interval [129, 16255) of the cell k = (j + 1) * 128 + (i + 1) from the loop counts, so k - 1 and k - 128 (written as wrapping sums) and k + 1 and k + 128 are in range; the Rust function never panics on an index and the WGSL function makes no out-of-bounds access"⟩,
  ⟨"program_matches_original_step", .proven, "KoukanEvident.Water.program_runWith",
    "for every side 3 ≤ n ≤ 2048 (koukan-nature's MAX_REFERENCE_N), every binary32 interface and all arrays now, before, keep of n² values, the IR program leaves now and keep unchanged and KoukanEvident.Water.next in before: at every interior cell k, (((((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]) * 0.5) - before[k]) * keep[k], the expression of GridWater::tick operation for operation and in its order, each operation over that interface; at every border cell the old value of before (the original does not write the border either). The swap of now and before is the caller's, as in the original"⟩,
  ⟨"rust_ast_denotes_model", .proven, "KoukanEvident.Water.stepRust_next (Evidentc.Ir.F32IndexedProgram.toRust?_runWith)",
    "the Rust AST of water_tick, over every binary32 interface, leaves now and keep unchanged and KoukanEvident.Water.next in before, on all arrays of 16384 values; no index panics"⟩,
  ⟨"wgsl_ast_denotes_model", .proven, "KoukanEvident.Water.stepWgsl_next (Evidentc.Ir.F32IndexedProgram.toWgsl?_runWith, toWgsl?_noConstArith)",
    "the WGSL AST of water_tick does the same over every binary32 interface and for every outcome of an out-of-bounds access, and none of its +, -, * is a const-expression"⟩,
  ⟨"rust_semantics_faithful", .assumed, "Rust reference (indexing, assignment, as-casts, for loops over ranges, u32 wrapping_add and wrapping_mul, f32 arithmetic and literals)",
    "Evidentc.Rust.FIndexedFnDef.run agrees with rustc on the emitted subset; f32 +, -, * are IEEE 754 binary32 with round to nearest even and are not fused. Rust does not fix the bits of a NaN result (see nan_bits)"⟩,
  ⟨"wgsl_semantics_faithful", .assumed, "WGSL specification (§ 8.8, § 6.5.7, § 9.4.4, § 15.7.4)",
    "Evidentc.Wgsl.FIndexedFnDef.run agrees with WGSL on the emitted subset over some binary32 interface, on an implementation that evaluates the operations as written, without reassociation or fusion (GAPS.md 33); WGSL's +, -, * are rounded up or down, subnormals may be flushed, NaN and infinities are not guaranteed, so WGSL does not fix the bits a GPU computes"⟩,
  ⟨"printers_faithful", .assumed, "none: the evidentc printers are not proven to print text that parses back to the same AST",
    "the printed water_tick (src/water.rs, src/water.wesl) is the AST the proofs are about; check.sh only compiles and validates it"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/water.rs generated_matches_model_vectors, against `lake exe generate water-vectors` (the IR program evaluated by compiled Lean in binary32 with round to nearest even)",
    "the generated Rust leaves the model's bits in before (FNV-1a 64 of all 16384 cells) on the 4 inputs zero, spike, unit (values in [-1, 1)) and scaled (2^-30 to 2^30), with the original's factors 0, 0.97, 0.97 · 0.6 and values in [0, 1)"⟩,
  ⟨"generated_follows_original", .tested,
    "crate/tests/water.rs generated_follows_original_grid (cargo test --release and debug, rustc 1.97.1, x86_64-unknown-linux-gnu): koukan-nature GridWater (original koukan sources 7f08981e, path dependency, feature water, unmodified) stepped by advance(Seconds(step)), one tick each",
    "the heights of the original equal the generated step's bit for bit at every cell after every step: GridWater::new(0.99) with two damped discs and one reflecting disc, and GridWater::physical at 128 cells a side, 1200 steps each with drops every 37 and 41 steps (near the middle, inside a damped disc, on the border row): 2 × 19660800 heights, 0 mismatched"⟩,
  ⟨"generated_matches_original_copy", .tested,
    "crate/tests/water.rs generated_equals_copy_of_original: a copy of the C² = 1/2 cross-stencil branch of the private GridWater::tick, same toolchain, release and debug",
    "on 1000 triples of fields (values in [-1, 1); 2^-30 to 2^30; every f32 bit pattern; special values mixed in) and 4 runs of 200 steps (58982400 cells): every result that is not NaN in both is bit for bit equal, and so is every result on the finite inputs (the first two kinds). Where both results are NaN their bits may differ (nan_bits); how many differ is printed, not asserted (README)"⟩,
  ⟨"nan_bits", .tested, "crate/tests/water.rs nan_bits_depend_on_operand_order",
    "when before[k] and keep[k] are both NaN, the copy of the original and the generated function both return a NaN. Which operand's payload each returns is printed, not asserted (README): the IR model returns one NaN, Rust does not fix the bits of a NaN result, LLVM may swap the operands of a commutative + or *, and x86 returns the first NaN operand, so an assert of the payload would fail on a correct compiler that orders the operands differently. Results that are not NaN in both do not differ (generated_matches_original_copy)"⟩,
  ⟨"cpu_gpu_agreement", .tested,
    "crate/tests/gpu.rs water_on_gpu_equals_cpu (wgpu 30.0.2, Vulkan) on Mesa lavapipe 25.2.8 (llvmpipe, LLVM 20.1.2)",
    "on lavapipe only, the WESL water_tick equals the generated Rust bit for bit on 10 triples of finite fields (zero, spike, 4 of values in [-1, 1), 4 scaled by 2^-30 to 2^30), 163840 cells; the WESL copies three 16384-value arrays into function-scope variables per invocation, which takes minutes on lavapipe"⟩,
  ⟨"stability_exact_uniform", .proven,
    "WaterEnergy.energy_step, energy_lower, energy_nonneg, energy_decay, energy_decay_sqrt (package energy/, mathlib v4.36.0, over ℝ)",
    "for the exact real-number step a = d (S b / 2 - c) on a finite set of updated cells, every other cell held at 0, with the same factor d at every updated cell: the energy E_d(a, b) = Σ a² - (d/2) Σ a (S b) + d Σ b² satisfies E_d(a, b) = d E_d(b, c) for every d, and for d = q², 0 ≤ q ≤ 1, (1 - q) Σ a² + q²(1 - q) Σ b² ≤ E_d(a, b); so for 0 ≤ d < 1, Σ u_(k+1)² ≤ d^k E_d(u_1, u_0) / (1 - √d): the field decays geometrically. The scheme is the leapfrog scheme at C² = 1/2 with the factor on the whole new height (Elias), not wave-grid's velocity damping; no condition on C² beyond C² = 1/2 is needed. Says nothing about the f32 step (f32_error), cells with different factors (stability_varying_keep) or nonzero cells that are not updated (border_values)"⟩,
  ⟨"stability_original_parameters", .assumed,
    "reading of grid.rs: courant2 = ELIAS = 0.5 (an exact f32 constant, kept by physical_with when courant = COURANT_MAX, because (1/√2)² is not 1/2 in f32); keep = DAMP = 0.97 (new) or KEEP_PER_SECOND^step (physical, step in [1e-4, 0.1]) inside the circular domain",
    "the original's Elias step has C² = 1/2 exactly: it is not inside the strict condition C² < 1/2 of takakazu's wave-grid, whose theorems are about another damping anyway. It satisfies the condition of stability_exact_uniform (0 ≤ d < 1) for a domain without damped or reflecting discs and with zero border cells, whatever the time step in seconds (the step changes d, not C²). With such discs the factors differ between cells (stability_varying_keep); after a drop on the border row the border cells are not zero (border_values)"⟩,
  ⟨"stability_varying_keep", .unknown,
    "none: not proven. A numerical probe (numpy, 3000 random grids of 2 × 2 to 6 × 6 cells with factors in [0, d], d ∈ {0.5, 0.97, 0.999}) found the spectral radius of the step at most √(max d) (largest 0.99950 for d = 0.999), which suggests but does not prove stability",
    "stability of the step when the factor differs between cells (the original's 0.97 · 0.6 in damped discs, 0 in reflecting discs and outside the domain)"⟩,
  ⟨"border_values", .tested,
    "crate/tests/water.rs original_border_keeps_alternating (the original GridWater, unmodified)",
    "an observation about the original, which the port reproduces: the border cells are never written, so a drop on the border row (poke at the cell (64, 0), inside the circular domain) leaves a border height that alternates between the positive lift of the drop and 0 (asserted after 1200 and 1201 steps: the lift, then 0, bit for bit) and keeps feeding waves into the interior: the energy after 1200 steps is more than 10^6 times that of the same drop in the middle after 1201 steps. The heights and energies are printed (README). The stability theorems assume zero cells outside the updated set and do not cover this"⟩,
  ⟨"f32_error", .unknown, "none",
    "no bound is proven on the difference between the f32 step and the exact real-number step"⟩,
  ⟨"not_ported", .unknown, "none",
    "GridWater::tick_fine (other Courant numbers, the viscous damping, the 9-point stencil, which the original also runs on the GPU in koukan-nature's shader water.wgsl) is not ported; nor poke, advance, slopes. water_tick is generated for 128 cells a side only (program_matches_original_step holds for every side up to 2048)"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed waterClaims []

def waterManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "one step of koukan-nature water::grid::GridWater::tick (the C^2 = 1/2 cross-stencil branch: Hugo Elias's 2-D water, C^2 = 1/2, cross stencil, damping factor on the whole new height) on 128 x 128 f32 cells; border cells not written; the caller swaps now and before"),
    ("original", Json.str "original koukan sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-nature/src/water/grid.rs"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 waterClaims)]

end WaterGen

/-- The commands of the water area. Each refuses, with exit code 1, when the checked lowering
refused the water program; `water-vectors` also when the program gives no value on an input. -/
def waterCommands : List (String × IO UInt32) :=
  let checked (act : IO UInt32) : IO UInt32 := do
    unless waterLowered do
      IO.eprintln "the checked lowering refused the water program"
      return 1
    act
  [("water-rust", checked do IO.print waterRustModule; pure 0),
   ("water-wesl", checked do IO.print waterWeslModule; pure 0),
   ("water-manifest", checked do IO.println (waterManifest (← resolvedEvidentcRev)); pure 0),
   ("water-vectors", checked do
      for (name, now, before, keep) in ← IO.lazyPure waterInputs do
        match (KoukanEvident.Water.program KoukanEvident.Water.side).run [now, before, keep] with
        | some [_, next, _] => IO.println s!"water {name} {next.length} {hex16 (fnv1a next)}"
        | _ => IO.eprintln s!"the program gave no value on {name}"; return 1
      pure 0)]
