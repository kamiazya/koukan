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
  `x`; here `x` is declared first as `(-v) · K_c`, and the exponential's declarations and
  result follow unchanged.
* `log(SUMI_PAPER / SUMI_INK)` is a constant. The IR has no `log`, so `K_c` is a decimal
  literal: the shortest decimal of the `f32` value that Rust's `f32::ln` returns on the `f32`
  quotient (`3.2470467`, `3.1575754`, `2.8779492`; `crate/tests/sumi.rs` checks the bits).
  The original computes it in the shader, where the WGSL `log` is accurate to 3 ULP
  (outside `[0.5, 2]`), so the original's own constant is implementation-dependent.
* `-v` is the IR's negation (`FExpr.neg`, the sign bit flipped), as in the original.
* The exponent `a = (-v) · K_c` is clamped to `[-87, 87]` before `exp`, as the heaps of
  `KoukanEvident.Marks` are: `exp` is only claimed on `|x| ≤ 87`, and further out its bit
  construction of `2^k` wraps (`a` from about `88.4` up, as `v` from about `-27.2` down for red:
  `+inf`, then `-0` and negative values) or its reduction stops reducing (`a` from about `-1.2e13`
  down, `v` from about `3.76e12` up for red: `±inf · 0`, a NaN). The argument is
  `x = a` for `-87 < a < 87`, `87` from `87` on, and `-87` otherwise (`a ≤ -87` or a NaN), and
  the result is `+0` unless `-87 < a`. So:
  - on `v ∈ [0, 1]` (`a ∈ [-3.25, 0]`) nothing changes (`ink_of_within`);
  - for `a ≤ -87` (ink denser than about `27` for red, `v ≥ 87 / K_c`) the result is `+0`, where
    the real value `paper · wash · e^a` is below `e^-87 · paper · wash`; `exp(-87) ≈ 1.6e-38`;
  - for a NaN `v` (so a NaN `a`) the result is `+0` too (`ink_of_nan`), as for the heaps; the
    original's `exp` would give a NaN;
  - for `a ≥ 87` (a negative density below about `-26.8`, which the shader's clamp of `v` to
    `[0, 1]` excludes) `T` stays at `exp_ir(87) ≈ 6.1e37`, finite and positive, so a zero
    `paper · wash` gives `+0`, not the NaN of `0 · inf`, and the result is never negative: the
    original's direction (large values) without its `+inf`.
  Over `Binary32.rne`, for `paper` and `wash` finite with the sign bit clear, the result is
  neither a NaN nor has its sign bit set for every `v` (`ink_not_negative`), given that
  `exp_ir` of the clamped argument is finite and positive wherever `-87 < a`; that premise is a
  fact about `2^32` values of `v` per channel, checked by the exhaustive test of
  `crate/tests/sumi.rs` (`ink_every_f32_v`), not proven here.

One program per channel (`sumi_ink_r`, `sumi_ink_g`, `sumi_ink_b`), each with the `f32`
parameters `paper`, `wash` and `v` and the result `(paper · wash) · T_c(v)` (where `-87 < a`),
in the order of operations of the original (WGSL's `*` is left-associative).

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

/-- The exponent `(-v) · K`. -/
def exponent (k v : F) : F := ops.mul (ops.neg v) k

/-- The bound `87` of the argument of `exp`. -/
def lim : F := ops.ofDecimal 87 0

/-- `-87`. -/
def negLim : F := ops.neg (lim ops)

/-- `-87 < a`: the exponent `a` is above the lower bound (false on a NaN). -/
def above (a : F) : Bool := ops.lt (negLim ops) a

/-- The argument of `exp`: `a` clamped to `[-87, 87]`, `-87` where `-87 < a` is false (also on a
NaN). -/
def clampArg (a : F) : F :=
  if above ops a then (if ops.lt a (lim ops) then a else lim ops) else negLim ops

/-- The transmittance `T(v) = exp(clamp((-v) · K))`, with evidentc's `exp` program (`none` where
that program has none; the clamped argument is in `[-87, 87]`, where it is claimed). -/
def transmit (k v : F) : Option F := Exp.value ops (clampArg ops (exponent ops k v))

/-- The colour `(paper · wash) · T(v)` where `-87 < (-v) · K`, and `+0` otherwise (also for a
NaN `v`). -/
def ink (k paper wash v : F) : Option F :=
  (transmit ops k v).map fun e =>
    if above ops (exponent ops k v) then ops.mul (ops.mul paper wash) e else ops.ofDecimal 0 0

end Reading

/-! ## The IR programs -/

/-- `-87` as an expression. -/
def negLimE : FExpr := .neg (.lit 87 0)

/-- The exponent `a = (-v) · K_c`, the argument `x` (`a` clamped to `[-87, 87]`, `-87` where
`-87 < a` is false), evidentc's `exp` of `x`, and the result `(paper · wash) · exp(x)` where
`-87 < a`, otherwise `0`. -/
def program (c : Channel) : F32Program where
  params := [("paper", .f32), ("wash", .f32), ("v", .f32)]
  body := []
  decls := ("a", .mul (.neg (.var "v")) (.lit c.kM c.kE)) ::
    ("x", .selectLt negLimE (.var "a") (.selectLt (.var "a") (.lit 87 0) (.var "a") (.lit 87 0))
      negLimE) :: Exp.program.decls
  result := .selectLt negLimE (.var "a")
    (.mul (.mul (.var "paper") (.var "wash")) Exp.program.result) (.lit 0 0)

theorem programs_checked : channels.all (fun c => (program c).checked) = true := by decide

/-- Each channel's program returns the f32 reading, over every binary32 interface. -/
theorem program_evalWith {F : Type} (ops : Binary32Ops F) (c : Channel) (paper wash v : F) :
    (program c).evalWith ops [.inr paper, .inr wash, .inr v] =
      ink ops (ops.ofDecimal c.kM c.kE) paper wash v := by
  have h : (program c).evalWith ops [.inr paper, .inr wash, .inr v] =
      ((((((ops.toU32 (Exp.tVal ops (clampArg ops (exponent ops (ops.ofDecimal c.kM c.kE) v)))).bind
        fun w => pure (w <<< 23)).bind ops.ofBits).bind
        fun s => pure (ops.mul (Exp.pVal ops (Exp.rVal ops
            (clampArg ops (exponent ops (ops.ofDecimal c.kM c.kE) v))
            (Exp.kVal ops (Exp.tVal ops (clampArg ops (exponent ops (ops.ofDecimal c.kM c.kE) v))))))
            s)).bind
        fun q => pure (ops.mul (ops.mul paper wash) q)).bind
        fun vt => pure (if above ops (exponent ops (ops.ofDecimal c.kM c.kE) v) then vt
          else ops.ofDecimal 0 0)) := rfl
  rw [h]
  simp only [ink, transmit, Exp.value, Exp.sVal]
  cases ops.toU32 (Exp.tVal ops (clampArg ops (exponent ops (ops.ofDecimal c.kM c.kE) v))) with
  | none => rfl
  | some w => cases hb : ops.ofBits (w <<< 23) <;> simp [Option.bind, hb]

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

/-! ## Outside the contract: the clamp of the exponent -/

section Clamp

variable {F : Type} (ops : Binary32Ops F)

/-- Where `-87 < a < 87` (`a = (-v) · K`), the clamp changes nothing: the colour is
`(paper · wash) · exp_ir(a)`, the reading without the clamp, over every binary32 interface. -/
theorem ink_of_within (k paper wash v : F) (h₁ : above ops (exponent ops k v) = true)
    (h₂ : ops.lt (exponent ops k v) (lim ops) = true) :
    ink ops k paper wash v =
      (Exp.value ops (exponent ops k v)).map (ops.mul (ops.mul paper wash)) := by
  simp [ink, transmit, clampArg, h₁, h₂]

/-- Where `-87 < a` is false, the colour is the literal `0`, wherever `exp_ir(-87)` has a value,
over every binary32 interface. -/
theorem ink_of_not_above (k paper wash v : F) (h : above ops (exponent ops k v) = false) :
    ink ops k paper wash v = (Exp.value ops (negLim ops)).map fun _ => ops.ofDecimal 0 0 := by
  simp [ink, transmit, clampArg, h]

end Clamp

/-- `exp_ir(-87)` and `exp_ir(87)` have values under `Binary32.rne` (`decide +kernel`). -/
theorem exp_limits :
    (Exp.value Binary32.rne (negLim Binary32.rne)).isSome = true ∧
    (Exp.value Binary32.rne (lim Binary32.rne)).isSome = true := by
  decide +kernel

/-- Claim `ink_zero_below`: under `Binary32.rne`, wherever `-87 < (-v) · K_c` is false, every
channel returns exactly `+0`, whatever `paper` and `wash` are (even a NaN or an infinity). -/
theorem ink_zero_below (c : Channel) (paper wash v : BitVec 32)
    (h : above Binary32.rne (exponent Binary32.rne (Binary32.rne.ofDecimal c.kM c.kE) v) = false) :
    (program c).eval [.inr paper, .inr wash, .inr v] = some 0x00000000 := by
  rw [program_eval, ink_of_not_above _ _ _ _ _ h]
  obtain ⟨e, he⟩ := Option.isSome_iff_exists.mp exp_limits.1
  rw [he]
  exact congrArg some (show Binary32.rne.ofDecimal 0 0 = 0x00000000 by decide +kernel)

/-- Claim `ink_nan`: under `Binary32.rne`, a NaN `v` gives `+0` in every channel, whatever
`paper` and `wash` are. -/
theorem ink_of_nan (c : Channel) (paper wash v : BitVec 32) (hv : Binary32.isNaN v = true) :
    (program c).eval [.inr paper, .inr wash, .inr v] = some 0x00000000 := by
  refine ink_zero_below c paper wash v ?_
  have hn : Binary32.isNaN (Binary32.rne.neg v) = true := by
    show Binary32.isNaN (Binary32.neg v) = true
    rw [Binary32.neg_isNaN, hv]
  have ha : Binary32.isNaN (exponent Binary32.rne (Binary32.rne.ofDecimal c.kM c.kE) v) = true := by
    show Binary32.isNaN (Binary32.mulWith Binary32.ofRat (Binary32.rne.neg v) _) = true
    simp [Binary32.mulWith, hn]
    decide
  exact Binary32.lt_of_isNaN_right _ ha

/-- Not a NaN and the sign bit clear: `+0`, a positive number or `+inf`. -/
def NotNeg (x : BitVec 32) : Bool := !Binary32.isNaN x && !Binary32.signBit x

/-- The bits of a magnitude up to that of `+inf`, with the sign bit clear, are not negative. -/
theorem notNeg_ofNat (n : Nat) (h : n ≤ Binary32.infMag) : NotNeg (BitVec.ofNat 32 n) = true := by
  unfold Binary32.infMag at h
  have hn : n % 2 ^ 32 = n := Nat.mod_eq_of_lt (by omega)
  by_cases h1 : n = 0x7F800000
  · subst h1; decide
  · have h2 : n / 2 ^ 23 % 2 ^ 8 ≠ 255 := by omega
    have h3 : ¬ 2 ^ 31 ≤ n := by omega
    simp [NotNeg, Binary32.isNaN, Binary32.signBit, Binary32.expField, Binary32.fracField,
      BitVec.toNat_ofNat, hn, h2, h3]

/-- Under `Binary32.rne`, the product of two values that are not negative is not negative, unless
it is `inf · 0` (a NaN). -/
theorem mul_notNeg (a b : BitVec 32) (ha : NotNeg a = true) (hb : NotNeg b = true)
    (hab : Binary32.isInf a = true → Binary32.isZero b = false)
    (hba : Binary32.isInf b = true → Binary32.isZero a = false) :
    NotNeg (Binary32.rne.mul a b) = true := by
  simp only [NotNeg, Bool.and_eq_true, Bool.not_eq_true'] at ha hb
  have hinf : NotNeg (Binary32.inf false) = true := by decide
  show NotNeg (Binary32.mulWith Binary32.ofRat a b) = true
  unfold Binary32.mulWith
  rw [ha.1, hb.1, ha.2, hb.2]
  by_cases h2 : Binary32.isInf b = true
  · rw [h2, hba h2, Binary32.not_isZero_of_isInf h2]
    simp only [Bool.or_false, Bool.or_true, Bool.false_eq_true, ↓reduceIte, bne_self_eq_false]
    exact hinf
  by_cases h1 : Binary32.isInf a = true
  · rw [h1, hab h1, Binary32.not_isZero_of_isInf h1]
    simp only [Bool.or_false, Bool.true_or, Bool.false_eq_true, ↓reduceIte, bne_self_eq_false]
    exact hinf
  rw [Bool.not_eq_true] at h1 h2
  rw [h1, h2]
  simp only [Bool.or_false, Bool.false_eq_true, ↓reduceIte, bne_self_eq_false]
  unfold Binary32.ofRat Binary32.signed
  simp only [Bool.false_eq_true, ↓reduceIte]
  exact notNeg_ofNat _ (by unfold Binary32.roundMag; exact Nat.min_le_right _ _)

/-- Claim `ink_not_negative`: under `Binary32.rne`, for `paper` and `wash` finite and not
negative (sign bit clear), every channel returns a value that is neither a NaN nor has its sign
bit set (no `-0`), for every `v`, NaN included, given that `exp_ir` of the clamped exponent is
finite and positive wherever `-87 < (-v) · K_c`. That premise is about the `2^32` values of `v`;
it is not proven here, and `crate/tests/sumi.rs` (`ink_every_f32_v`) checks it on every `v`. -/
theorem ink_not_negative (c : Channel) (paper wash v : BitVec 32)
    (hp : NotNeg paper = true) (hpf : Binary32.isFinite paper = true)
    (hw : NotNeg wash = true) (hwf : Binary32.isFinite wash = true)
    (hT : above Binary32.rne (exponent Binary32.rne (Binary32.rne.ofDecimal c.kM c.kE) v) = true →
      ∃ e, transmit Binary32.rne (Binary32.rne.ofDecimal c.kM c.kE) v = some e ∧
        Binary32.isFinite e = true ∧ Binary32.signBit e = false ∧ Binary32.isZero e = false) :
    ∃ r, (program c).eval [.inr paper, .inr wash, .inr v] = some r ∧ NotNeg r = true := by
  cases hA : above Binary32.rne (exponent Binary32.rne (Binary32.rne.ofDecimal c.kM c.kE) v) with
  | false => exact ⟨0x00000000, ink_zero_below c paper wash v hA, by decide⟩
  | true =>
    obtain ⟨e, he, hef, hes, hez⟩ := hT hA
    refine ⟨Binary32.rne.mul (Binary32.rne.mul paper wash) e, ?_, ?_⟩
    · rw [program_eval]; simp [ink, he, hA]
    · have hpw := mul_notNeg paper wash hp hw
        (fun h => absurd h (by simp [Binary32.not_isInf_of_isFinite hpf]))
        (fun h => absurd h (by simp [Binary32.not_isInf_of_isFinite hwf]))
      exact mul_notNeg _ e hpw (by simp [NotNeg, Binary32.not_isNaN_of_isFinite hef, hes])
        (fun _ => hez) (fun h => absurd h (by simp [Binary32.not_isInf_of_isFinite hef]))

end KoukanEvident.Sumi
