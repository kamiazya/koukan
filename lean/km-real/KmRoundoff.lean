import KmReal
import Mathlib.Tactic.LinearCombination
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.NormNum
import Mathlib.Tactic.Positivity
import Mathlib.Tactic.Ring

/-!
# A relative-error bound for the factored rationalised reflectance, under a rounding model

The form `reflC q = 1 / ((1 + q) + √(q (q + 2)))` is evaluated in six rounded operations:

```
a = q + 2        b = q * a        c = √b
d = 1 + q        e = d + c        y = 1 / e
```

(the literals `1` and `2` are exact). This file assumes the standard model of each operation as
a hypothesis over `ℝ`: the computed result is the exact result of the operation on the computed
operands times `1 + δ` with `|δ| ≤ u`. It proves, for `q ≥ 0`:

* `reflC_roundoff`: for any `0 ≤ u ≤ 1/100`, `|y - reflC q| ≤ (7/2 u + 7 u²) · reflC q`;
* `reflC_roundoff32`, `refl_roundoff32`: the same with `u = 2^-24`, the unit roundoff of binary32
  with round-to-nearest, against `reflC` and against the original form `refl`;
* `rho32_le`: `7/2 u + 7 u² ≤ 3.5000005 u` for `u = 2^-24`;
* `reflC_roundoff32_rel`: the bound in the shape `y = reflC q · (1 + δ)`, `|δ| ≤ 7/2 u + 7 u²`.

**This is conditional on the per-operation model.** Nothing here is about the bits of `f32`, and
it is not established here that a particular implementation (a CPU, a GPU, a compiler) computes
each operation with a correctly rounded result. It covers only the reflectance step from a `q`
that is already a number `≥ 0`; how `q` itself was computed is outside it.

Where the model holds for a correctly rounded binary32 implementation with gradual underflow:

* For `q = 0` every operation is exact (`δ = 0`), and for a subnormal `q` the product `q * 2` is
  exact and the other operations have normal results, so the model holds there too. A proof from
  bit-level lemmas that require a normal exact result (magnitude in `[2^-126, 2^128)`) has to treat
  these inputs separately. A target that flushes subnormals to zero is not covered.
* At the top, `q * (q + 2)` overflows at about `q = 2^64`. Above that the model does not hold, and
  the computed value is `+0`.

The bound is relative to `reflC q`, not in units in the last place.

The constant comes from `√(q (q + 2)) ≤ 1 + q`: the sum `d + c` weights the more accurate term
`d` (one rounding) at least as much as `c` (three roundings), so it carries a relative error of
at most `3/2 u + 1/2 u²` rather than `2 u + u²`.
-/

namespace KmReal

/-- The unit roundoff of binary32 with round-to-nearest, `2^-24`. -/
noncomputable def u32 : ℝ := 1 / 2 ^ 24

theorem u32_nonneg : 0 ≤ u32 := by
  unfold u32
  positivity

theorem u32_le : u32 ≤ 1 / 100 := by
  unfold u32
  norm_num

/-- `√(q (q + 2)) ≤ 1 + q` for `q ≥ 0`, since `(1 + q)² = q (q + 2) + 1`. -/
theorem sqrt_rad_le_one_add {q : ℝ} (hq : 0 ≤ q) : Real.sqrt (q * (q + 2)) ≤ 1 + q := by
  have hS0 : 0 ≤ Real.sqrt (q * (q + 2)) := Real.sqrt_nonneg _
  have hS2 : Real.sqrt (q * (q + 2)) ^ 2 = q * (q + 2) :=
    Real.sq_sqrt (mul_nonneg hq (by linarith))
  by_contra h
  have h' : 1 + q < Real.sqrt (q * (q + 2)) := not_le.mp h
  nlinarith [mul_pos (sub_pos.mpr h')
    (show (0 : ℝ) < Real.sqrt (q * (q + 2)) + (1 + q) by linarith)]

/-- A rounding factor `1 + δ` with `|δ| ≤ u` lies in `[1 - u, 1 + u]`. -/
theorem factor_bounds {u δ : ℝ} (h : |δ| ≤ u) : 1 - u ≤ 1 + δ ∧ 1 + δ ≤ 1 + u := by
  have h' := abs_le.mp h
  constructor
  · linarith [h'.1]
  · linarith [h'.2]

/-- Two rounding factors multiply to a number in `[(1 - u)², (1 + u)²]`. -/
theorem prod_bounds {u δ1 δ2 : ℝ} (hu1 : u ≤ 1) (h1 : |δ1| ≤ u) (h2 : |δ2| ≤ u) :
    (1 - u) ^ 2 ≤ (1 + δ1) * (1 + δ2) ∧ (1 + δ1) * (1 + δ2) ≤ (1 + u) ^ 2 := by
  obtain ⟨l1, r1⟩ := factor_bounds h1
  obtain ⟨l2, r2⟩ := factor_bounds h2
  constructor
  · have hx : (1 - u) * (1 - u) ≤ (1 + δ1) * (1 + δ2) :=
      mul_le_mul l1 l2 (by linarith) (by linarith)
    linarith [hx]
  · have hx : (1 + δ1) * (1 + δ2) ≤ (1 + u) * (1 + u) :=
      mul_le_mul r1 r2 (by linarith) (by linarith)
    linarith [hx]

/-- A number in `[(1 - u)², (1 + u)²]` has its square root in `[1 - u, 1 + u]`. -/
theorem sqrt_bounds {u m : ℝ} (hu0 : 0 ≤ u) (hlo : (1 - u) ^ 2 ≤ m) (hhi : m ≤ (1 + u) ^ 2) :
    1 - u ≤ Real.sqrt m ∧ Real.sqrt m ≤ 1 + u := by
  have hm0 : 0 ≤ m := le_trans (sq_nonneg _) hlo
  have hs0 : 0 ≤ Real.sqrt m := Real.sqrt_nonneg m
  have hs2 : Real.sqrt m ^ 2 = m := Real.sq_sqrt hm0
  constructor
  · by_contra h
    have h' : Real.sqrt m < 1 - u := not_le.mp h
    nlinarith [mul_pos (sub_pos.mpr h') (show (0 : ℝ) < (1 - u) + Real.sqrt m by linarith)]
  · by_contra h
    have h' : 1 + u < Real.sqrt m := not_le.mp h
    nlinarith [mul_pos (sub_pos.mpr h') (show (0 : ℝ) < Real.sqrt m + (1 + u) by linarith)]

/-- The rounded square root of the twice-rounded radicand, relative to the exact square root:
`√((1 + δ1)(1 + δ2)) (1 + δ3) ∈ [(1 - u)², (1 + u)²]`. -/
theorem sqrt_factor_bounds {u δ1 δ2 δ3 : ℝ} (hu0 : 0 ≤ u) (hu1 : u ≤ 1)
    (h1 : |δ1| ≤ u) (h2 : |δ2| ≤ u) (h3 : |δ3| ≤ u) :
    (1 - u) ^ 2 ≤ Real.sqrt ((1 + δ1) * (1 + δ2)) * (1 + δ3) ∧
      Real.sqrt ((1 + δ1) * (1 + δ2)) * (1 + δ3) ≤ (1 + u) ^ 2 := by
  obtain ⟨hm_lo, hm_hi⟩ := prod_bounds hu1 h1 h2
  obtain ⟨s_lo, s_hi⟩ := sqrt_bounds hu0 hm_lo hm_hi
  obtain ⟨l3, r3⟩ := factor_bounds h3
  have hs0 : 0 ≤ Real.sqrt ((1 + δ1) * (1 + δ2)) := Real.sqrt_nonneg _
  constructor
  · have hx : (1 - u) * (1 - u) ≤ Real.sqrt ((1 + δ1) * (1 + δ2)) * (1 + δ3) :=
      mul_le_mul s_lo l3 (by linarith) hs0
    linarith [hx]
  · have hx : Real.sqrt ((1 + δ1) * (1 + δ2)) * (1 + δ3) ≤ (1 + u) * (1 + u) :=
      mul_le_mul s_hi r3 (by linarith) (by linarith)
    linarith [hx]

/-- The rounded sum of `P (1 + δ)` and `S g`, with `0 ≤ S ≤ P` and `g ∈ [(1 - u)², (1 + u)²]`,
is within `3/2 u + 1/2 u²` of `P + S`, relatively. -/
theorem sum_bounds {u P S g δ : ℝ} (hu0 : 0 ≤ u) (hu1 : u ≤ 1) (hS0 : 0 ≤ S) (hSP : S ≤ P)
    (hδ : |δ| ≤ u) (hg_lo : (1 - u) ^ 2 ≤ g) (hg_hi : g ≤ (1 + u) ^ 2) :
    (P + S) * (1 - 3 / 2 * u + 1 / 2 * u ^ 2) ≤ P * (1 + δ) + S * g ∧
      P * (1 + δ) + S * g ≤ (P + S) * (1 + 3 / 2 * u + 1 / 2 * u ^ 2) := by
  obtain ⟨l, r⟩ := factor_bounds hδ
  have hP0 : 0 ≤ P := le_trans hS0 hSP
  have a1 : P * (1 - u) ≤ P * (1 + δ) := mul_le_mul_of_nonneg_left l hP0
  have a2 : P * (1 + δ) ≤ P * (1 + u) := mul_le_mul_of_nonneg_left r hP0
  have b1 : S * (1 - u) ^ 2 ≤ S * g := mul_le_mul_of_nonneg_left hg_lo hS0
  have b2 : S * g ≤ S * (1 + u) ^ 2 := mul_le_mul_of_nonneg_left hg_hi hS0
  have hv1 : 0 ≤ u * (1 - u) := mul_nonneg hu0 (by linarith)
  have hv2 : 0 ≤ u * (1 + u) := mul_nonneg hu0 (by linarith)
  have k1 : 0 ≤ (P - S) * (u * (1 - u)) := mul_nonneg (by linarith) hv1
  have k2 : 0 ≤ (P - S) * (u * (1 + u)) := mul_nonneg (by linarith) hv2
  constructor
  · linarith [a1, b1, k1]
  · linarith [a2, b2, k2]

/-- The polynomial inequality behind the upper side of the bound, for `0 ≤ u ≤ 1/100`. -/
theorem poly_upper {u : ℝ} (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) :
    1 + u ≤ (1 + (7 / 2 * u + 7 * u ^ 2)) * ((1 - 3 / 2 * u + 1 / 2 * u ^ 2) * (1 - u)) := by
  -- the difference is u² (1/4 - 11 u) + u⁴ (49/4 - 7/2 u)
  have k1 : 0 ≤ u ^ 2 * (1 / 4 - 11 * u) := mul_nonneg (sq_nonneg u) (by linarith)
  have k2 : 0 ≤ u ^ 4 * (49 / 4 - 7 / 2 * u) := mul_nonneg (pow_nonneg hu0 4) (by linarith)
  nlinarith [k1, k2]

/-- The polynomial inequality behind the lower side of the bound, for `0 ≤ u`. -/
theorem poly_lower {u : ℝ} (hu0 : 0 ≤ u) :
    (1 - (7 / 2 * u + 7 * u ^ 2)) * ((1 + 3 / 2 * u + 1 / 2 * u ^ 2) * (1 + u)) ≤ 1 - u := by
  -- the difference is 55/4 u² + 24 u³ + 63/4 u⁴ + 7/2 u⁵
  nlinarith [pow_nonneg hu0 2, pow_nonneg hu0 3, pow_nonneg hu0 4, pow_nonneg hu0 5]

/-- The bound for a denominator `P + S` with `0 ≤ S ≤ P`, `1 ≤ P`, computed as
`e = (P (1 + δ4) + S g)(1 + δ5)` and inverted as `y = (1 / e)(1 + δ6)`. -/
theorem roundoff_core {u P S g δ4 δ5 δ6 e y : ℝ} (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100)
    (hS0 : 0 ≤ S) (hSP : S ≤ P) (hP1 : 1 ≤ P)
    (hg_lo : (1 - u) ^ 2 ≤ g) (hg_hi : g ≤ (1 + u) ^ 2)
    (h4 : |δ4| ≤ u) (h5 : |δ5| ≤ u) (h6 : |δ6| ≤ u)
    (he : e = (P * (1 + δ4) + S * g) * (1 + δ5)) (hy : y = 1 / e * (1 + δ6)) :
    |y - 1 / (P + S)| ≤ (7 / 2 * u + 7 * u ^ 2) * (1 / (P + S)) := by
  have hu1 : u ≤ 1 := by linarith
  obtain ⟨s_lo, s_hi⟩ := sum_bounds hu0 hu1 hS0 hSP h4 hg_lo hg_hi
  obtain ⟨l5, r5⟩ := factor_bounds h5
  obtain ⟨l6, r6⟩ := factor_bounds h6
  have hD : 0 < P + S := by linarith
  have hl : 0 < 1 - 3 / 2 * u + 1 / 2 * u ^ 2 := by nlinarith [sq_nonneg u]
  have hh : 0 < 1 + 3 / 2 * u + 1 / 2 * u ^ 2 := by nlinarith [sq_nonneg u]
  have hsum0 : 0 < P * (1 + δ4) + S * g := lt_of_lt_of_le (mul_pos hD hl) s_lo
  have he_lo : (P + S) * (1 - 3 / 2 * u + 1 / 2 * u ^ 2) * (1 - u) ≤ e := by
    rw [he]
    exact mul_le_mul s_lo l5 (by linarith) hsum0.le
  have he_hi : e ≤ (P + S) * (1 + 3 / 2 * u + 1 / 2 * u ^ 2) * (1 + u) := by
    rw [he]
    exact mul_le_mul s_hi r5 (by linarith) (mul_pos hD hh).le
  have he0 : 0 < e := lt_of_lt_of_le (mul_pos (mul_pos hD hl) (by linarith)) he_lo
  have hye : y * e = 1 + δ6 := by
    rw [hy, mul_comm (1 / e) (1 + δ6), mul_assoc, one_div, inv_mul_cancel₀ he0.ne', mul_one]
  obtain ⟨R, hR⟩ : ∃ R : ℝ, R = 1 / (P + S) := ⟨_, rfl⟩
  rw [← hR]
  have hR0 : 0 < R := by
    rw [hR]
    exact div_pos one_pos hD
  have hRD : R * (P + S) = 1 := by
    rw [hR, one_div, inv_mul_cancel₀ hD.ne']
  -- `R e` is the computed denominator relative to the exact one
  have hRe_lo : (1 - 3 / 2 * u + 1 / 2 * u ^ 2) * (1 - u) ≤ R * e := by
    have hx := mul_le_mul_of_nonneg_left he_lo hR0.le
    have heq : R * ((P + S) * (1 - 3 / 2 * u + 1 / 2 * u ^ 2) * (1 - u)) =
        (1 - 3 / 2 * u + 1 / 2 * u ^ 2) * (1 - u) := by
      linear_combination ((1 - 3 / 2 * u + 1 / 2 * u ^ 2) * (1 - u)) * hRD
    linarith [hx, heq]
  have hRe_hi : R * e ≤ (1 + 3 / 2 * u + 1 / 2 * u ^ 2) * (1 + u) := by
    have hx := mul_le_mul_of_nonneg_left he_hi hR0.le
    have heq : R * ((P + S) * (1 + 3 / 2 * u + 1 / 2 * u ^ 2) * (1 + u)) =
        (1 + 3 / 2 * u + 1 / 2 * u ^ 2) * (1 + u) := by
      linear_combination ((1 + 3 / 2 * u + 1 / 2 * u ^ 2) * (1 + u)) * hRD
    linarith [hx, heq]
  have hp1 := poly_upper hu0 hu
  have hp2 := poly_lower hu0
  have hρ : 7 / 2 * u + 7 * u ^ 2 ≤ 1 := by
    have hv : 0 ≤ u * (1 - u) := mul_nonneg hu0 (by linarith)
    nlinarith [hv]
  have hup : y ≤ (1 + (7 / 2 * u + 7 * u ^ 2)) * R := by
    by_contra hcon
    have hlt : (1 + (7 / 2 * u + 7 * u ^ 2)) * R < y := not_le.mp hcon
    have h' := mul_lt_mul_of_pos_right hlt he0
    have h'' := mul_le_mul_of_nonneg_left hRe_lo
      (show (0 : ℝ) ≤ 1 + (7 / 2 * u + 7 * u ^ 2) by nlinarith [sq_nonneg u])
    linarith [h', h'', hye, r6, hp1]
  have hlo : (1 - (7 / 2 * u + 7 * u ^ 2)) * R ≤ y := by
    by_contra hcon
    have hlt : y < (1 - (7 / 2 * u + 7 * u ^ 2)) * R := not_le.mp hcon
    have h' := mul_lt_mul_of_pos_right hlt he0
    have h'' := mul_le_mul_of_nonneg_left hRe_hi
      (show (0 : ℝ) ≤ 1 - (7 / 2 * u + 7 * u ^ 2) by linarith)
    linarith [h', h'', hye, l6, hp2]
  rw [abs_le]
  constructor
  · linarith [hlo]
  · linarith [hup]

/-- **The bound under the rounding model**, for any unit roundoff `0 ≤ u ≤ 1/100`: if each of the
six operations of `reflC q` is the exact operation on the computed operands times `1 + δi` with
`|δi| ≤ u`, the computed `y` is within `(7/2 u + 7 u²) · reflC q` of `reflC q`. -/
theorem reflC_roundoff {u q a b c d e y δ1 δ2 δ3 δ4 δ5 δ6 : ℝ}
    (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) (hq : 0 ≤ q)
    (h1 : |δ1| ≤ u) (h2 : |δ2| ≤ u) (h3 : |δ3| ≤ u)
    (h4 : |δ4| ≤ u) (h5 : |δ5| ≤ u) (h6 : |δ6| ≤ u)
    (ha : a = (q + 2) * (1 + δ1)) (hb : b = q * a * (1 + δ2))
    (hc : c = Real.sqrt b * (1 + δ3)) (hd : d = (1 + q) * (1 + δ4))
    (he : e = (d + c) * (1 + δ5)) (hy : y = 1 / e * (1 + δ6)) :
    |y - reflC q| ≤ (7 / 2 * u + 7 * u ^ 2) * reflC q := by
  have hu1 : u ≤ 1 := by linarith
  have hS0 : 0 ≤ Real.sqrt (q * (q + 2)) := Real.sqrt_nonneg _
  have hSP := sqrt_rad_le_one_add hq
  have hb' : b = (q * (q + 2)) * ((1 + δ1) * (1 + δ2)) := by
    rw [hb, ha]
    ring
  have hsb : Real.sqrt b = Real.sqrt (q * (q + 2)) * Real.sqrt ((1 + δ1) * (1 + δ2)) := by
    rw [hb']
    exact Real.sqrt_mul (mul_nonneg hq (by linarith)) _
  obtain ⟨hg_lo, hg_hi⟩ := sqrt_factor_bounds hu0 hu1 h1 h2 h3
  have he' : e = ((1 + q) * (1 + δ4) + Real.sqrt (q * (q + 2)) *
      (Real.sqrt ((1 + δ1) * (1 + δ2)) * (1 + δ3))) * (1 + δ5) := by
    rw [he, hd, hc, hsb]
    ring
  unfold reflC
  exact roundoff_core hu0 hu hS0 hSP (by linarith) hg_lo hg_hi h4 h5 h6 he' hy

/-- `reflC_roundoff` with the unit roundoff of binary32, `u = 2^-24`. -/
theorem reflC_roundoff32 {q a b c d e y δ1 δ2 δ3 δ4 δ5 δ6 : ℝ} (hq : 0 ≤ q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32)
    (h4 : |δ4| ≤ u32) (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32)
    (ha : a = (q + 2) * (1 + δ1)) (hb : b = q * a * (1 + δ2))
    (hc : c = Real.sqrt b * (1 + δ3)) (hd : d = (1 + q) * (1 + δ4))
    (he : e = (d + c) * (1 + δ5)) (hy : y = 1 / e * (1 + δ6)) :
    |y - reflC q| ≤ (7 / 2 * u32 + 7 * u32 ^ 2) * reflC q :=
  reflC_roundoff u32_nonneg u32_le hq h1 h2 h3 h4 h5 h6 ha hb hc hd he hy

/-- The same bound against the original form `refl q = (1 + q) - √(q q + 2 q)`, which is the same
real number (`refl_eq_reflB`, `reflC_eq_reflB`). -/
theorem refl_roundoff32 {q a b c d e y δ1 δ2 δ3 δ4 δ5 δ6 : ℝ} (hq : 0 ≤ q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32)
    (h4 : |δ4| ≤ u32) (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32)
    (ha : a = (q + 2) * (1 + δ1)) (hb : b = q * a * (1 + δ2))
    (hc : c = Real.sqrt b * (1 + δ3)) (hd : d = (1 + q) * (1 + δ4))
    (he : e = (d + c) * (1 + δ5)) (hy : y = 1 / e * (1 + δ6)) :
    |y - refl q| ≤ (7 / 2 * u32 + 7 * u32 ^ 2) * refl q := by
  have h : refl q = reflC q := by
    rw [refl_eq_reflB hq, reflC_eq_reflB]
  rw [h]
  exact reflC_roundoff32 hq h1 h2 h3 h4 h5 h6 ha hb hc hd he hy

/-- The constant for binary32 is below `3.5000005 u`. -/
theorem rho32_le : 7 / 2 * u32 + 7 * u32 ^ 2 ≤ 7000001 / 2000000 * u32 := by
  unfold u32
  norm_num

/-- An absolute bound relative to a positive `x` is a relative error `δ`: `y = x (1 + δ)`. -/
theorem rel_of_abs_le {x y ρ : ℝ} (hx : 0 < x) (h : |y - x| ≤ ρ * x) :
    ∃ δ : ℝ, |δ| ≤ ρ ∧ y = x * (1 + δ) := by
  have hxi : x * x⁻¹ = 1 := mul_inv_cancel₀ hx.ne'
  have hi0 : 0 < x⁻¹ := inv_pos.mpr hx
  refine ⟨(y - x) * x⁻¹, ?_, ?_⟩
  · rw [abs_mul, abs_of_pos hi0]
    calc |y - x| * x⁻¹ ≤ ρ * x * x⁻¹ := mul_le_mul_of_nonneg_right h hi0.le
      _ = ρ := by rw [mul_assoc, hxi, mul_one]
  · linear_combination (x - y) * hxi

/-- `reflC_roundoff32` in the shape of the single-operation model:
`y = reflC q · (1 + δ)` with `|δ| ≤ 7/2 u + 7 u²`, `u = 2^-24`. -/
theorem reflC_roundoff32_rel {q a b c d e y δ1 δ2 δ3 δ4 δ5 δ6 : ℝ} (hq : 0 ≤ q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32)
    (h4 : |δ4| ≤ u32) (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32)
    (ha : a = (q + 2) * (1 + δ1)) (hb : b = q * a * (1 + δ2))
    (hc : c = Real.sqrt b * (1 + δ3)) (hd : d = (1 + q) * (1 + δ4))
    (he : e = (d + c) * (1 + δ5)) (hy : y = 1 / e * (1 + δ6)) :
    ∃ δ : ℝ, |δ| ≤ 7 / 2 * u32 + 7 * u32 ^ 2 ∧ y = reflC q * (1 + δ) := by
  have hpos : 0 < reflC q := by
    rw [reflC_eq_reflB]
    exact reflB_pos hq
  exact rel_of_abs_le hpos (reflC_roundoff32 hq h1 h2 h3 h4 h5 h6 ha hb hc hd he hy)

end KmReal
