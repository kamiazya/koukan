import Mathlib.Data.Real.Sqrt
import Mathlib.Tactic.FieldSimp
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Ring

/-!
# The Kubelka–Munk reflectance over the real numbers

The reflectance of an infinitely thick layer with the ratio `q ≥ 0` of absorption to scattering,
as `pg_body` and `pg_km` write it (`KoukanEvident.Pigment.reflR`, read over `ℝ`):

```
refl q = 1 + q - √(q q + 2 q)
```

and three rationalised forms of it, which differ only in how the radicand and its square root
are written (and so in how `f32` rounds them):

```
reflB q = 1 / ((1 + q) + √(q q + 2 q))
reflC q = 1 / ((1 + q) + √(q (q + 2)))
reflD q = 1 / ((1 + q) + √q √(q + 2))
```

Proven here, for `q ≥ 0`:

* `den_pos`, `one_le_den`: the denominator is at least `1`, so it is never zero;
* `refl_eq_reflB`, `reflC_eq_reflB`, `reflD_eq_reflB`: the four are the same real number;
* `refl_pos`, `refl_le_one`: `0 < refl q ≤ 1`;
* `refl_le_inv`: `refl q ≤ 1 / (1 + q)`, so `refl q` goes to `0` as `q` grows;
* `refl_strictAntiOn`, `refl_antitoneOn`: `refl` is strictly decreasing on `[0, ∞)`.

Nothing here is about `f32`: how each form rounds is a matter of tests, not of this package.
Built and its axioms checked by `check.sh km-real`, with mathlib `v4.36.0`, the revision of
`lean/energy`.
-/

namespace KmReal

/-- The radicand `q q + 2 q`. -/
noncomputable def rad (q : ℝ) : ℝ := q * q + 2 * q

/-- The denominator of the rationalised form, `(1 + q) + √(q q + 2 q)`. -/
noncomputable def den (q : ℝ) : ℝ := (1 + q) + Real.sqrt (rad q)

/-- The reflectance as the original writes it, `(1 + q) - √(q q + 2 q)`. -/
noncomputable def refl (q : ℝ) : ℝ := (1 + q) - Real.sqrt (rad q)

/-- The rationalised form, `1 / ((1 + q) + √(q q + 2 q))`. -/
noncomputable def reflB (q : ℝ) : ℝ := 1 / den q

/-- The rationalised form with the radicand factored. -/
noncomputable def reflC (q : ℝ) : ℝ := 1 / ((1 + q) + Real.sqrt (q * (q + 2)))

/-- The rationalised form with the square root split. -/
noncomputable def reflD (q : ℝ) : ℝ := 1 / ((1 + q) + Real.sqrt q * Real.sqrt (q + 2))

theorem rad_nonneg {q : ℝ} (hq : 0 ≤ q) : 0 ≤ rad q := by
  unfold rad
  have := mul_nonneg hq hq
  linarith

theorem one_le_den {q : ℝ} (hq : 0 ≤ q) : 1 ≤ den q := by
  unfold den
  have := Real.sqrt_nonneg (rad q)
  linarith

theorem den_pos {q : ℝ} (hq : 0 ≤ q) : 0 < den q := by
  have := one_le_den hq
  linarith

/-- `1 / b ≤ 1 / a` for `0 < a ≤ b`. -/
theorem one_div_le_of_le {a b : ℝ} (ha : 0 < a) (hab : a ≤ b) : 1 / b ≤ 1 / a :=
  one_div_le_one_div_of_le ha hab

/-- `1 / b < 1 / a` for `0 < a < b`. -/
theorem one_div_lt_of_lt {a b : ℝ} (ha : 0 < a) (hab : a < b) : 1 / b < 1 / a :=
  one_div_lt_one_div_of_lt ha hab

/-- The rationalisation: `(1 + q) - √(q q + 2 q) = 1 / ((1 + q) + √(q q + 2 q))` for `q ≥ 0`. -/
theorem refl_eq_reflB {q : ℝ} (hq : 0 ≤ q) : refl q = reflB q := by
  have hs : Real.sqrt (rad q) ^ 2 = rad q := Real.sq_sqrt (rad_nonneg hq)
  have hd : den q ≠ 0 := ne_of_gt (den_pos hq)
  have hprod : refl q * den q = 1 := by
    unfold refl den
    have : ((1 + q) - Real.sqrt (rad q)) * ((1 + q) + Real.sqrt (rad q)) =
        (1 + q) ^ 2 - Real.sqrt (rad q) ^ 2 := by ring
    rw [this, hs]
    unfold rad
    ring
  unfold reflB
  rw [eq_div_iff hd]
  exact hprod

theorem reflC_eq_reflB (q : ℝ) : reflC q = reflB q := by
  unfold reflC reflB den rad
  rw [show q * (q + 2) = q * q + 2 * q by ring]

theorem reflD_eq_reflB {q : ℝ} (hq : 0 ≤ q) : reflD q = reflB q := by
  unfold reflD reflB den rad
  rw [← Real.sqrt_mul hq (q + 2), show q * (q + 2) = q * q + 2 * q by ring]

theorem reflB_pos {q : ℝ} (hq : 0 ≤ q) : 0 < reflB q := div_pos one_pos (den_pos hq)

theorem refl_pos {q : ℝ} (hq : 0 ≤ q) : 0 < refl q := by
  rw [refl_eq_reflB hq]
  exact reflB_pos hq

theorem refl_le_one {q : ℝ} (hq : 0 ≤ q) : refl q ≤ 1 := by
  rw [refl_eq_reflB hq]
  unfold reflB
  have := one_div_le_of_le one_pos (one_le_den hq)
  rwa [div_one] at this

theorem refl_le_inv {q : ℝ} (hq : 0 ≤ q) : refl q ≤ 1 / (1 + q) := by
  rw [refl_eq_reflB hq]
  unfold reflB
  have h1 : (0 : ℝ) < 1 + q := by linarith
  have h2 : 1 + q ≤ den q := by
    unfold den
    have := Real.sqrt_nonneg (rad q)
    linarith
  exact one_div_le_of_le h1 h2

/-- The denominator is strictly increasing on `[0, ∞)`. -/
theorem den_lt {p q : ℝ} (hp : 0 ≤ p) (hpq : p < q) : den p < den q := by
  unfold den
  have hr : rad p < rad q := by
    unfold rad
    nlinarith [mul_pos (sub_pos.mpr hpq) (show (0 : ℝ) < q + p + 2 by linarith)]
  have := Real.sqrt_lt_sqrt (rad_nonneg hp) hr
  linarith

theorem refl_strictAntiOn : StrictAntiOn refl (Set.Ici 0) := by
  intro p hp q hq hpq
  have hp' : (0 : ℝ) ≤ p := hp
  have hq' : (0 : ℝ) ≤ q := hq
  rw [refl_eq_reflB hp', refl_eq_reflB hq']
  exact one_div_lt_of_lt (den_pos hp') (den_lt hp' hpq)

theorem refl_antitoneOn : AntitoneOn refl (Set.Ici 0) := by
  intro p hp q hq hpq
  rcases eq_or_lt_of_le hpq with h | h
  · subst h; exact le_refl _
  · exact le_of_lt (refl_strictAntiOn hp hq h)

end KmReal
