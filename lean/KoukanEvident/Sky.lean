import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower

/-!
# The Rayleigh scattering coefficient of the sky (koukan-nature `sky::atmosphere`)

The clear-sky model of koukan-nature scatters sunlight on air molecules with the
coefficient `β(λ) = K / λ⁴` (1/km), with `λ` in µm and `K = 0.00124062` (Bruneton 2017),
evaluated once per wavelength band `λ = (415 + 30 k) / 1000`, `k = 0 .. 9`. Rust evaluates
it as `K / (band(k) / 1000.0).powi(4)`, with `band(k) = 415.0 + 30.0 * k as f32`; `powi(4)`
is `(x * x) * (x * x)` (repeated squaring, both in LLVM's expansion and in compiler-builtins).

The formula is rational, so it fits the `f32` programs of the shared IR
(`Evidentc.Ir.F32Program`): literals, `+`, `*`, `/` and the conversion of a `u32` to `f32`.
There are no `f32` variables other than the parameters, so `x = λ / 1000` is written four
times (the generated code evaluates it four times; see GAPS.md).

Two programs:

* `bandProgram`, `rayleigh_band(k: u32) -> f32`: the band's coefficient, in the order of
  operations of the original (the band wavelength from `k`, then `/ 1000`, then the fourth
  power by squaring, then `K /`);
* `nmProgram`, `rayleigh_nm(wavelength_nm: f32) -> f32`: the same for any wavelength in nm.

The model is the `f32` reading `rayleighF32` over any binary32 interface
(`Evidentc.Binary32Ops`). The IR's own semantics is `Evidentc.Binary32.rne` (IEEE 754
binary32, round to nearest, ties to even). `bandBoundOk` states, for one band, the relative
error of the binary32 result against the real number `K / λ⁴`, by cross-multiplication in
`Nat`: every quantity is rational (the binary32 value is `units · 2^-149`, and
`K / λ⁴ = 124062 · 10^4 / L⁴` with `L = 415 + 30 k`), so no real-number library is needed.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Sky

open Evidentc

/-! ## The f32 reading (the model) -/

section Reading

variable {F : Type} (ops : Binary32Ops F)

/-- `K / ((λ / 1000)²)²` with every literal and operation of `ops`. -/
def rayleighF32 (nm : F) : F :=
  let x := ops.div nm (ops.ofDecimal 1000 0)
  ops.div (ops.ofDecimal 124062 8) (ops.mul (ops.mul x x) (ops.mul x x))

/-- The wavelength of band `k` in nm: `415 + 30 k`. -/
def bandNmF32 (k : BitVec 32) : F :=
  ops.add (ops.ofDecimal 415 0) (ops.mul (ops.ofDecimal 30 0) (ops.ofU32 k))

def bandF32 (k : BitVec 32) : F := rayleighF32 ops (bandNmF32 ops k)

end Reading

/-! ## The IR programs -/

def kLit : Ir.FExpr := .lit 124062 8

/-- `K / ((nm / 1000)²)²`, with `nm / 1000` written four times. -/
def rayleighExpr (nm : Ir.FExpr) : Ir.FExpr :=
  let x := Ir.FExpr.div nm (.lit 1000 0)
  .div kLit (.mul (.mul x x) (.mul x x))

def bandNmExpr : Ir.FExpr := .add (.lit 415 0) (.mul (.lit 30 0) (.ofU32 (.var "k")))

def bandProgram : Ir.F32Program := ⟨[("k", .u32)], [], [], rayleighExpr bandNmExpr⟩

def nmProgram : Ir.F32Program :=
  ⟨[("wavelength_nm", .f32)], [], [], rayleighExpr (.var "wavelength_nm")⟩

theorem skyPrograms_checked : bandProgram.checked = true ∧ nmProgram.checked = true := by
  decide

/-- The band program returns the f32 reading, over every binary32 interface. -/
theorem bandProgram_evalWith {F : Type} (ops : Binary32Ops F) (k : BitVec 32) :
    bandProgram.evalWith ops [.inl k] = some (bandF32 ops k) := rfl

theorem nmProgram_evalWith {F : Type} (ops : Binary32Ops F) (nm : F) :
    nmProgram.evalWith ops [.inr nm] = some (rayleighF32 ops nm) := rfl

/-- Under the IR's semantics (binary32, round to nearest even). -/
theorem bandProgram_eval (k : BitVec 32) :
    bandProgram.eval [.inl k] = some (bandF32 Binary32.rne k) :=
  bandProgram_evalWith Binary32.rne k

theorem nmProgram_eval (nm : BitVec 32) :
    nmProgram.eval [.inr nm] = some (rayleighF32 Binary32.rne nm) :=
  nmProgram_evalWith Binary32.rne nm

/-! ## Rust and WGSL -/

def bandFnName : String := "rayleigh_band"
def nmFnName : String := "rayleigh_nm"

def bandRust : Rust.F32FnDef := bandProgram.toRust bandFnName
def bandWgsl : Wgsl.F32FnDef := bandProgram.toWgsl bandFnName
def nmRust : Rust.F32FnDef := nmProgram.toRust nmFnName
def nmWgsl : Wgsl.F32FnDef := nmProgram.toWgsl nmFnName

/-- The Rust and WGSL ASTs (the output of the shared checked lowerings) return the f32
reading on every input, for every binary32 interface. -/
theorem bandRust_evalF32 {F : Type} (ops : Binary32Ops F) (k : BitVec 32) :
    bandRust.evalF32 ops [.inl k] = some (bandF32 ops k) := by
  rw [bandRust, Ir.F32Program.toRust_evalF32 ops _ _ skyPrograms_checked.1]; rfl

theorem bandWgsl_evalF32 {F : Type} (ops : Binary32Ops F) (k : BitVec 32) :
    bandWgsl.evalF32 ops [.inl k] = some (bandF32 ops k) := by
  rw [bandWgsl, Ir.F32Program.toWgsl_evalF32 ops _ _ skyPrograms_checked.1]; rfl

theorem nmRust_evalF32 {F : Type} (ops : Binary32Ops F) (nm : F) :
    nmRust.evalF32 ops [.inr nm] = some (rayleighF32 ops nm) := by
  rw [nmRust, Ir.F32Program.toRust_evalF32 ops _ _ skyPrograms_checked.2]; rfl

theorem nmWgsl_evalF32 {F : Type} (ops : Binary32Ops F) (nm : F) :
    nmWgsl.evalF32 ops [.inr nm] = some (rayleighF32 ops nm) := by
  rw [nmWgsl, Ir.F32Program.toWgsl_evalF32 ops _ _ skyPrograms_checked.2]; rfl

/-- No `+`, `*` or `/` of the WGSL ASTs is a const-expression. -/
theorem skyWgsl_noConstArith : bandWgsl.noConstArith = true ∧ nmWgsl.noConstArith = true :=
  ⟨Ir.F32Program.toWgsl_noConstArith _ _ skyPrograms_checked.1,
   Ir.F32Program.toWgsl_noConstArith _ _ skyPrograms_checked.2⟩

/-! ## The error against the real number, on the original's bands -/

/-- `K / λ⁴` for band `k` is `kNum / L⁴` with `L = 415 + 30 k` (λ in nm); scaled by `2^149`
to compare with `Binary32.units`. -/
def kNum : Nat := 124062 * 10 ^ 4

def bandL (k : Nat) : Nat := 415 + 30 * k

/-- `|v - r| · 2^24 ≤ n · r`, where `v` is the binary32 value of `bits` and
`r = kNum / L⁴`, by cross-multiplication with `L⁴ · 2^149`. The result is also finite and
positive. -/
def withinRel (n : Nat) (k : Nat) (bits : BitVec 32) : Bool :=
  let l4 : Nat := bandL k ^ 4
  let r : Nat := kNum * 2 ^ 149
  let d : Nat := Int.natAbs ((Binary32.units bits * l4 : Nat) - (r : Int))
  !Binary32.signBit bits && Binary32.isFinite bits && decide (d * 2 ^ 24 ≤ n * r)

/-- Claim `band_error_bound`: on every band of the original (`k = 0 .. 9`), the binary32
result (round to nearest even) is finite, positive, and within `4 · 2^-24` of `K / λ⁴`,
relative. The bound is the smallest integer multiple of `2^-24` that holds on all ten bands
(band 8 needs 4). Checked by evaluation with `native_decide`, so the proof trusts the Lean
compiler (`Lean.ofReduceBool`): the kernel cannot reduce the rounding of `Binary32.rne`
(`Nat.log2` is defined by well-founded recursion; `decide +kernel` overflows the stack). -/
theorem band_error_bound :
    ∀ k < 10, withinRel 4 k (bandF32 Binary32.rne (BitVec.ofNat 32 k)) = true := by
  native_decide

/-- The bound is tight: band 8 is not within `3 · 2^-24`. -/
theorem band_error_bound_tight :
    withinRel 3 8 (bandF32 Binary32.rne (BitVec.ofNat 32 8)) = false := by
  native_decide

/-- The binary32 bits of each band's coefficient (for the test vectors). -/
def bandBits (k : Nat) : BitVec 32 := bandF32 Binary32.rne (BitVec.ofNat 32 k)

end KoukanEvident.Sky
