import KmRoundoff
import Mathlib.Tactic.LinearCombination
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.NormNum
import Mathlib.Tactic.Positivity
import Mathlib.Tactic.Ring

/-!
# A relative-error bound for the F arm of the range-switched reflectance, under a rounding model

For `q > 0` the reflectance `reflC q` is also `(1/q) / ((1 + 1/q) + √(1 + 2/q))` (`reflC_eq_F`).
The F arm evaluates that form in seven rounded operations:

```
r = 1 / q        v = 2 / q        w = 1 + v
s = √w           d = 1 + r        e = d + s        y = r / e
```

(the literals `1` and `2` are exact). As in `KmRoundoff.lean`, this file assumes the standard model
of each operation as a hypothesis over `ℝ`: the computed result is the exact result of the
operation on the computed operands times `1 + δ` with `|δ| ≤ u`. It proves, for `q > 0`:

* `reflF_roundoff`: for any `0 ≤ u ≤ 1/100`, `|y - reflC q| ≤ (9/2 u + 14 u²) · reflC q`;
* `reflF_roundoff32`: the same with `u = 2^-24`, the unit roundoff of binary32 with
  round-to-nearest;
* `rhoF32_le`: `9/2 u + 14 u² ≤ 4.500001 u` for `u = 2^-24`, and `reflF_roundoff32_dec`, the bound
  with that decimal constant;
* `reflF_roundoff32_rel`: the bound in the shape `y = reflC q · (1 + δ)`, `|δ| ≤ 9/2 u + 14 u²`.

**This is conditional on the per-operation model.** Nothing here is about the bits of `f32`, and
it is not established here that a particular implementation computes each operation with a
correctly rounded result. It covers only the reflectance step from a `q` that is already a number
`> 0`; how `q` itself was computed, which arm is selected and the selection itself are outside it.

Where the model holds for a correctly rounded binary32 implementation (stated, not proven): every
operation needs a normal, finite result. `2 / q` overflows for `q` below about `2^-127`, and
`y ≈ 1 / (2 q)` is subnormal for `q` above about `2^125`; neither range is covered.

The bound is relative to `reflC q`, not in units in the last place. It is not the tightest one:
the rounding error of `r` enters both the numerator and `d`, and this proof uses that only
through the division by `1 + δ1` (`sum_boundsF`), which leaves a first-order term `2 u` on the `1`
of `d` and `3 u` on `s`; `√(1 + 2/q) ≤ 1 + 1/q` then caps the weighted sum at `5/2 u`. With exact
rationals and `δi ∈ {-u, 0, u}`, the worst case found has first-order coefficient `17/4`, reached
as `q` grows.
-/

namespace KmReal

/-- `√(1 + 2 p) ≤ 1 + p` for `p ≥ 0`, since `(1 + p)² = 1 + 2 p + p²`. -/
theorem sqrt_one_add_two_le {p : ℝ} (hp : 0 ≤ p) : Real.sqrt (1 + 2 * p) ≤ 1 + p := by
  by_contra h
  have h' : 1 + p < Real.sqrt (1 + 2 * p) := not_le.mp h
  have hm := mul_self_lt_mul_self (by linarith : (0 : ℝ) ≤ 1 + p) h'
  have hss : Real.sqrt (1 + 2 * p) * Real.sqrt (1 + 2 * p) = 1 + 2 * p :=
    Real.mul_self_sqrt (by linarith)
  linarith [hm, hss, sq_nonneg p]

/-- For `w ≥ 0`, an `x` in `[w (1 - u)², w (1 + u)²]` has `√x` in `[√w (1 - u), √w (1 + u)]`. -/
theorem sqrt_scaled_bounds {u w x : ℝ} (hu0 : 0 ≤ u) (hu1 : u ≤ 1) (hw : 0 ≤ w)
    (hlo : w * (1 - u) ^ 2 ≤ x) (hhi : x ≤ w * (1 + u) ^ 2) :
    Real.sqrt w * (1 - u) ≤ Real.sqrt x ∧ Real.sqrt x ≤ Real.sqrt w * (1 + u) := by
  have hx0 : 0 ≤ x := le_trans (mul_nonneg hw (sq_nonneg _)) hlo
  have hW0 : 0 ≤ Real.sqrt w := Real.sqrt_nonneg w
  have hX0 : 0 ≤ Real.sqrt x := Real.sqrt_nonneg x
  have hWW : Real.sqrt w * Real.sqrt w = w := Real.mul_self_sqrt hw
  have hXX : Real.sqrt x * Real.sqrt x = x := Real.mul_self_sqrt hx0
  constructor
  · by_contra h
    have h' : Real.sqrt x < Real.sqrt w * (1 - u) := not_le.mp h
    have hm := mul_self_lt_mul_self hX0 h'
    have heq : Real.sqrt w * (1 - u) * (Real.sqrt w * (1 - u)) = w * (1 - u) ^ 2 := by
      linear_combination (1 - u) ^ 2 * hWW
    linarith [hm, heq, hXX, hlo]
  · by_contra h
    have h' : Real.sqrt w * (1 + u) < Real.sqrt x := not_le.mp h
    have hm := mul_self_lt_mul_self (mul_nonneg hW0 (by linarith)) h'
    have heq : Real.sqrt w * (1 + u) * (Real.sqrt w * (1 + u)) = w * (1 + u) ^ 2 := by
      linear_combination (1 + u) ^ 2 * hWW
    linarith [hm, heq, hXX, hhi]

/-- The computed radicand `(1 + 2 p (1 + δ2)) (1 + δ3)` lies in `[(1 + 2 p)(1 - u)², (1 + 2 p)(1 + u)²]`:
the rounding of `2 / q` reaches `1 + 2/q` with weight `2 p / (1 + 2 p) ≤ 1`. -/
theorem radicand_bounds {u p δ2 δ3 : ℝ} (hu0 : 0 ≤ u) (hu1 : u ≤ 1) (hp : 0 ≤ p)
    (h2 : |δ2| ≤ u) (h3 : |δ3| ≤ u) :
    (1 + 2 * p) * (1 - u) ^ 2 ≤ (1 + 2 * p * (1 + δ2)) * (1 + δ3) ∧
      (1 + 2 * p * (1 + δ2)) * (1 + δ3) ≤ (1 + 2 * p) * (1 + u) ^ 2 := by
  obtain ⟨l2, r2⟩ := factor_bounds h2
  obtain ⟨l3, r3⟩ := factor_bounds h3
  have k1 : 0 ≤ p * ((1 + δ2) - (1 - u)) := mul_nonneg hp (by linarith)
  have k2 : 0 ≤ p * ((1 + u) - (1 + δ2)) := mul_nonneg hp (by linarith)
  have a_lo : (1 + 2 * p) * (1 - u) ≤ 1 + 2 * p * (1 + δ2) := by linarith [k1]
  have a_hi : 1 + 2 * p * (1 + δ2) ≤ (1 + 2 * p) * (1 + u) := by linarith [k2]
  have ha0 : 0 ≤ (1 + 2 * p) * (1 - u) := mul_nonneg (by linarith) (by linarith)
  constructor
  · have hx := mul_le_mul a_lo l3 (by linarith : (0 : ℝ) ≤ 1 - u) (le_trans ha0 a_lo)
    linarith [hx]
  · have hx := mul_le_mul a_hi r3 (by linarith : (0 : ℝ) ≤ 1 + δ3)
      (mul_nonneg (by linarith) (by linarith) : (0 : ℝ) ≤ (1 + 2 * p) * (1 + u))
    linarith [hx]

/-- The rounded sum `d + s`, with `d = (1 + p (1 + δ1))(1 + δ5)` and `s ∈ [S (1 - u)², S (1 + u)²]`,
`0 ≤ S ≤ 1 + p`, relative to `(1 + δ1)(1 + p + S)`: dividing by `1 + δ1` (the rounding of `r`,
which the numerator `r` carries too) leaves first-order errors `2 u` on `1`, `u` on `p` and `3 u`
on `S`, and `S ≤ 1 + p` caps their weighted sum at `5/2 u`. -/
theorem sum_boundsF {u p S s δ1 δ5 : ℝ} (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) (hp : 0 ≤ p)
    (hS0 : 0 ≤ S) (hSp : S ≤ 1 + p) (h1 : |δ1| ≤ u) (h5 : |δ5| ≤ u)
    (hs_lo : S * (1 - u) ^ 2 ≤ s) (hs_hi : s ≤ S * (1 + u) ^ 2) :
    (1 + δ1) * (1 + p + S) * (1 - 5 / 2 * u) ≤ (1 + p * (1 + δ1)) * (1 + δ5) + s ∧
      (1 + p * (1 + δ1)) * (1 + δ5) + s ≤ (1 + δ1) * (1 + p + S) * (1 + 5 / 2 * u + 5 * u ^ 2) := by
  obtain ⟨l1, r1⟩ := factor_bounds h1
  obtain ⟨l5, r5⟩ := factor_bounds h5
  have ht0 : 0 ≤ 1 + δ1 := by linarith
  have hpt0 : 0 ≤ p * (1 + δ1) := mul_nonneg hp ht0
  -- the term `1` of `d`
  have kA1 : 0 ≤ (1 + u - (1 + δ1)) * (1 - 2 * u) := mul_nonneg (by linarith) (by linarith)
  have kA2 : 0 ≤ ((1 + δ1) - (1 - u)) * (1 + 2 * u + 3 * u ^ 2) :=
    mul_nonneg (by linarith) (by linarith [sq_nonneg u])
  have kA3 : 0 ≤ u ^ 2 * (1 - 3 * u) := mul_nonneg (sq_nonneg u) (by linarith)
  -- the term `r` of `d`
  have kB1 : p * (1 + δ1) * (1 - u) ≤ p * (1 + δ1) * (1 + δ5) :=
    mul_le_mul_of_nonneg_left l5 hpt0
  have kB2 : p * (1 + δ1) * (1 + δ5) ≤ p * (1 + δ1) * (1 + u) :=
    mul_le_mul_of_nonneg_left r5 hpt0
  -- the term `s`
  have kC1 : 0 ≤ (1 + u - (1 + δ1)) * (S * (1 - 3 * u)) :=
    mul_nonneg (by linarith) (mul_nonneg hS0 (by linarith))
  have kC2 : 0 ≤ S * u ^ 2 := mul_nonneg hS0 (sq_nonneg u)
  have kC3 : 0 ≤ ((1 + δ1) - (1 - u)) * (S * (1 + 3 * u + 5 * u ^ 2)) :=
    mul_nonneg (by linarith) (mul_nonneg hS0 (by linarith [sq_nonneg u]))
  have kC4 : 0 ≤ S * (u ^ 2 * (1 - 5 * u)) :=
    mul_nonneg hS0 (mul_nonneg (sq_nonneg u) (by linarith))
  -- the weights, from `S ≤ 1 + p`
  have kW1 : 0 ≤ (1 + δ1) * u * (1 + p - S) := mul_nonneg (mul_nonneg ht0 hu0) (by linarith)
  have kW2 : 0 ≤ (1 + δ1) * u * p := mul_nonneg (mul_nonneg ht0 hu0) hp
  have kW3 : 0 ≤ (1 + δ1) * u ^ 2 := mul_nonneg ht0 (sq_nonneg u)
  have kW4 : 0 ≤ (1 + δ1) * p * u ^ 2 := mul_nonneg (mul_nonneg ht0 hp) (sq_nonneg u)
  constructor
  · linarith [kA1, sq_nonneg u, l5, kB1, kC1, kC2, hs_lo, kW1, kW2]
  · linarith [kA2, kA3, r5, kB2, kC3, kC4, hs_hi, kW1, kW2, kW3, kW4]

/-- The polynomial inequality behind the upper side of the bound, for `0 ≤ u ≤ 1/100`. -/
theorem poly_upperF {u : ℝ} (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) :
    1 + u ≤ (1 + (9 / 2 * u + 14 * u ^ 2)) * ((1 - 5 / 2 * u) * (1 - u)) := by
  -- the difference is u² (3/4 - 151/4 u) + 35 u⁴
  have k1 : 0 ≤ u ^ 2 * (3 / 4 - 151 / 4 * u) := mul_nonneg (sq_nonneg u) (by linarith)
  have k2 : 0 ≤ u ^ 4 := pow_nonneg hu0 4
  nlinarith [k1, k2]

/-- The polynomial inequality behind the lower side of the bound, for `0 ≤ u`. -/
theorem poly_lowerF {u : ℝ} (hu0 : 0 ≤ u) :
    (1 - (9 / 2 * u + 14 * u ^ 2)) * ((1 + 5 / 2 * u + 5 * u ^ 2) * (1 + u)) ≤ 1 - u := by
  -- the difference is 89/4 u² + 311/4 u³ + 255/2 u⁴ + 70 u⁵
  nlinarith [pow_nonneg hu0 2, pow_nonneg hu0 3, pow_nonneg hu0 4, pow_nonneg hu0 5]

theorem rhoF_nonneg {u : ℝ} (hu0 : 0 ≤ u) : 0 ≤ 9 / 2 * u + 14 * u ^ 2 := by
  nlinarith [sq_nonneg u]

theorem rhoF_le_one {u : ℝ} (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) : 9 / 2 * u + 14 * u ^ 2 ≤ 1 := by
  have hv : 0 ≤ u * (1 / 100 - u) := mul_nonneg hu0 (by linarith)
  nlinarith [hv]

/-- A quotient `y` with `y e = N (1 + δ)`, `e ∈ [M L, M H]` and `R M = N`, `R > 0`, is within
`ρ R` of `R` when `1 + u ≤ (1 + ρ) L` and `(1 - ρ) H ≤ 1 - u`. -/
theorem quot_core {u ρ L H M N R e y δ : ℝ} (hM : 0 < M) (hR0 : 0 < R) (hRM : R * M = N)
    (hL : 0 < L) (he_lo : M * L ≤ e) (he_hi : e ≤ M * H) (hδ : |δ| ≤ u)
    (hye : y * e = N * (1 + δ)) (hpu : 1 + u ≤ (1 + ρ) * L) (hpl : (1 - ρ) * H ≤ 1 - u)
    (hρ1 : ρ ≤ 1) (hρ0 : 0 ≤ ρ) :
    |y - R| ≤ ρ * R := by
  obtain ⟨l, r⟩ := factor_bounds hδ
  have he0 : 0 < e := lt_of_lt_of_le (mul_pos hM hL) he_lo
  have hN0 : 0 ≤ N := by
    rw [← hRM]
    exact (mul_pos hR0 hM).le
  have hup : y ≤ (1 + ρ) * R := by
    by_contra hcon
    have hlt : (1 + ρ) * R < y := not_le.mp hcon
    have h1 := mul_lt_mul_of_pos_right hlt he0
    have h2 := mul_le_mul_of_nonneg_left he_lo
      (mul_nonneg (by linarith) hR0.le : (0 : ℝ) ≤ (1 + ρ) * R)
    have h3 := mul_le_mul_of_nonneg_left r hN0
    have h4 := mul_le_mul_of_nonneg_left hpu hN0
    have heq : (1 + ρ) * R * (M * L) = N * ((1 + ρ) * L) := by
      linear_combination ((1 + ρ) * L) * hRM
    linarith [h1, h2, h3, h4, heq, hye]
  have hlo : (1 - ρ) * R ≤ y := by
    by_contra hcon
    have hlt : y < (1 - ρ) * R := not_le.mp hcon
    have h1 := mul_lt_mul_of_pos_right hlt he0
    have h2 := mul_le_mul_of_nonneg_left he_hi
      (mul_nonneg (by linarith) hR0.le : (0 : ℝ) ≤ (1 - ρ) * R)
    have h3 := mul_le_mul_of_nonneg_left l hN0
    have h4 := mul_le_mul_of_nonneg_left hpl hN0
    have heq : (1 - ρ) * R * (M * H) = N * ((1 - ρ) * H) := by
      linear_combination ((1 - ρ) * H) * hRM
    linarith [h1, h2, h3, h4, heq, hye]
  rw [abs_le]
  constructor
  · linarith [hlo]
  · linarith [hup]

/-- The bound for the F sequence written in `p = 1 / q > 0`, against `p / (1 + p + √(1 + 2 p))`. -/
theorem roundoffF_core {u p r v w s d e y δ1 δ2 δ3 δ4 δ5 δ6 δ7 : ℝ}
    (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) (hp : 0 < p)
    (h1 : |δ1| ≤ u) (h2 : |δ2| ≤ u) (h3 : |δ3| ≤ u) (h4 : |δ4| ≤ u)
    (h5 : |δ5| ≤ u) (h6 : |δ6| ≤ u) (h7 : |δ7| ≤ u)
    (hr : r = p * (1 + δ1)) (hv : v = 2 * p * (1 + δ2)) (hw : w = (1 + v) * (1 + δ3))
    (hs : s = Real.sqrt w * (1 + δ4)) (hd : d = (1 + r) * (1 + δ5))
    (he : e = (d + s) * (1 + δ6)) (hy : y = r / e * (1 + δ7)) :
    |y - p / (1 + p + Real.sqrt (1 + 2 * p))| ≤
      (9 / 2 * u + 14 * u ^ 2) * (p / (1 + p + Real.sqrt (1 + 2 * p))) := by
  have hu1 : u ≤ 1 := by linarith
  obtain ⟨S, hS⟩ : ∃ S : ℝ, S = Real.sqrt (1 + 2 * p) := ⟨_, rfl⟩
  rw [← hS]
  have hS0 : 0 ≤ S := by
    rw [hS]
    exact Real.sqrt_nonneg _
  have hSp : S ≤ 1 + p := by
    rw [hS]
    exact sqrt_one_add_two_le hp.le
  -- the square root `s`
  have hw' : w = (1 + 2 * p * (1 + δ2)) * (1 + δ3) := by rw [hw, hv]
  obtain ⟨hw_lo, hw_hi⟩ := radicand_bounds hu0 hu1 hp.le h2 h3
  rw [← hw'] at hw_lo hw_hi
  obtain ⟨sq_lo, sq_hi⟩ :=
    sqrt_scaled_bounds hu0 hu1 (by linarith : (0 : ℝ) ≤ 1 + 2 * p) hw_lo hw_hi
  rw [← hS] at sq_lo sq_hi
  obtain ⟨l4, r4⟩ := factor_bounds h4
  have hsw0 : 0 ≤ Real.sqrt w := Real.sqrt_nonneg w
  have hs_lo : S * (1 - u) ^ 2 ≤ s := by
    have hx := mul_le_mul sq_lo l4 (by linarith : (0 : ℝ) ≤ 1 - u) hsw0
    rw [hs]
    linarith [hx]
  have hs_hi : s ≤ S * (1 + u) ^ 2 := by
    have hx := mul_le_mul sq_hi r4 (by linarith : (0 : ℝ) ≤ 1 + δ4)
      (mul_nonneg hS0 (by linarith) : (0 : ℝ) ≤ S * (1 + u))
    rw [hs]
    linarith [hx]
  -- the sum `d + s` and the rounded `e`
  obtain ⟨X_lo, X_hi⟩ := sum_boundsF hu0 hu hp.le hS0 hSp h1 h5 hs_lo hs_hi
  have hd' : d = (1 + p * (1 + δ1)) * (1 + δ5) := by rw [hd, hr]
  rw [← hd'] at X_lo X_hi
  obtain ⟨l6, r6⟩ := factor_bounds h6
  have hD : 0 < 1 + p + S := by linarith
  have ht : 0 < 1 + δ1 := by linarith [(factor_bounds h1).1]
  have hM : 0 < (1 + δ1) * (1 + p + S) := mul_pos ht hD
  have hk0 : 0 < 1 - 5 / 2 * u := by linarith
  have hL : 0 < (1 - 5 / 2 * u) * (1 - u) := mul_pos hk0 (by linarith)
  have hXlo0 : 0 ≤ (1 + δ1) * (1 + p + S) * (1 - 5 / 2 * u) := (mul_pos hM hk0).le
  have he_lo : (1 + δ1) * (1 + p + S) * ((1 - 5 / 2 * u) * (1 - u)) ≤ e := by
    have hx := mul_le_mul X_lo l6 (by linarith : (0 : ℝ) ≤ 1 - u) (le_trans hXlo0 X_lo)
    rw [he]
    linarith [hx]
  have he_hi : e ≤ (1 + δ1) * (1 + p + S) * ((1 + 5 / 2 * u + 5 * u ^ 2) * (1 + u)) := by
    have hx := mul_le_mul X_hi r6 (by linarith : (0 : ℝ) ≤ 1 + δ6)
      (mul_nonneg hM.le (by linarith [sq_nonneg u]) :
        (0 : ℝ) ≤ (1 + δ1) * (1 + p + S) * (1 + 5 / 2 * u + 5 * u ^ 2))
    rw [he]
    linarith [hx]
  -- the quotient `y`
  have he0 : e ≠ 0 := (lt_of_lt_of_le (mul_pos hM hL) he_lo).ne'
  have hye : y * e = p * (1 + δ1) * (1 + δ7) := by
    have key : y * e = p * (1 + δ1) * (1 + δ7) * (e⁻¹ * e) := by
      rw [hy, hr, div_eq_mul_inv]
      ring
    rw [key, inv_mul_cancel₀ he0, mul_one]
  obtain ⟨R, hR⟩ : ∃ R : ℝ, R = p / (1 + p + S) := ⟨_, rfl⟩
  rw [← hR]
  have hR0 : 0 < R := by
    rw [hR]
    exact div_pos hp hD
  have hRD : R * (1 + p + S) = p := by
    rw [hR, div_eq_mul_inv, mul_assoc, inv_mul_cancel₀ hD.ne', mul_one]
  have hRM : R * ((1 + δ1) * (1 + p + S)) = p * (1 + δ1) := by
    linear_combination (1 + δ1) * hRD
  exact quot_core hM hR0 hRM hL he_lo he_hi h7 hye (poly_upperF hu0 hu) (poly_lowerF hu0)
    (rhoF_le_one hu0 hu) (rhoF_nonneg hu0)

/-- For `q > 0`, `reflC q = (1/q) / ((1 + 1/q) + √(1 + 2/q))`, the form the F arm evaluates. -/
theorem reflC_eq_F {q : ℝ} (hq : 0 < q) :
    reflC q = 1 / q / (1 + 1 / q + Real.sqrt (1 + 2 * (1 / q))) := by
  obtain ⟨p, hp⟩ : ∃ p : ℝ, p = 1 / q := ⟨_, rfl⟩
  rw [← hp]
  have hpq : p * q = 1 := by
    rw [hp]
    exact one_div_mul_cancel hq.ne'
  have hp0 : 0 < p := by
    rw [hp]
    exact div_pos one_pos hq
  obtain ⟨S, hS⟩ : ∃ S : ℝ, S = Real.sqrt (1 + 2 * p) := ⟨_, rfl⟩
  rw [← hS]
  have hS0 : 0 ≤ S := by
    rw [hS]
    exact Real.sqrt_nonneg _
  have hD : 0 < 1 + p + S := by linarith
  have hrad : q * (q + 2) = q ^ 2 * (1 + 2 * p) := by linear_combination (-2 * q) * hpq
  have hsq : Real.sqrt (q * (q + 2)) = q * S := by
    rw [hrad, Real.sqrt_mul (sq_nonneg q), Real.sqrt_sq hq.le, hS]
  have hK : (1 + q) + q * S = q * (1 + p + S) := by linear_combination (-1 : ℝ) * hpq
  unfold reflC
  rw [hsq, hK, eq_div_iff hD.ne', one_div, mul_inv, mul_assoc, inv_mul_cancel₀ hD.ne', mul_one,
    hp, one_div]

/-- `reflC q > 0` for `q > 0`. -/
theorem reflC_pos {q : ℝ} (hq : 0 < q) : 0 < reflC q := by
  rw [reflC_eq_reflB]
  exact reflB_pos hq.le

/-- **The bound under the rounding model**, for any unit roundoff `0 ≤ u ≤ 1/100`: if each of the
seven operations of the F arm is the exact operation on the computed operands times `1 + δi` with
`|δi| ≤ u`, the computed `y` is within `(9/2 u + 14 u²) · reflC q` of `reflC q`, for every
`q > 0`. -/
theorem reflF_roundoff {u q r v w s d e y δ1 δ2 δ3 δ4 δ5 δ6 δ7 : ℝ}
    (hu0 : 0 ≤ u) (hu : u ≤ 1 / 100) (hq : 0 < q)
    (h1 : |δ1| ≤ u) (h2 : |δ2| ≤ u) (h3 : |δ3| ≤ u) (h4 : |δ4| ≤ u)
    (h5 : |δ5| ≤ u) (h6 : |δ6| ≤ u) (h7 : |δ7| ≤ u)
    (hr : r = 1 / q * (1 + δ1)) (hv : v = 2 / q * (1 + δ2)) (hw : w = (1 + v) * (1 + δ3))
    (hs : s = Real.sqrt w * (1 + δ4)) (hd : d = (1 + r) * (1 + δ5))
    (he : e = (d + s) * (1 + δ6)) (hy : y = r / e * (1 + δ7)) :
    |y - reflC q| ≤ (9 / 2 * u + 14 * u ^ 2) * reflC q := by
  have hv' : v = 2 * (1 / q) * (1 + δ2) := by
    rw [hv]
    ring
  rw [reflC_eq_F hq]
  exact roundoffF_core hu0 hu (div_pos one_pos hq) h1 h2 h3 h4 h5 h6 h7 hr hv' hw hs hd he hy

/-- `reflF_roundoff` with the unit roundoff of binary32, `u = 2^-24`. -/
theorem reflF_roundoff32 {q r v w s d e y δ1 δ2 δ3 δ4 δ5 δ6 δ7 : ℝ} (hq : 0 < q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32) (h4 : |δ4| ≤ u32)
    (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32) (h7 : |δ7| ≤ u32)
    (hr : r = 1 / q * (1 + δ1)) (hv : v = 2 / q * (1 + δ2)) (hw : w = (1 + v) * (1 + δ3))
    (hs : s = Real.sqrt w * (1 + δ4)) (hd : d = (1 + r) * (1 + δ5))
    (he : e = (d + s) * (1 + δ6)) (hy : y = r / e * (1 + δ7)) :
    |y - reflC q| ≤ (9 / 2 * u32 + 14 * u32 ^ 2) * reflC q :=
  reflF_roundoff u32_nonneg u32_le hq h1 h2 h3 h4 h5 h6 h7 hr hv hw hs hd he hy

/-- The constant for binary32 is below `4.500001 u`. -/
theorem rhoF32_le : 9 / 2 * u32 + 14 * u32 ^ 2 ≤ 4500001 / 1000000 * u32 := by
  unfold u32
  norm_num

/-- `reflF_roundoff32` with the decimal constant: `|y - reflC q| ≤ 4.500001 u · reflC q`. -/
theorem reflF_roundoff32_dec {q r v w s d e y δ1 δ2 δ3 δ4 δ5 δ6 δ7 : ℝ} (hq : 0 < q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32) (h4 : |δ4| ≤ u32)
    (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32) (h7 : |δ7| ≤ u32)
    (hr : r = 1 / q * (1 + δ1)) (hv : v = 2 / q * (1 + δ2)) (hw : w = (1 + v) * (1 + δ3))
    (hs : s = Real.sqrt w * (1 + δ4)) (hd : d = (1 + r) * (1 + δ5))
    (he : e = (d + s) * (1 + δ6)) (hy : y = r / e * (1 + δ7)) :
    |y - reflC q| ≤ 4500001 / 1000000 * u32 * reflC q :=
  le_trans (reflF_roundoff32 hq h1 h2 h3 h4 h5 h6 h7 hr hv hw hs hd he hy)
    (mul_le_mul_of_nonneg_right rhoF32_le (reflC_pos hq).le)

/-- `reflF_roundoff32` in the shape of the single-operation model:
`y = reflC q · (1 + δ)` with `|δ| ≤ 9/2 u + 14 u²`, `u = 2^-24`. -/
theorem reflF_roundoff32_rel {q r v w s d e y δ1 δ2 δ3 δ4 δ5 δ6 δ7 : ℝ} (hq : 0 < q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32) (h4 : |δ4| ≤ u32)
    (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32) (h7 : |δ7| ≤ u32)
    (hr : r = 1 / q * (1 + δ1)) (hv : v = 2 / q * (1 + δ2)) (hw : w = (1 + v) * (1 + δ3))
    (hs : s = Real.sqrt w * (1 + δ4)) (hd : d = (1 + r) * (1 + δ5))
    (he : e = (d + s) * (1 + δ6)) (hy : y = r / e * (1 + δ7)) :
    ∃ δ : ℝ, |δ| ≤ 9 / 2 * u32 + 14 * u32 ^ 2 ∧ y = reflC q * (1 + δ) :=
  rel_of_abs_le (reflC_pos hq) (reflF_roundoff32 hq h1 h2 h3 h4 h5 h6 h7 hr hv hw hs hd he hy)

end KmReal
