import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower
import Evidentc.Ir.Exp

/-!
# The ink of the sumi (ink wash) medium: Beer–Lambert absorption (koukan-art `sumi.wgsl`)

The last colour step of koukan-art's sumi shader (`fs_sumi`) lets ink of density `v` absorb the
light reflected by the paper, per channel `c` of linear RGB:

```
let color = paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK));
```

with `SUMI_PAPER = (0.90, 0.87, 0.80)` and `SUMI_INK = (0.035, 0.037, 0.045)`. The factor
`T_c(v) = exp(-v · K_c)`, `K_c = ln(PAPER_c / INK_c)`, is the transmittance of an ink layer
(Beer–Lambert): `T_c(0) = 1` (no ink: the paper) and `T_c(1) = INK_c / PAPER_c` (the
darkest ink, 焦墨: unwashed paper turns into the ink colour). The shader clamps `v` to
`[0, 1]` before this line (and then averages it with a stepped copy of itself in `[0, 1]`).

The step is rational apart from `exp` and the constant `log`, so it fits the `f32` programs of
the shared IR (`Evidentc.Ir.F32Program`):

* `exp` is evidentc's own `f32` program `Evidentc.Ir.Exp.program` (argument reduction with
  `trunc`, a degree-7 polynomial, scaling by a bit cast). Its declarations read the variable
  `x`; here `x` is declared first as `(0 - v) · K_c`, and the exponential's declarations and
  result follow unchanged.
* `log(SUMI_PAPER / SUMI_INK)` is a constant. The IR has no `log`, so `K_c` is a decimal
  literal: the shortest decimal of the `f32` value that Rust's `f32::ln` returns on the `f32`
  quotient (`3.2470467`, `3.1575754`, `2.8779492`; `crate/tests/sumi.rs` checks the bits).
  The original computes it in the shader, where the WGSL `log` is accurate to 3 ULP
  (outside `[0.5, 2]`), so the original's own constant is implementation-dependent.
* `-v` is written `0 - v`: the IR has no negation and its literals are non-negative. The
  two differ only for `v = +0` (`+0` instead of `-0`), where `exp` returns `1` for both.

One program per channel (`sumi_ink_r`, `sumi_ink_g`, `sumi_ink_b`), each with the `f32`
parameters `paper`, `wash` and `v` and the result `(paper · wash) · T_c(v)`, in the order of
operations of the original (WGSL's `*` is left-associative).

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Sumi

open Evidentc Evidentc.Ir

/-! ## The channels -/

/-- A channel: the suffix of the function name, the literal `K_c` as `m / 10^e`, the
paper and ink constants of the original as decimals `m / 10^e`, and the `f32` bits of `K_c`. -/
structure Channel where
  suffix : String
  kM : Nat
  kE : Nat
  paperM : Nat
  inkM : Nat
  /-- The paper and ink constants of the original are written with this many decimals. -/
  constE : Nat
  kBits : BitVec 32

/-- `ln(0.90 / 0.035)` as `f32` (`f32::ln` of the `f32` quotient): `3.2470467`. -/
def red : Channel := ⟨"r", 32470467, 7, 900, 35, 3, 0x404fcf9d⟩
/-- `ln(0.87 / 0.037)` as `f32`: `3.1575754`. -/
def green : Channel := ⟨"g", 31575754, 7, 870, 37, 3, 0x404a15b7⟩
/-- `ln(0.80 / 0.045)` as `f32`: `2.8779492`. -/
def blue : Channel := ⟨"b", 28779492, 7, 800, 45, 3, 0x40383052⟩

def channels : List Channel := [red, green, blue]

/-- Each literal `K_c` rounds (once, to nearest even) to the recorded `f32` bits. -/
theorem k_bits : channels.all (fun c => Binary32.rne.ofDecimal c.kM c.kE == c.kBits) = true := by
  native_decide

/-! ## The f32 reading (the model) -/

section Reading

variable {F : Type} (ops : Binary32Ops F)

/-- The exponent `(0 - v) · K`. -/
def exponent (k v : F) : F := ops.mul (ops.sub (ops.ofDecimal 0 0) v) k

/-- The transmittance `T(v) = exp((0 - v) · K)`, with evidentc's `exp` program (`none` where
that program has none: outside `|x| ≤ 87` the conversion or the bit cast may fail). -/
def transmit (k v : F) : Option F := Exp.value ops (exponent ops k v)

/-- The colour `(paper · wash) · T(v)`. -/
def ink (k paper wash v : F) : Option F :=
  (transmit ops k v).map (ops.mul (ops.mul paper wash))

end Reading

/-! ## The IR programs -/

def program (c : Channel) : F32Program where
  params := [("paper", .f32), ("wash", .f32), ("v", .f32)]
  body := []
  decls := ("x", .mul (.sub (.lit 0 0) (.var "v")) (.lit c.kM c.kE)) :: Exp.program.decls
  result := .mul (.mul (.var "paper") (.var "wash")) Exp.program.result

theorem programs_checked : channels.all (fun c => (program c).checked) = true := by decide

/-- Each channel's program returns the f32 reading, over every binary32 interface. -/
theorem program_evalWith {F : Type} (ops : Binary32Ops F) (c : Channel) (paper wash v : F) :
    (program c).evalWith ops [.inr paper, .inr wash, .inr v] =
      ink ops (ops.ofDecimal c.kM c.kE) paper wash v := by
  have h : (program c).evalWith ops [.inr paper, .inr wash, .inr v] =
      (((((ops.toU32 (Exp.tVal ops (exponent ops (ops.ofDecimal c.kM c.kE) v))).bind
        fun w => pure (w <<< 23)).bind ops.ofBits).bind
        fun s => pure (ops.mul (Exp.pVal ops (Exp.rVal ops (exponent ops (ops.ofDecimal c.kM c.kE) v)
            (Exp.kVal ops (Exp.tVal ops (exponent ops (ops.ofDecimal c.kM c.kE) v))))) s)).bind
        fun q => pure (ops.mul (ops.mul paper wash) q)) := rfl
  rw [h]
  simp only [ink, transmit, Exp.value, Exp.sVal]
  cases ops.toU32 (Exp.tVal ops (exponent ops (ops.ofDecimal c.kM c.kE) v)) with
  | none => rfl
  | some w =>
    show (((ops.ofBits (w <<< 23)).bind fun s => some (ops.mul _ s)).bind
        fun q => some (ops.mul _ q)) = ((ops.ofBits (w <<< 23)).map _).map _
    cases ops.ofBits (w <<< 23) <;> rfl

/-- Under the IR's semantics (binary32, round to nearest even). -/
theorem program_eval (c : Channel) (paper wash v : BitVec 32) :
    (program c).eval [.inr paper, .inr wash, .inr v] =
      ink Binary32.rne (Binary32.rne.ofDecimal c.kM c.kE) paper wash v :=
  program_evalWith Binary32.rne c paper wash v

/-! ## Rust and WGSL -/

def fnName (c : Channel) : String := s!"sumi_ink_{c.suffix}"

def rust (c : Channel) : Rust.F32FnDef := (program c).toRust (fnName c)
def wgsl (c : Channel) : Wgsl.F32FnDef := (program c).toWgsl (fnName c)

theorem program_checked (c : Channel) (hc : c ∈ channels) : (program c).checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this c hc

/-- The Rust AST of each channel returns the f32 reading on every input, for every binary32
interface. -/
theorem rust_evalF32 {F : Type} (ops : Binary32Ops F) (c : Channel) (hc : c ∈ channels)
    (paper wash v : F) :
    (rust c).evalF32 ops [.inr paper, .inr wash, .inr v] =
      ink ops (ops.ofDecimal c.kM c.kE) paper wash v := by
  rw [rust, Ir.F32Program.toRust_evalF32 ops _ _ (program_checked c hc), program_evalWith]

theorem wgsl_evalF32 {F : Type} (ops : Binary32Ops F) (c : Channel) (hc : c ∈ channels)
    (paper wash v : F) :
    (wgsl c).evalF32 ops [.inr paper, .inr wash, .inr v] =
      ink ops (ops.ofDecimal c.kM c.kE) paper wash v := by
  rw [wgsl, Ir.F32Program.toWgsl_evalF32 ops _ _ (program_checked c hc), program_evalWith]

/-- No `+`, `-`, `*` or `trunc` of the WGSL ASTs is a const-expression. -/
theorem wgsl_noConstArith (c : Channel) (hc : c ∈ channels) : (wgsl c).noConstArith = true :=
  Ir.F32Program.toWgsl_noConstArith _ _ (program_checked c hc)

/-! ## The two ends of the ink range, under binary32 round to nearest even -/

def one : BitVec 32 := 0x3F800000

/-- Claim `transmit_zero`: no ink transmits all the light. For `v = +0` and `v = -0`, the
transmittance of every channel is exactly `1.0`. -/
theorem transmit_zero : channels.all (fun c =>
    transmit Binary32.rne c.kBits 0x00000000 == some one &&
    transmit Binary32.rne c.kBits 0x80000000 == some one) = true := by
  native_decide

/-- `|T - INK / PAPER| · 2^24 ≤ n · INK / PAPER`, with `T = units(bits) · 2^-149` and
`INK / PAPER = inkM / paperM` (both decimals with the same number of digits), by
cross-multiplication in `Nat`; `T` is also finite and positive. -/
def withinRel (n : Nat) (c : Channel) (bits : BitVec 32) : Bool :=
  let r : Nat := c.inkM * 2 ^ 149
  let d : Nat := Int.natAbs ((Binary32.units bits * c.paperM : Nat) - (r : Int))
  !Binary32.signBit bits && Binary32.isFinite bits && decide (d * 2 ^ 24 ≤ n * r)

/-- The transmittance at `v = 1` (bits), or `0` (fails `withinRel`) when there is none. -/
def transmitOne (c : Channel) : BitVec 32 := (transmit Binary32.rne c.kBits one).getD 0

/-- Claim `transmit_one`: the darkest ink turns the paper into the ink colour. At `v = 1` the
transmittance of every channel is finite, positive and within `2^-24` of `INK_c / PAPER_c` (the
decimals of the original), relative (the values are `+0.61`, `-0.80` and `-0.44` times `2^-24`
for red, green and blue: `inkError`). Checked by evaluation with `native_decide` (trusts the
Lean compiler, `Lean.ofReduceBool`): the kernel cannot reduce the rounding of `Binary32.rne`. -/
theorem transmit_one : channels.all (fun c => withinRel 1 c (transmitOne c)) = true := by
  native_decide

/-- The relative error of `T_c(1)` against `INK_c / PAPER_c`, in units of `2^-24`, as a
fraction `num / den` (for the manifest): `(units · paperM - inkM · 2^149) · 2^24 / (inkM · 2^149)`. -/
def inkError (c : Channel) : Int × Nat :=
  ((((Binary32.units (transmitOne c) * c.paperM : Nat) : Int) - ((c.inkM * 2 ^ 149 : Nat) : Int))
    * 2 ^ 24, c.inkM * 2 ^ 149)

/-- Claim `transmit_not_monotone` (a refutation): the transmittance is not non-increasing in
`v`. For red, `v₁ = 0x3C1D3DF4` (about `0.009597290`) and the next `f32` `v₂ = 0x3C1D3DF5`
give `T(v₁) = 0x3F782534` and `T(v₂) = 0x3F782535`, one ULP more. (The first such pair found by
`crate/tests/sumi.rs`, which counts 667, 787 and 1124 pairs of neighbours in `[0, 1]` for red,
green and blue, each by one ULP.) Checked by evaluation with `native_decide`. -/
theorem transmit_not_monotone :
    transmit Binary32.rne red.kBits 0x3C1D3DF4 = some 0x3F782534 ∧
    transmit Binary32.rne red.kBits 0x3C1D3DF5 = some 0x3F782535 := by
  native_decide

end KoukanEvident.Sumi
