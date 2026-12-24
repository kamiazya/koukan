import KmRoundoff
import Mathlib.Algebra.GroupWithZero.Basic
import Mathlib.Algebra.Order.GroupWithZero.Basic
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.NormNum
import Mathlib.Tactic.Positivity

/-!
# From a relative error bound to a distance in units in the last place, on the binary32 normal grid

`KmRoundoff` bounds the computed reflectance relative to the exact one. The pre-registered
acceptance metric is a distance in units in the last place: `|ord(y) - ord(RN(R))| ≤ 4`, where
`ord` numbers the binary32 values in increasing order. This file connects the two.

The grid is modelled over `ℝ`, without bit patterns. A positive normal binary32 value is a pair
`(e, m)` of integers with `-126 ≤ e ≤ 127` and `2^23 ≤ m < 2^24`, standing for `m · 2^(e - 23)`;
its binade is `[2^e, 2^(e+1))` and the spacing there is `2^(e - 23)`. Its index is
`ord (e, m) = (e + 127) · 2^23 + (m - 2^23)`, which for these values is the index of the
encoding read as an unsigned integer (subnormals and `+0` below it). That last correspondence is
stated, not proven: nothing here reads bits.

What is proven:

* `ord_sub_mul_le`: for `x.e ≤ y.e`, `(ord y - ord x) · spacing x ≤ y - x` — the index distance
  is at most the real distance measured in the spacing of the lower value, across binades too.
* `ord_le_of_val_le`: `ord` is monotone in the value.
* `ord_sub_le_four`: for `x ≤ y` with `y - x < 5 · spacing x`, `0 ≤ ord y - ord x ≤ 4`.
* `abs_ord_sub_le_four`: if `|y - x| ≤ 5 · 2^-24 · x` and `|y - x| ≤ 5 · 2^-24 · y`, then
  `|ord y - ord x| ≤ 4`.
* `abs_ord_sub_le_four_of_rel`, **the main lemma**: for real `R > 0` and positive normal `r`, `y`
  with `|r - R| ≤ u R` (`u = 2^-24`) and `|y - R| ≤ ρ R` with `ρ ≤ 3.5000005 u`,
  `|ord y - ord r| ≤ 4`.
* `reflC_ord_le_four`: the main lemma with `KmRoundoff.reflC_roundoff32`. Under the per-operation
  rounding model of `reflC_roundoff32`, if the computed `y` and a value `r` with
  `|r - reflC q| ≤ u · reflC q` are both positive normal binary32 values, they are at most 4 apart
  in `ord`.

What is assumed, and not proven here:

* That `r` is within `u · R` of `R`. Rounding to nearest gives this for
  `R ∈ [2^-126, 2^128 - 2^103)`. It fails just below `2^-126` (ties to even can round up to
  `2^-126`), and from `2^128 - 2^103` on, `R` rounds to infinity. Rounding to nearest is not
  defined in this file, so this is a hypothesis. For the reflectance it does not bind:
  `reflC q ≤ 1`, and wherever the rounding model holds (`q` below about `2^64`) it is above
  about `2^-65`.
* The per-operation rounding model of `KmRoundoff` (one correctly rounded operation per step).
  Re-association (fast-math) breaks it, and so do WGSL's accuracy rules: division and `sqrt`
  there are not correctly rounded. Contraction into an FMA cannot occur here, because no
  multiplication is followed directly by an addition of its result.
* That both values are normal: a subnormal or zero `y` or `r` is outside the representation, so
  the results say nothing about subnormal results or flush-to-zero targets.
* That `ord` above agrees with the order of the binary32 encodings (no bit-level link).
* Nothing here is about a particular CPU, GPU, or compiler.
-/

namespace KmReal

/-- A positive normal binary32 value `m · 2^(e - 23)`, `-126 ≤ e ≤ 127`, `2^23 ≤ m < 2^24`. -/
structure Normal32 where
  e : ℤ
  m : ℤ
  he_lo : -126 ≤ e
  he_hi : e ≤ 127
  hm_lo : 8388608 ≤ m
  hm_hi : m < 16777216

namespace Normal32

/-- The spacing of the grid in the binade of `x`, `2^(e - 23)`. -/
noncomputable def spacing (x : Normal32) : ℝ := (2 : ℝ) ^ (x.e - 23)

/-- The real value `m · 2^(e - 23)`. -/
noncomputable def val (x : Normal32) : ℝ := (x.m : ℝ) * x.spacing

/-- The index of `x` among the binary32 values, `(e + 127) · 2^23 + (m - 2^23)`. -/
def ord (x : Normal32) : ℤ := (x.e + 127) * 8388608 + (x.m - 8388608)

theorem spacing_pos (x : Normal32) : 0 < x.spacing := by
  unfold Normal32.spacing
  exact zpow_pos (by norm_num) _

theorem m_lo (x : Normal32) : (8388608 : ℝ) ≤ x.m := by
  exact_mod_cast x.hm_lo

theorem m_hi (x : Normal32) : (x.m : ℝ) < 16777216 := by
  exact_mod_cast x.hm_hi

/-- `x < 2^24 · spacing x`: the spacing is more than `2^-24 · x`. -/
theorem val_lt (x : Normal32) : x.val < 16777216 * x.spacing := by
  unfold Normal32.val
  exact mul_lt_mul_of_pos_right x.m_hi x.spacing_pos

/-- `k + 1 ≤ 2^k`. -/
theorem succ_le_two_pow (k : ℕ) : (k : ℝ) + 1 ≤ (2 : ℝ) ^ k := by
  induction k with
  | zero => norm_num
  | succ n ih =>
    rw [pow_succ]
    push_cast
    have hn : (0 : ℝ) ≤ n := Nat.cast_nonneg n
    linarith

/-- Going up `k` binades multiplies the spacing by `2^k`. -/
theorem spacing_of_e_le {x y : Normal32} (h : x.e ≤ y.e) :
    ∃ k : ℕ, y.e = x.e + k ∧ y.spacing = x.spacing * 2 ^ k := by
  obtain ⟨k, hk⟩ := Int.eq_ofNat_of_zero_le (sub_nonneg.mpr h)
  refine ⟨k, by omega, ?_⟩
  have he : y.e - 23 = (x.e - 23) + (k : ℤ) := by omega
  unfold Normal32.spacing
  rw [he, zpow_add₀ (two_ne_zero : (2 : ℝ) ≠ 0), zpow_natCast]

/-- The index distance, in the spacing of the lower binade, is at most the real distance. -/
theorem ord_sub_mul_le {x y : Normal32} (h : x.e ≤ y.e) :
    ((y.ord - x.ord : ℤ) : ℝ) * x.spacing ≤ y.val - x.val := by
  obtain ⟨k, hk, hs⟩ := spacing_of_e_le h
  have hi : y.ord - x.ord = (k : ℤ) * 8388608 + y.m - x.m := by
    unfold Normal32.ord
    omega
  have hd : ((y.ord - x.ord : ℤ) : ℝ) = (k : ℝ) * 8388608 + (y.m : ℝ) - (x.m : ℝ) := by
    rw [hi]
    push_cast <;> ring
  have hk0 : (0 : ℝ) ≤ k := Nat.cast_nonneg k
  have hb := succ_le_two_pow k
  have hym := y.m_lo
  have hsp := x.spacing_pos
  have h1 : (8388608 : ℝ) * ((2 : ℝ) ^ k - 1) ≤ (y.m : ℝ) * ((2 : ℝ) ^ k - 1) :=
    mul_le_mul_of_nonneg_right hym (by linarith)
  have h2 : (k : ℝ) * 8388608 + (y.m : ℝ) ≤ (y.m : ℝ) * 2 ^ k := by linarith
  have h3 := mul_le_mul_of_nonneg_right h2 hsp.le
  rw [hd]
  unfold Normal32.val
  rw [hs]
  linarith

/-- A lower value lies in the same or a lower binade. -/
theorem e_le_of_val_le {x y : Normal32} (h : x.val ≤ y.val) : x.e ≤ y.e := by
  by_contra hlt
  have hyx : y.e ≤ x.e := by omega
  obtain ⟨k, hk, hs⟩ := spacing_of_e_le hyx
  have hk1 : 1 ≤ k := by omega
  have hb := succ_le_two_pow k
  have hk1r : (1 : ℝ) ≤ k := by exact_mod_cast hk1
  have h2 : (2 : ℝ) ≤ 2 ^ k := by linarith
  have hsy := y.spacing_pos
  have hx := x.m_lo
  have hy := y.val_lt
  have h3 : y.spacing * 2 ≤ y.spacing * 2 ^ k := mul_le_mul_of_nonneg_left h2 hsy.le
  have h4 : 8388608 * x.spacing ≤ x.val := by
    unfold Normal32.val
    exact mul_le_mul_of_nonneg_right hx x.spacing_pos.le
  rw [hs] at h4
  linarith

/-- `ord` is monotone in the value. -/
theorem ord_le_of_val_le {x y : Normal32} (h : x.val ≤ y.val) : x.ord ≤ y.ord := by
  obtain ⟨k, hk, hs⟩ := spacing_of_e_le (e_le_of_val_le h)
  rcases Nat.eq_zero_or_pos k with hk0 | hk0
  · subst hk0
    have hs' : y.spacing = x.spacing := by rw [hs, pow_zero, mul_one]
    have hm : (x.m : ℝ) ≤ y.m := by
      unfold Normal32.val at h
      rw [hs'] at h
      exact le_of_mul_le_mul_right h x.spacing_pos
    have hm' : x.m ≤ y.m := by exact_mod_cast hm
    unfold Normal32.ord
    omega
  · have hxm := x.hm_hi
    have hym := y.hm_lo
    unfold Normal32.ord
    omega

/-- Less than five spacings of the lower value apart means at most four steps of the grid. -/
theorem ord_sub_le_four {x y : Normal32} (h : x.val ≤ y.val)
    (hd : y.val - x.val < 5 * x.spacing) : 0 ≤ y.ord - x.ord ∧ y.ord - x.ord ≤ 4 := by
  have h0 := ord_le_of_val_le h
  have h1 := ord_sub_mul_le (e_le_of_val_le h)
  have h2 : ((y.ord - x.ord : ℤ) : ℝ) * x.spacing < 5 * x.spacing := lt_of_le_of_lt h1 hd
  have h3 : ((y.ord - x.ord : ℤ) : ℝ) < 5 := lt_of_mul_lt_mul_right h2 x.spacing_pos.le
  have h4 : y.ord - x.ord < 5 := by exact_mod_cast h3
  constructor <;> omega

/-- A distance of at most `5 · 2^-24` relative to each of the two values is at most 4 steps. -/
theorem abs_ord_sub_le_four {x y : Normal32}
    (hx : |y.val - x.val| ≤ 5 / 16777216 * x.val)
    (hy : |y.val - x.val| ≤ 5 / 16777216 * y.val) : |y.ord - x.ord| ≤ 4 := by
  have hxs := x.val_lt
  have hys := y.val_lt
  obtain ⟨hx1, hx2⟩ := abs_le.mp hx
  obtain ⟨hy1, hy2⟩ := abs_le.mp hy
  rcases le_total x.val y.val with h | h
  · have hd : y.val - x.val < 5 * x.spacing := by linarith
    obtain ⟨a, b⟩ := ord_sub_le_four h hd
    rw [abs_le]
    constructor <;> omega
  · have hd : x.val - y.val < 5 * y.spacing := by linarith
    obtain ⟨a, b⟩ := ord_sub_le_four h hd
    rw [abs_le]
    constructor <;> omega

end Normal32

/-- **The main lemma.** For `R > 0`, a positive normal `r` within `u R` of `R` (as `RN(R)` is, for
`R ∈ [2^-126, 2^128 - 2^103)`) and a positive normal `y` within `ρ R` of `R`, `ρ ≤ 3.5000005 u`,
`u = 2^-24`: `y` and `r` are at most 4 apart in `ord`. -/
theorem abs_ord_sub_le_four_of_rel {R ρ : ℝ} {r y : Normal32} (hR : 0 < R)
    (hr : |r.val - R| ≤ u32 * R) (hy : |y.val - R| ≤ ρ * R)
    (hρ : ρ ≤ 7000001 / 2000000 * u32) : |y.ord - r.ord| ≤ 4 := by
  have hu : u32 = 1 / 16777216 := by
    unfold u32
    norm_num
  rw [hu] at hr hρ
  have hP : ρ * R ≤ 7000001 / 2000000 * (1 / 16777216) * R :=
    mul_le_mul_of_nonneg_right hρ hR.le
  obtain ⟨hr1, hr2⟩ := abs_le.mp hr
  obtain ⟨hy1, hy2⟩ := abs_le.mp hy
  apply Normal32.abs_ord_sub_le_four
  · rw [abs_le]
    constructor <;> linarith
  · rw [abs_le]
    constructor <;> linarith

/-- **The ULP form of the reflectance bound.** Under the per-operation rounding model of
`reflC_roundoff32`, if the computed `y` and a value `r` within `u · reflC q` of `reflC q`
(`u = 2^-24`; a nearest binary32 value of a normal `reflC q` is one, which is assumed, not proven
here) are both positive normal
binary32 values, then `|ord y - ord r| ≤ 4`. -/
theorem reflC_ord_le_four {q a b c d e δ1 δ2 δ3 δ4 δ5 δ6 : ℝ} {r y : Normal32} (hq : 0 ≤ q)
    (h1 : |δ1| ≤ u32) (h2 : |δ2| ≤ u32) (h3 : |δ3| ≤ u32)
    (h4 : |δ4| ≤ u32) (h5 : |δ5| ≤ u32) (h6 : |δ6| ≤ u32)
    (ha : a = (q + 2) * (1 + δ1)) (hb : b = q * a * (1 + δ2))
    (hc : c = Real.sqrt b * (1 + δ3)) (hd : d = (1 + q) * (1 + δ4))
    (he : e = (d + c) * (1 + δ5)) (hy : y.val = 1 / e * (1 + δ6))
    (hr : |r.val - reflC q| ≤ u32 * reflC q) : |y.ord - r.ord| ≤ 4 := by
  have hpos : 0 < reflC q := by
    rw [reflC_eq_reflB]
    exact reflB_pos hq
  have hrel := reflC_roundoff32 hq h1 h2 h3 h4 h5 h6 ha hb hc hd he hy
  exact abs_ord_sub_le_four_of_rel hpos hr hrel rho32_le

end KmReal
