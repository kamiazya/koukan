import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower

/-!
# The `f32` functions of the generator: programs of `Evidentc.Ir`, and their exactness

Three functions end in `f32`. Each is an `Evidentc.Ir.F32Program` with one `u32` parameter,
lowered to Rust and WGSL by the proven lowerings of evidentc
(`Evidentc.Ir.F32Program.toRust_evalF32`, `toWgsl_evalF32`):

* `xoshiro128pp_unit_f32(u)`, `next_f32` of the reference: `(u >> 8) as f32 * 2^-24`;
* `xoshiro128pp_signed_f32(u)`, `signed` of the reference: `unit * 2.0 - 1.0`;
* `unit_of_f32(n)`, the end of `unit_of`: `n as f32 * 2^-16`, for the numerator `n < 2^16`.

The reference writes the factor `2^-24` as `1.0 / 16777216.0` and `unit_of` divides by
`65536.0`. The IR has no `f32` operation on two literals (`Ir.FExpr.checked` keeps every
`f32` operation out of WGSL's const-expressions), so the factors are written as the exact
decimals of `2^-24` and `2^-16`. `unit_of_f32` multiplies by `2^-16` instead of dividing by
`2^16`: both are exact and give the same bits under round-to-nearest, but WGSL's `x / y` is
only accurate to 2.5 ULP (WGSL § 15.7.4), so an exact quotient is not guaranteed on a GPU,
while `x * y` is correctly rounded (up or down).

## Exactness

Every operation of the three functions is exact for every input that they get, stated with
the exactness predicates of `Evidentc.Binary32` (`ofU32Exact`, `ofDecimalExact`, `mulExact`,
`subExact`), and their results are the exact values `n · 2^-24`, `2 n · 2^-24 - 1` and
`n · 2^-16` (`unit_value`, `signed_value`, `unitOf_value`, in units of `2^-149`). By
`Evidentc.Binary32.mulWith_eq_of_exact` and its siblings, the results are then the same bits
under every rounding function that keeps representable values (`unitF32_rounding` and the
others). The one exception is the subtraction of `signed` at `n = 2^23`, where `1.0 - 1.0`
is a zero sum of operands with different signs, which `subExact` leaves out (its sign
depends on the rounding direction); the model gives `+0` under every rounding function
(`signed_half`), as round-to-nearest does, and roundTowardNegative would give `-0`.

The proofs are symbolic: `roundMag_int` reads the bits of an integer number of units
`m · 2^e` (`m < 2^24`) from `Nat.log2` lemmas, so no rounding is evaluated, and nothing
here depends on `Lean.ofReduceBool`.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.F32

open Evidentc Evidentc.Binary32

/-! ## Representable integers of units -/

/-- Scaling `p` and `q` by the same factor does not change the rounding. -/
theorem roundMag_mul (v q : Nat) (hq : 0 < q) : roundMag (v * q) q = roundMag v 1 := by
  unfold roundMag; dsimp only; simp only [Binary32.log2_eq]
  rw [Nat.mul_div_cancel v hq, Nat.div_one, Nat.one_mul, Nat.mul_comm v q,
    Nat.mul_div_mul_left _ _ hq, Nat.mul_mod_mul_left]
  generalize v.log2 - 23 = s
  generalize v % 2 ^ s = r
  have h1 : q * 2 ^ s < 2 * (q * r) ↔ 2 ^ s < 2 * r := by
    rw [Nat.mul_left_comm]; exact Nat.mul_lt_mul_left hq
  have h2 : 2 * (q * r) = q * 2 ^ s ↔ 2 * r = 2 ^ s := by
    rw [Nat.mul_left_comm]; exact ⟨Nat.eq_of_mul_eq_mul_left hq, fun h => by rw [h]⟩
  simp only [h1, h2]

theorem exactRat_mul (v q : Nat) (hq : 0 < q) : exactRat (v * q) q = exactRat v 1 := by
  unfold exactRat; dsimp only
  rw [roundMag_mul v q hq, Nat.mul_one]
  congr 1
  generalize units _ = a
  rw [Bool.eq_iff_iff]; simp only [beq_iff_eq]
  exact ⟨fun e => Nat.eq_of_mul_eq_mul_right hq e, fun e => e ▸ rfl⟩

/-- The bits `s · 2^23 + k`, for `2^23 ≤ k < 2^24` and `s ≤ 230`, or for `s = 0` and
`k < 2^24`, have the magnitude `k · 2^s` units. -/
theorem units_bits (s k : Nat) (hs : s ≤ 230) (hk : k < 2 ^ 24) (h : 2 ^ 23 ≤ k ∨ s = 0) :
    units (BitVec.ofNat 32 (s * 2 ^ 23 + k)) = k * 2 ^ s := by
  unfold units expField fracField
  rw [BitVec.toNat_ofNat]
  have e0 : (s * 2 ^ 23 + k) % 2 ^ 32 = s * 2 ^ 23 + k := Nat.mod_eq_of_lt (by omega)
  rw [e0]
  rcases h with h | h
  · have e1 : (s * 2 ^ 23 + k) / 2 ^ 23 % 2 ^ 8 = s + 1 := by omega
    have e2 : (s * 2 ^ 23 + k) % 2 ^ 23 = k - 2 ^ 23 := by omega
    rw [e1, e2, if_neg (by omega), Nat.add_sub_cancel, show 2 ^ 23 + (k - 2 ^ 23) = k by omega]
  · subst h
    rcases Nat.lt_or_ge k (2 ^ 23) with h2 | h2
    · have e1 : (0 * 2 ^ 23 + k) / 2 ^ 23 % 2 ^ 8 = 0 := by omega
      rw [e1, if_pos rfl]; omega
    · have e3 : (0 * 2 ^ 23 + k) / 2 ^ 23 % 2 ^ 8 = 1 := by omega
      rw [e3, if_neg (by omega)]; omega

/-- An integer number of units `m · 2^e`, with `m < 2^24` and `e ≤ 230`, is a finite binary32
magnitude: `roundMag` gives bits below `infMag` whose magnitude is exactly `m · 2^e`. -/
theorem roundMag_int (m e : Nat) (hm : m < 2 ^ 24) (he : e ≤ 230) :
    roundMag (m * 2 ^ e) 1 < infMag ∧
      units (BitVec.ofNat 32 (roundMag (m * 2 ^ e) 1)) = m * 2 ^ e := by
  have hvlt : m * 2 ^ e < 2 ^ (24 + e) := by
    rw [Nat.pow_add]; exact Nat.mul_lt_mul_of_pos_right hm (Nat.two_pow_pos e)
  have hdv : ∀ s, s ≤ e → 2 ^ s ∣ m * 2 ^ e := fun s hs =>
    Nat.dvd_mul_left_of_dvd (Nat.pow_dvd_pow 2 hs) m
  generalize m * 2 ^ e = v at hvlt hdv ⊢
  unfold roundMag; dsimp only; simp only [Binary32.log2_eq]
  rw [Nat.div_one, Nat.one_mul]
  by_cases h0 : v = 0
  · subst h0; rw [Nat.log2_zero]; decide
  have hL1 : v < 2 ^ (v.log2 + 1) := Nat.lt_log2_self
  have hL0 : 2 ^ v.log2 ≤ v := Nat.log2_self_le h0
  have hLe : v.log2 < 24 + e := (Nat.log2_lt h0).2 hvlt
  generalize v.log2 = L at hL1 hL0 hLe ⊢
  have hse : L - 23 ≤ e := by omega
  generalize hs : L - 23 = s at hse ⊢
  obtain ⟨k, hk⟩ := hdv s hse
  have hp : 0 < 2 ^ s := Nat.two_pow_pos s
  rw [hk, Nat.mul_mod_right, Nat.mul_div_cancel_left k hp]
  have hn : ¬(2 ^ s < 2 * 0 ∨ 2 * 0 = 2 ^ s ∧ k % 2 = 1) := by omega
  rw [if_neg hn]
  have hk24 : k < 2 ^ 24 ∧ (2 ^ 23 ≤ k ∨ s = 0) := by
    rcases Nat.lt_or_ge L 23 with hL | hL
    · have : s = 0 := by omega
      subst this
      have : 2 ^ (L + 1) ≤ 2 ^ 23 := Nat.pow_le_pow_right (by decide) (by omega)
      simp only [Nat.pow_zero, Nat.one_mul] at hk
      omega
    · have eL : L = s + 23 := by omega
      subst eL
      rw [hk, Nat.pow_add] at hL0
      rw [hk, show s + 23 + 1 = s + 24 by omega, Nat.pow_add] at hL1
      exact ⟨Nat.lt_of_mul_lt_mul_left hL1, Or.inl (Nat.le_of_mul_le_mul_left hL0 hp)⟩
  have hs230 : s ≤ 230 := by omega
  have hlt : s * 2 ^ 23 + k < infMag := by unfold infMag; omega
  rw [Nat.min_eq_left (Nat.le_of_lt hlt)]
  refine ⟨hlt, ?_⟩
  rw [units_bits s k hs230 hk24.1 hk24.2, Nat.mul_comm]

/-- The sign bit does not change the magnitude, and is the given sign; the value is finite. -/
theorem signed_spec (neg : Bool) (b : Nat) (h : b < infMag) :
    units (signed neg b) = units (BitVec.ofNat 32 b) ∧ signBit (signed neg b) = neg ∧
      isFinite (signed neg b) = true := by
  unfold infMag at h
  have hb : b % 2 ^ 32 = b := Nat.mod_eq_of_lt (by omega)
  have h31 : (2 ^ 31 + b) % 2 ^ 32 = 2 ^ 31 + b := Nat.mod_eq_of_lt (by omega)
  cases neg
  · have e : signed false b = BitVec.ofNat 32 b := rfl
    rw [e]
    refine ⟨rfl, ?_, ?_⟩
    · unfold signBit; rw [BitVec.toNat_ofNat, hb]; exact decide_eq_false (by omega)
    · unfold isFinite expField; rw [BitVec.toNat_ofNat, hb, bne_iff_ne]; omega
  · have e : signed true b = BitVec.ofNat 32 (2 ^ 31 + b) := rfl
    rw [e]
    refine ⟨?_, ?_, ?_⟩
    · unfold units expField fracField
      rw [BitVec.toNat_ofNat, BitVec.toNat_ofNat, hb, h31]
      have e1 : (2 ^ 31 + b) / 2 ^ 23 % 2 ^ 8 = b / 2 ^ 23 % 2 ^ 8 := by omega
      have e2 : (2 ^ 31 + b) % 2 ^ 23 = b % 2 ^ 23 := by omega
      rw [e1, e2]
    · unfold signBit; rw [BitVec.toNat_ofNat, h31]; exact decide_eq_true (by omega)
    · unfold isFinite expField; rw [BitVec.toNat_ofNat, h31, bne_iff_ne]; omega

/-- Rounding the exact value `±m · 2^e` units, given as `p / q` with `p = m · 2^e · q`: it is
representable, finite, has the sign `neg` and the magnitude `m · 2^e`. -/
theorem ofRat_int (neg : Bool) (m e q : Nat) (hm : m < 2 ^ 24) (he : e ≤ 230) (hq : 0 < q) :
    exactRat (m * 2 ^ e * q) q = true ∧ isFinite (ofRat neg (m * 2 ^ e * q) q) = true ∧
      signBit (ofRat neg (m * 2 ^ e * q) q) = neg ∧
      units (ofRat neg (m * 2 ^ e * q) q) = m * 2 ^ e := by
  obtain ⟨hlt, hu⟩ := roundMag_int m e hm he
  obtain ⟨hs1, hs2, hs3⟩ := signed_spec neg _ hlt
  refine ⟨?_, ?_, ?_, ?_⟩
  · rw [exactRat_mul _ _ hq]; unfold exactRat; simp [hlt, hu]
  · unfold ofRat; rw [roundMag_mul _ _ hq]; exact hs3
  · unfold ofRat; rw [roundMag_mul _ _ hq]; exact hs2
  · unfold ofRat; rw [roundMag_mul _ _ hq, hs1, hu]

/-! ## The constants -/

/-- `2^-24` as a decimal: `5^24 / 10^24`. -/
def c24 : Nat := 59604644775390625

/-- `2^-16` as a decimal: `5^16 / 10^16`. -/
def c16 : Nat := 152587890625

theorem c24_spec : ofDecimalExact c24 24 = true ∧ ofDecimal c24 24 = 0x33800000 ∧
    units (ofDecimal c24 24) = 2 ^ 125 := by
  have e : c24 * 2 ^ 149 = 1 * 2 ^ 125 * 10 ^ 24 := by decide
  obtain ⟨h1, -, -, h4⟩ := ofRat_int false 1 125 (10 ^ 24) (by decide) (by decide) (by decide)
  unfold ofDecimalExact ofDecimal ofDecimalWith
  rw [e]
  refine ⟨h1, ?_, by rw [h4, Nat.one_mul]⟩
  unfold ofRat; rw [roundMag_mul _ _ (by decide), Nat.one_mul]
  unfold roundMag; rw [Binary32.log2_eq, Nat.div_one, Nat.log2_two_pow]; decide

theorem c16_spec : ofDecimalExact c16 16 = true ∧ ofDecimal c16 16 = 0x37800000 ∧
    units (ofDecimal c16 16) = 2 ^ 133 := by
  have e : c16 * 2 ^ 149 = 1 * 2 ^ 133 * 10 ^ 16 := by decide
  obtain ⟨h1, -, -, h4⟩ := ofRat_int false 1 133 (10 ^ 16) (by decide) (by decide) (by decide)
  unfold ofDecimalExact ofDecimal ofDecimalWith
  rw [e]
  refine ⟨h1, ?_, by rw [h4, Nat.one_mul]⟩
  unfold ofRat; rw [roundMag_mul _ _ (by decide), Nat.one_mul]
  unfold roundMag; rw [Binary32.log2_eq, Nat.div_one, Nat.log2_two_pow]; decide

theorem two_spec : ofDecimalExact 2 0 = true ∧ ofDecimal 2 0 = 0x40000000 := by
  have e : 2 * 2 ^ 149 = 1 * 2 ^ 150 * 10 ^ 0 := by decide
  obtain ⟨h1, -⟩ := ofRat_int false 1 150 (10 ^ 0) (by decide) (by decide) (by decide)
  unfold ofDecimalExact ofDecimal ofDecimalWith
  rw [e]
  refine ⟨h1, ?_⟩
  unfold ofRat; rw [roundMag_mul _ _ (by decide), Nat.one_mul]
  unfold roundMag; rw [Binary32.log2_eq, Nat.div_one, Nat.log2_two_pow]; decide

theorem one_spec : ofDecimalExact 1 0 = true ∧ ofDecimal 1 0 = 0x3F800000 := by
  have e : 1 * 2 ^ 149 = 1 * 2 ^ 149 * 10 ^ 0 := by decide
  obtain ⟨h1, -⟩ := ofRat_int false 1 149 (10 ^ 0) (by decide) (by decide) (by decide)
  unfold ofDecimalExact ofDecimal ofDecimalWith
  rw [e]
  refine ⟨h1, ?_⟩
  unfold ofRat; rw [roundMag_mul _ _ (by decide), Nat.one_mul]
  unfold roundMag; rw [Binary32.log2_eq, Nat.div_one, Nat.log2_two_pow]; decide

/-- The conversion of `n < 2^24` is exact: a finite, nonnegative value of `n · 2^149` units. -/
theorem ofU32_spec (n : BitVec 32) (h : n.toNat < 2 ^ 24) :
    ofU32Exact n = true ∧ isFinite (ofU32 n) = true ∧ signBit (ofU32 n) = false ∧
      units (ofU32 n) = n.toNat * 2 ^ 149 := by
  have := ofRat_int false n.toNat 149 1 h (by decide) (by decide)
  simp only [Nat.mul_one] at this
  exact this

/-- `x * y` of finite values whose product is `m · 2^e` units (`m < 2^24`, `e ≤ 230`), with
`m · 2^e · 2^149 = units x · units y`: exact, finite, with the sign of the product. -/
theorem mul_spec (x y : BitVec 32) (m e : Nat) (hm : m < 2 ^ 24) (he : e ≤ 230)
    (hx : isFinite x = true) (hy : isFinite y = true)
    (hp : units x * units y = m * 2 ^ e * 2 ^ 149) :
    mulExact x y = true ∧ isFinite (mul x y) = true ∧
      signBit (mul x y) = (signBit x != signBit y) ∧ units (mul x y) = m * 2 ^ e := by
  obtain ⟨h1, h2, h3, h4⟩ := ofRat_int (signBit x != signBit y) m e (2 ^ 149) hm he
    (Nat.two_pow_pos _)
  have hmul : mul x y = ofRat (signBit x != signBit y) (m * 2 ^ e * 2 ^ 149) (2 ^ 149) := by
    simp only [mul, mulWith, not_isNaN_of_isFinite hx, not_isNaN_of_isFinite hy,
      not_isInf_of_isFinite hx, not_isInf_of_isFinite hy, Bool.false_or, Bool.false_eq_true,
      if_false, hp]
  rw [hmul]
  refine ⟨?_, h2, h3, h4⟩
  simp only [mulExact, hx, hy, hp, h1, Bool.and_self]

/-! ## The programs and their readings -/

section Reading

variable {F : Type} (ops : Binary32Ops F)

/-- `next_f32`: `(u >> 8) as f32 * 2^-24`. -/
def unitF32 (u : BitVec 32) : F := ops.mul (ops.ofU32 (u >>> 8)) (ops.ofDecimal c24 24)

/-- `signed`: `next_f32 * 2.0 - 1.0`. -/
def signedF32 (u : BitVec 32) : F :=
  ops.sub (ops.mul (unitF32 ops u) (ops.ofDecimal 2 0)) (ops.ofDecimal 1 0)

/-- The end of `unit_of`: `n as f32 * 2^-16`. -/
def unitOfF32 (n : BitVec 32) : F := ops.mul (ops.ofU32 n) (ops.ofDecimal c16 16)

end Reading

def unitExpr : Ir.FExpr := .mul (.ofU32 (.shr (.var "u") 8)) (.lit c24 24)

def unitProgram : Ir.F32Program := ⟨[("u", .u32)], [], [], unitExpr⟩

def signedProgram : Ir.F32Program :=
  ⟨[("u", .u32)], [], [], .sub (.mul unitExpr (.lit 2 0)) (.lit 1 0)⟩

def unitOfF32Program : Ir.F32Program := ⟨[("n", .u32)], [], [], .mul (.ofU32 (.var "n")) (.lit c16 16)⟩

theorem f32Programs_checked :
    unitProgram.checked = true ∧ signedProgram.checked = true ∧
      unitOfF32Program.checked = true := by
  decide

theorem unitProgram_evalWith {F : Type} (ops : Binary32Ops F) (u : BitVec 32) :
    unitProgram.evalWith ops [.inl u] = some (unitF32 ops u) := rfl

theorem signedProgram_evalWith {F : Type} (ops : Binary32Ops F) (u : BitVec 32) :
    signedProgram.evalWith ops [.inl u] = some (signedF32 ops u) := rfl

theorem unitOfF32Program_evalWith {F : Type} (ops : Binary32Ops F) (n : BitVec 32) :
    unitOfF32Program.evalWith ops [.inl n] = some (unitOfF32 ops n) := rfl

/-! ## Exactness and the exact values (round to nearest even, the IR's semantics) -/

theorem unitF32_rne (u : BitVec 32) :
    unitF32 rne u = mul (ofU32 (u >>> 8)) (ofDecimal c24 24) := rfl

theorem signedF32_rne (u : BitVec 32) :
    signedF32 rne u = sub (mul (unitF32 rne u) (ofDecimal 2 0)) (ofDecimal 1 0) := rfl

theorem unitOfF32_rne (n : BitVec 32) :
    unitOfF32 rne n = mul (ofU32 n) (ofDecimal c16 16) := rfl

theorem shr8_lt (u : BitVec 32) : (u >>> 8).toNat < 2 ^ 24 := by
  rw [BitVec.toNat_ushiftRight]; have := u.isLt; rw [Nat.shiftRight_eq_div_pow]; omega

/-- Claim `unit_exact`: the conversion, the literal `2^-24` and the product are exact. -/
theorem unit_exact (u : BitVec 32) :
    ofU32Exact (u >>> 8) = true ∧ ofDecimalExact c24 24 = true ∧
      mulExact (ofU32 (u >>> 8)) (ofDecimal c24 24) = true := by
  obtain ⟨a1, a2, -, a4⟩ := ofU32_spec _ (shr8_lt u)
  obtain ⟨c1, c2, c3⟩ := c24_spec
  have hc : isFinite (ofDecimal c24 24) = true := by rw [c2]; decide
  refine ⟨a1, c1, (mul_spec _ _ (u >>> 8).toNat 125 (shr8_lt u) (by decide) a2 hc ?_).1⟩
  rw [a4, c3, Nat.mul_assoc, Nat.mul_assoc, Nat.mul_comm (2 ^ 149)]

/-- The exact value of `next_f32`: nonnegative, `(u >> 8) · 2^-24` (`2^125` units per step),
so in `[0, 1 - 2^-24]`. -/
theorem unit_value (u : BitVec 32) :
    isFinite (unitF32 rne u) = true ∧ signBit (unitF32 rne u) = false ∧
      units (unitF32 rne u) = (u >>> 8).toNat * 2 ^ 125 := by
  obtain ⟨-, a2, a3, a4⟩ := ofU32_spec _ (shr8_lt u)
  obtain ⟨-, c2, c3⟩ := c24_spec
  have hc : isFinite (ofDecimal c24 24) = true := by rw [c2]; decide
  obtain ⟨-, m2, m3, m4⟩ := mul_spec _ _ (u >>> 8).toNat 125 (shr8_lt u) (by decide) a2 hc (by
    rw [a4, c3, Nat.mul_assoc, Nat.mul_assoc, Nat.mul_comm (2 ^ 149)])
  rw [unitF32_rne]
  refine ⟨m2, ?_, m4⟩
  rw [m3, a3, c2]; decide

/-- `unit * 2.0` is exact: `(u >> 8) · 2^-23`. -/
theorem double_spec (u : BitVec 32) :
    mulExact (unitF32 rne u) (ofDecimal 2 0) = true ∧
      isFinite (mul (unitF32 rne u) (ofDecimal 2 0)) = true ∧
      signBit (mul (unitF32 rne u) (ofDecimal 2 0)) = false ∧
      units (mul (unitF32 rne u) (ofDecimal 2 0)) = (u >>> 8).toNat * 2 ^ 126 := by
  obtain ⟨v1, v2, v3⟩ := unit_value u
  have h2 : ofDecimal 2 0 = 0x40000000 := two_spec.2
  have hu2 : units 0x40000000 = 2 ^ 150 := by decide
  obtain ⟨m1, m2, m3, m4⟩ := mul_spec (unitF32 rne u) (ofDecimal 2 0) (u >>> 8).toNat 126
    (shr8_lt u) (by decide) v1 (by rw [h2]; decide) (by
      rw [v3, h2, hu2, Nat.mul_assoc, Nat.mul_assoc, ← Nat.pow_add])
  refine ⟨m1, m2, ?_, m4⟩
  rw [m3, v2, h2]; decide

/-- `-1.0`, the negated literal: finite, negative, `2^149` units. -/
theorem negOne_spec :
    isFinite (neg (ofDecimal 1 0)) = true ∧ isNaN (neg (ofDecimal 1 0)) = false ∧
      isInf (neg (ofDecimal 1 0)) = false ∧ signBit (neg (ofDecimal 1 0)) = true ∧
      units (neg (ofDecimal 1 0)) = 2 ^ 149 := by
  rw [one_spec.2]; decide

/-- The step of `signed`, `2^-23`, in units of `2^-149`. -/
def step : Nat := 2 ^ 126

/-- The value of `u >> 8` that `signed` maps to `0`. -/
def half : Nat := 2 ^ 23

theorem step_pos : (0 : Int) < (step : Int) := Int.natCast_pos.2 (Nat.two_pow_pos 126)

/-- The sum `n · 2^-23 - 1` in units: `(n - 2^23) · 2^126`. -/
theorem signed_sum (u : BitVec 32) :
    signedUnits (mul (unitF32 rne u) (ofDecimal 2 0)) + signedUnits (neg (ofDecimal 1 0)) =
      ((u >>> 8).toNat - half : Int) * step := by
  obtain ⟨-, -, d3, d4⟩ := double_spec u
  obtain ⟨-, -, -, n4, n5⟩ := negOne_spec
  unfold signedUnits
  rw [d3, d4, n4, n5]
  simp only [Bool.false_eq_true, if_false, if_true]
  rw [show (2 : Nat) ^ 149 = half * step by unfold half step; rw [← Nat.pow_add],
    show (2 : Nat) ^ 126 = step from rfl, Int.natCast_mul, Int.natCast_mul, Int.sub_mul,
    Int.sub_eq_add_neg]

/-- `sub` of the doubled unit and `1.0`, as `roundSum` of the sum, both finite. -/
theorem sub_eq_roundSum (rnd : Rounding) (u : BitVec 32) :
    subWith rnd (mul (unitF32 rne u) (ofDecimal 2 0)) (ofDecimal 1 0) =
      roundSum rnd (((u >>> 8).toNat - half : Int) * step) false := by
  obtain ⟨-, d2, d3, -⟩ := double_spec u
  obtain ⟨-, n2, n3, -, -⟩ := negOne_spec
  unfold subWith addWith
  rw [← signed_sum u, d3]
  simp only [not_isNaN_of_isFinite d2, not_isInf_of_isFinite d2, n2, n3, Bool.false_or,
    Bool.or_false, Bool.false_eq_true, if_false, Bool.false_and]

theorem natAbs_step (a : Int) : (a * step).natAbs = a.natAbs * 2 ^ 126 * 1 := by
  rw [Int.natAbs_mul, Int.natAbs_natCast, Nat.mul_one]; rfl

theorem sum_ne_zero (u : BitVec 32) (hn : (u >>> 8).toNat ≠ 2 ^ 23) :
    ((u >>> 8).toNat - half : Int) * step ≠ 0 := by
  intro h
  rcases Int.mul_eq_zero.1 h with h | h
  · have : half = 2 ^ 23 := rfl
    omega
  · exact absurd h (Int.ne_of_gt step_pos)

theorem natAbs_lt (u : BitVec 32) : ((u >>> 8).toNat - half : Int).natAbs < 2 ^ 24 := by
  have := shr8_lt u
  have : half = 2 ^ 23 := rfl
  omega

/-- Claim `signed_exact`: the literals `2.0` and `1.0` and the product `unit * 2.0` are exact
for every `u`; the subtraction `- 1.0` is exact for every `u` with `u >> 8 ≠ 2^23`. -/
theorem signed_exact (u : BitVec 32) :
    ofDecimalExact 2 0 = true ∧ ofDecimalExact 1 0 = true ∧
      mulExact (unitF32 rne u) (ofDecimal 2 0) = true ∧
      ((u >>> 8).toNat ≠ 2 ^ 23 →
        subExact (mul (unitF32 rne u) (ofDecimal 2 0)) (ofDecimal 1 0) = true) := by
  refine ⟨two_spec.1, one_spec.1, (double_spec u).1, fun hn => ?_⟩
  obtain ⟨-, d2, -, -⟩ := double_spec u
  obtain ⟨n1, -, -, -, -⟩ := negOne_spec
  unfold subExact addExact
  rw [signed_sum u, d2, n1]
  simp only [Bool.true_and, sum_ne_zero u hn, if_false]
  rw [natAbs_step]
  exact (ofRat_int false _ 126 1 (natAbs_lt u) (by decide) (by decide)).1

/-- `roundSum` of a nonzero integer number of units `a · 2^126`, `|a| < 2^24`, under round to
nearest even: finite, with signed magnitude `a · 2^126`. -/
theorem roundSum_int (a : Int) (ha : a.natAbs < 2 ^ 24) (hz : a * step ≠ 0) (nz : Bool) :
    isFinite (roundSum ofRat (a * step) nz) = true ∧
      signedUnits (roundSum ofRat (a * step) nz) = a * step := by
  unfold roundSum
  rw [if_neg hz, natAbs_step]
  obtain ⟨-, r2, r3, r4⟩ := ofRat_int (decide (a * step < 0)) _ 126 1 ha (by decide) (by decide)
  refine ⟨r2, ?_⟩
  unfold signedUnits
  rw [r3, r4, show (2 : Nat) ^ 126 = step from rfl, Int.natCast_mul]
  by_cases hneg : a < 0
  · have : a * step < 0 := Int.mul_neg_of_neg_of_pos hneg step_pos
    simp only [this, decide_true, if_true]
    rw [Int.ofNat_natAbs_of_nonpos (Int.le_of_lt hneg), Int.neg_mul, Int.neg_neg]
  · have h0 : 0 ≤ a := by omega
    have : ¬(a * step < 0) := Int.not_lt.2 (Int.mul_nonneg h0 (Int.le_of_lt step_pos))
    simp only [this, decide_false, Bool.false_eq_true, if_false]
    rw [Int.natAbs_of_nonneg h0]

/-- The exact value of `signed`: `2 · (u >> 8) · 2^-24 - 1` (`2^126` units per step from
`-2^149` units, which is `-1`), so in `[-1, 1 - 2^-23]`. -/
theorem signed_value (u : BitVec 32) :
    isFinite (signedF32 rne u) = true ∧
      signedUnits (signedF32 rne u) = ((u >>> 8).toNat - half : Int) * step := by
  rw [signedF32_rne, show sub = subWith ofRat from rfl, sub_eq_roundSum]
  by_cases hz : ((u >>> 8).toNat - half : Int) * step = 0
  · unfold roundSum; rw [if_pos hz, hz]; decide
  · exact roundSum_int _ (natAbs_lt u) hz false

theorem sum_half (u : BitVec 32) (h : (u >>> 8).toNat = 2 ^ 23) :
    ((u >>> 8).toNat - half : Int) * step = 0 := by
  have e : ((u >>> 8).toNat : Int) = (half : Int) := by rw [h]; rfl
  rw [e, Int.sub_self, Int.zero_mul]

/-- At `u >> 8 = 2^23`, `1.0 - 1.0` is a zero sum of operands with different signs: not
`subExact`. The result is `+0`. -/
theorem signed_half (u : BitVec 32) (h : (u >>> 8).toNat = 2 ^ 23) :
    subExact (mul (unitF32 rne u) (ofDecimal 2 0)) (ofDecimal 1 0) = false ∧
      signedF32 rne u = 0x00000000 := by
  have hz := sum_half u h
  obtain ⟨-, d2, d3, -⟩ := double_spec u
  obtain ⟨n1, -, -, n4, -⟩ := negOne_spec
  constructor
  · unfold subExact addExact; rw [signed_sum u, hz, d2, n1, if_pos rfl, d3, n4]; rfl
  · rw [signedF32_rne, show sub = subWith ofRat from rfl, sub_eq_roundSum, hz]
    unfold roundSum; rw [if_pos rfl]; rfl

/-- Claim `unit_of_exact`: for `n < 2^24` (the numerator of `unit_of` is below `2^16`), the
conversion, the literal `2^-16` and the product are exact. -/
theorem unitOf_exact (n : BitVec 32) (h : n.toNat < 2 ^ 24) :
    ofU32Exact n = true ∧ ofDecimalExact c16 16 = true ∧
      mulExact (ofU32 n) (ofDecimal c16 16) = true := by
  obtain ⟨a1, a2, -, a4⟩ := ofU32_spec _ h
  obtain ⟨c1, c2, c3⟩ := c16_spec
  have hc : isFinite (ofDecimal c16 16) = true := by rw [c2]; decide
  refine ⟨a1, c1, (mul_spec _ _ n.toNat 133 h (by decide) a2 hc ?_).1⟩
  rw [a4, c3, Nat.mul_assoc, Nat.mul_assoc, Nat.mul_comm (2 ^ 149)]

/-- The exact value of `unit_of_f32`: nonnegative, `n · 2^-16` (`2^133` units per step). -/
theorem unitOf_value (n : BitVec 32) (h : n.toNat < 2 ^ 24) :
    isFinite (unitOfF32 rne n) = true ∧ signBit (unitOfF32 rne n) = false ∧
      units (unitOfF32 rne n) = n.toNat * 2 ^ 133 := by
  obtain ⟨-, a2, a3, a4⟩ := ofU32_spec _ h
  obtain ⟨-, c2, c3⟩ := c16_spec
  have hc : isFinite (ofDecimal c16 16) = true := by rw [c2]; decide
  obtain ⟨-, m2, m3, m4⟩ := mul_spec _ _ n.toNat 133 h (by decide) a2 hc (by
    rw [a4, c3, Nat.mul_assoc, Nat.mul_assoc, Nat.mul_comm (2 ^ 149)])
  rw [unitOfF32_rne]
  refine ⟨m2, ?_, m4⟩
  rw [m3, a3, c2]; decide

/-! ## The same bits under every rounding that keeps representable values -/

/-- The binary32 interface with the rounding function `rnd` (round to nearest even is
`opsWith ofRat`, which is `Binary32.rne`). -/
def opsWith (rnd : Rounding) : Binary32Ops (BitVec 32) where
  ofDecimal := ofDecimalWith rnd
  mul := mulWith rnd
  div := divWith rnd
  add := addWith rnd
  sub := subWith rnd
  neg := neg
  ofU32 := ofU32With rnd
  sqrt := sqrtWith rnd
  trunc := trunc
  floor := floor
  toU32 := toU32
  ofBits := ofBits
  exponentField := exponentField
  lt := lt

theorem unitF32_rounding (rnd : Rounding) (hr : KeepsRepresentable rnd) (u : BitVec 32) :
    unitF32 (opsWith rnd) u = unitF32 rne u := by
  obtain ⟨h1, h2, h3⟩ := unit_exact u
  show mulWith rnd (ofU32With rnd _) (ofDecimalWith rnd _ _) = _
  rw [ofU32With_eq_of_exact rnd hr _ h1, ofDecimalWith_eq_of_exact rnd hr _ _ h2,
    mulWith_eq_of_exact rnd hr _ _ h3]
  rfl

/-- Also at `u >> 8 = 2^23`, where the subtraction is not `subExact`: a zero sum does not
consult the rounding function. -/
theorem signedF32_rounding (rnd : Rounding) (hr : KeepsRepresentable rnd) (u : BitVec 32) :
    signedF32 (opsWith rnd) u = signedF32 rne u := by
  obtain ⟨h1, h2, h3, h4⟩ := signed_exact u
  show subWith rnd (mulWith rnd (unitF32 (opsWith rnd) u) (ofDecimalWith rnd 2 0))
    (ofDecimalWith rnd 1 0) = _
  rw [unitF32_rounding rnd hr, ofDecimalWith_eq_of_exact rnd hr _ _ h1,
    ofDecimalWith_eq_of_exact rnd hr _ _ h2, mulWith_eq_of_exact rnd hr _ _ h3, signedF32_rne]
  by_cases hn : (u >>> 8).toNat = 2 ^ 23
  · rw [show sub = subWith ofRat from rfl, sub_eq_roundSum, sub_eq_roundSum, sum_half u hn]
    unfold roundSum; rw [if_pos rfl, if_pos rfl]
  · exact subWith_eq_of_exact rnd hr _ _ (h4 hn)

theorem unitOfF32_rounding (rnd : Rounding) (hr : KeepsRepresentable rnd) (n : BitVec 32)
    (h : n.toNat < 2 ^ 24) : unitOfF32 (opsWith rnd) n = unitOfF32 rne n := by
  obtain ⟨h1, h2, h3⟩ := unitOf_exact n h
  show mulWith rnd (ofU32With rnd _) (ofDecimalWith rnd _ _) = _
  rw [ofU32With_eq_of_exact rnd hr _ h1, ofDecimalWith_eq_of_exact rnd hr _ _ h2,
    mulWith_eq_of_exact rnd hr _ _ h3]
  rfl

/-! ## Rust and WGSL -/

def unitRust : Rust.F32FnDef := unitProgram.toRust "xoshiro128pp_unit_f32"
def unitWgsl : Wgsl.F32FnDef := unitProgram.toWgsl "xoshiro128pp_unit_f32"
def signedRust : Rust.F32FnDef := signedProgram.toRust "xoshiro128pp_signed_f32"
def signedWgsl : Wgsl.F32FnDef := signedProgram.toWgsl "xoshiro128pp_signed_f32"
def unitOfF32Rust : Rust.F32FnDef := unitOfF32Program.toRust "unit_of_f32"
def unitOfF32Wgsl : Wgsl.F32FnDef := unitOfF32Program.toWgsl "unit_of_f32"

/-- The Rust and WGSL ASTs return the f32 reading over every binary32 interface. -/
theorem unitRust_evalF32 {F : Type} (ops : Binary32Ops F) (u : BitVec 32) :
    unitRust.evalF32 ops [.inl u] = some (unitF32 ops u) := by
  rw [unitRust, Ir.F32Program.toRust_evalF32 ops _ _ f32Programs_checked.1]; rfl

theorem unitWgsl_evalF32 {F : Type} (ops : Binary32Ops F) (u : BitVec 32) :
    unitWgsl.evalF32 ops [.inl u] = some (unitF32 ops u) := by
  rw [unitWgsl, Ir.F32Program.toWgsl_evalF32 ops _ _ f32Programs_checked.1]; rfl

theorem signedRust_evalF32 {F : Type} (ops : Binary32Ops F) (u : BitVec 32) :
    signedRust.evalF32 ops [.inl u] = some (signedF32 ops u) := by
  rw [signedRust, Ir.F32Program.toRust_evalF32 ops _ _ f32Programs_checked.2.1]; rfl

theorem signedWgsl_evalF32 {F : Type} (ops : Binary32Ops F) (u : BitVec 32) :
    signedWgsl.evalF32 ops [.inl u] = some (signedF32 ops u) := by
  rw [signedWgsl, Ir.F32Program.toWgsl_evalF32 ops _ _ f32Programs_checked.2.1]; rfl

theorem unitOfF32Rust_evalF32 {F : Type} (ops : Binary32Ops F) (n : BitVec 32) :
    unitOfF32Rust.evalF32 ops [.inl n] = some (unitOfF32 ops n) := by
  rw [unitOfF32Rust, Ir.F32Program.toRust_evalF32 ops _ _ f32Programs_checked.2.2]; rfl

theorem unitOfF32Wgsl_evalF32 {F : Type} (ops : Binary32Ops F) (n : BitVec 32) :
    unitOfF32Wgsl.evalF32 ops [.inl n] = some (unitOfF32 ops n) := by
  rw [unitOfF32Wgsl, Ir.F32Program.toWgsl_evalF32 ops _ _ f32Programs_checked.2.2]; rfl

/-- Claim `f32_rounding_independent`, on the ASTs: under every rounding function that keeps
representable values, the Rust and WGSL ASTs give the bits of round to nearest even. -/
theorem f32Asts_rounding (rnd : Rounding) (hr : KeepsRepresentable rnd) (u n : BitVec 32)
    (hn : n.toNat < 2 ^ 24) :
    unitRust.evalF32 (opsWith rnd) [.inl u] = some (unitF32 rne u) ∧
    unitWgsl.evalF32 (opsWith rnd) [.inl u] = some (unitF32 rne u) ∧
    signedRust.evalF32 (opsWith rnd) [.inl u] = some (signedF32 rne u) ∧
    signedWgsl.evalF32 (opsWith rnd) [.inl u] = some (signedF32 rne u) ∧
    unitOfF32Rust.evalF32 (opsWith rnd) [.inl n] = some (unitOfF32 rne n) ∧
    unitOfF32Wgsl.evalF32 (opsWith rnd) [.inl n] = some (unitOfF32 rne n) := by
  rw [unitRust_evalF32, unitWgsl_evalF32, signedRust_evalF32, signedWgsl_evalF32,
    unitOfF32Rust_evalF32, unitOfF32Wgsl_evalF32, unitF32_rounding rnd hr,
    signedF32_rounding rnd hr, unitOfF32_rounding rnd hr n hn]
  exact ⟨rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- No `+`, `-`, `*` or `/` of the WGSL ASTs is a const-expression. -/
theorem f32Wgsl_noConstArith :
    unitWgsl.noConstArith = true ∧ signedWgsl.noConstArith = true ∧
      unitOfF32Wgsl.noConstArith = true :=
  ⟨Ir.F32Program.toWgsl_noConstArith _ _ f32Programs_checked.1,
   Ir.F32Program.toWgsl_noConstArith _ _ f32Programs_checked.2.1,
   Ir.F32Program.toWgsl_noConstArith _ _ f32Programs_checked.2.2⟩

/-- The numerator of `unit_of` is below `2^16`, so `unit_of_exact` applies to it. -/
theorem unitOfNumerator_lt (z : BitVec 64) : (z >>> 48).toNat < 2 ^ 16 := by
  rw [BitVec.toNat_ushiftRight, Nat.shiftRight_eq_div_pow]; have := z.isLt; omega

#guard unitRust.print.length > 0

end KoukanEvident.F32
