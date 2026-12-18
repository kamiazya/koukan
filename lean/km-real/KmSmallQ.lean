import KmRoundoff
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.NormNum
import Mathlib.Tactic.Positivity

/-!
# The factored reflectance near `q = 0`, over the reals

For `0 ≤ q ≤ 2^-127`, the factored rationalised reflectance
`reflC q = 1 / ((1 + q) + √(q (q + 2)))` is within `2^-62` of `1`. This file proves, **over the
reals**:

* `small_sum_le`: `q + √(q (q + 2)) ≤ 2^-62`;
* `reflC_small_bounds`: `1 - 2^-62 ≤ reflC q ≤ 1`;
* `reflC_near_one`: `|1 - reflC q| ≤ 2^-62`;
* `reflC_near_one_rel`: `|1 - reflC q| < u32 / 2 · reflC q`, with `u32 = 2^-24`;
* `reflC_nearest_one`: `1` is strictly nearer to `reflC q` than any real `f` with
  `f ≤ 1 - 2^-24` or `f ≥ 1 + 2^-23`.

The bound `2^-62` is not the tightest: at `q = 2^-127`, `q + √(q (q + 2))` is slightly above
`2^-63`, so `2^-63` does not hold and `2^-62` is the smallest power of two that does.

**What these theorems do not say.** Nothing here is about the bits of `f32` or about how an
implementation rounds. `reflC_nearest_one` says that the round-to-nearest value of `reflC q` in
binary32 is exactly `1` only together with two facts that are not proven here:

* the binary32 values next to `1` are `1 - 2^-24` below and `1 + 2^-23` above, so every binary32
  value other than `1` satisfies the hypothesis on `f` (a fact about the binary32 grid; proving
  it from the bit encoding needs a lemma that every value in a binade is a multiple of that
  binade's spacing);
* the reference value is a binary32 value nearest to `reflC q` (the definition of a correctly
  rounded result).

The inequality is strict, so no tie can occur and the rounding of ties does not matter.

The range `0 ≤ q ≤ 2^-127` is the one where a proof from bit-level lemmas that need a normal
exact product (`2^-126 ≤ |q (q + 2)|`) does not apply. This file gives the real-number half of
the argument that the binary32 program returns `1` there; the bit-level half is not here.
-/

namespace KmReal

/-- For `0 ≤ q ≤ 2^-127`, `q + √(q (q + 2)) ≤ 2^-62`. -/
theorem small_sum_le {q : ℝ} (hq0 : 0 ≤ q) (hq : q ≤ 1 / 2 ^ 127) :
    q + Real.sqrt (q * (q + 2)) ≤ 1 / 2 ^ 62 := by
  obtain ⟨t, ht⟩ : ∃ t : ℝ, t = 1 / 2 ^ 62 := ⟨_, rfl⟩
  obtain ⟨e, he⟩ : ∃ e : ℝ, e = 1 / 2 ^ 127 := ⟨_, rfl⟩
  rw [← ht]
  rw [← he] at hq
  have ht0 : 0 ≤ t := by rw [ht]; positivity
  have hnum : (2 + 2 * t) * e < t * t := by rw [ht, he]; norm_num
  have hs0 : 0 ≤ Real.sqrt (q * (q + 2)) := Real.sqrt_nonneg _
  have hs2 : Real.sqrt (q * (q + 2)) * Real.sqrt (q * (q + 2)) = q * (q + 2) :=
    Real.mul_self_sqrt (mul_nonneg hq0 (by linarith))
  by_contra h
  have h' : t - q < Real.sqrt (q * (q + 2)) := by linarith [not_le.mp h]
  have hsq : (t - q) * (t - q) < Real.sqrt (q * (q + 2)) * Real.sqrt (q * (q + 2)) :=
    mul_self_lt_mul_self (by linarith) h'
  have htq : t * q ≤ t * e := mul_le_mul_of_nonneg_left hq ht0
  nlinarith [hsq, hs2, htq, hnum, hq]

/-- For `0 ≤ q ≤ 2^-127`, `1 - 2^-62 ≤ reflC q ≤ 1`. -/
theorem reflC_small_bounds {q : ℝ} (hq0 : 0 ≤ q) (hq : q ≤ 1 / 2 ^ 127) :
    1 - 1 / 2 ^ 62 ≤ reflC q ∧ reflC q ≤ 1 := by
  have hS := small_sum_le hq0 hq
  have hs0 : 0 ≤ Real.sqrt (q * (q + 2)) := Real.sqrt_nonneg _
  obtain ⟨D, hD⟩ : ∃ D : ℝ, D = (1 + q) + Real.sqrt (q * (q + 2)) := ⟨_, rfl⟩
  have hR : reflC q = 1 / D := by unfold reflC; rw [hD]
  have hD1 : 1 ≤ D := by linarith
  have hD0 : 0 < D := by linarith
  have hle1 : 1 / D ≤ 1 := by rw [div_le_one hD0]; exact hD1
  have hge : 1 - (D - 1) ≤ 1 / D := by
    rw [le_div_iff₀ hD0]
    nlinarith [sq_nonneg (D - 1)]
  rw [hR]
  constructor
  · linarith
  · exact hle1

/-- For `0 ≤ q ≤ 2^-127`, `|1 - reflC q| ≤ 2^-62`. -/
theorem reflC_near_one {q : ℝ} (hq0 : 0 ≤ q) (hq : q ≤ 1 / 2 ^ 127) :
    |1 - reflC q| ≤ 1 / 2 ^ 62 := by
  obtain ⟨h1, h2⟩ := reflC_small_bounds hq0 hq
  rw [abs_of_nonneg (show (0 : ℝ) ≤ 1 - reflC q by linarith)]
  linarith

-- The style linter `constructorNameAsVariable` walks the proof term and reaches the maximum
-- recursion depth on the numerals `norm_num` leaves for `2 ^ 62` and `2 ^ 24`; it checks
-- variable names only, so turning it off here affects no proof.
set_option linter.constructorNameAsVariable false in
/-- For `0 ≤ q ≤ 2^-127`, `reflC q` is within `u32 / 2 · reflC q` of `1`, strictly. -/
theorem reflC_near_one_rel {q : ℝ} (hq0 : 0 ≤ q) (hq : q ≤ 1 / 2 ^ 127) :
    |1 - reflC q| < u32 / 2 * reflC q := by
  obtain ⟨hR, -⟩ := reflC_small_bounds hq0 hq
  have hu : (1 : ℝ) / 2 ^ 62 < u32 / 2 * (1 - 1 / 2 ^ 62) := by unfold u32; norm_num
  have hu0 : (0 : ℝ) ≤ u32 / 2 := by unfold u32; positivity
  have h3 : u32 / 2 * (1 - 1 / 2 ^ 62) ≤ u32 / 2 * reflC q :=
    mul_le_mul_of_nonneg_left hR hu0
  have h4 := reflC_near_one hq0 hq
  linarith

set_option linter.constructorNameAsVariable false in
/-- For `0 ≤ q ≤ 2^-127`, `1` is strictly nearer to `reflC q` than every real `f` with
`f ≤ 1 - 2^-24` or `1 + 2^-23 ≤ f`. With the binary32 neighbours of `1` being `1 - 2^-24` and
`1 + 2^-23` (not proven here), every binary32 value other than `1` is such an `f`. -/
theorem reflC_nearest_one {q f : ℝ} (hq0 : 0 ≤ q) (hq : q ≤ 1 / 2 ^ 127)
    (hf : f ≤ 1 - 1 / 2 ^ 24 ∨ 1 + 1 / 2 ^ 23 ≤ f) : |reflC q - 1| < |reflC q - f| := by
  obtain ⟨hR0, hR1⟩ := reflC_small_bounds hq0 hq
  have hc1 : (1 : ℝ) / 2 ^ 62 + 1 / 2 ^ 62 < 1 / 2 ^ 24 := by norm_num
  have hc2 : (0 : ℝ) < 1 / 2 ^ 23 := by positivity
  rw [abs_of_nonpos (show reflC q - 1 ≤ 0 by linarith)]
  rcases hf with hf | hf
  · rw [abs_of_nonneg (show (0 : ℝ) ≤ reflC q - f by linarith)]
    linarith
  · rw [abs_of_nonpos (show reflC q - f ≤ 0 by linarith)]
    linarith

end KmReal
