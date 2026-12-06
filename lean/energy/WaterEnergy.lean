import Mathlib.Algebra.BigOperators.Finprod
import Mathlib.Data.Real.Basic
import Mathlib.Data.Real.Sqrt
import Mathlib.Tactic.Linarith
import Mathlib.Tactic.Positivity
import Mathlib.Tactic.Ring

/-!
# Energy stability of the exact water step (Elias's scheme, uniform damping)

The exact real-number step of `KoukanEvident.Water` (the step that the `f32` program
approximates, and that koukan-nature's `GridWater::tick` computes in `f32`): on the grid
`ℤ × ℤ`, with a finite set `Ω` of updated cells, every other cell held at `0`, and the same
damping factor `d` at every cell of `Ω`, the next field `a` from the current field `b` and the
previous field `c` is

```
a x = d (S b x / 2 - c x)   (x ∈ Ω),     a x = 0   (x ∉ Ω),
S b x = b (x + e₁) + b (x - e₁) + b (x + e₂) + b (x - e₂)
```

(`IsStep`). This is the explicit (leapfrog) scheme of the wave equation with the five-point
Laplacian at the Courant number squared `C² = 1/2` (`2b + C² (S b - 4b) = S b / 2`), with the
damping factor applied to the whole new height (Hugo Elias's form). It is not the scheme of
takakazu's `experiments/wave-grid`, whose damping is a velocity term
`β (u⁺ - u⁻)` and whose energy theorems need `C² < 1/2` for a bound on the fields.

The energy of two consecutive fields is

```
E_d (a, b) = Σ a² - (d / 2) Σ a (S b) + d Σ b²
```

(`energy`), a sum over all cells of finitely many nonzero terms (`finsum`).

* `energy_step`: for every step, `E_d (a, b) = d · E_d (b, c)`, for every `d`.
* `energy_lower`: for `0 ≤ q ≤ 1` and `d = q²`,
  `(1 - q) Σ a² + q² (1 - q) Σ b² ≤ E_d (a, b)`; so the energy is nonnegative.
* `energy_decay`: for a sequence of fields in which each one is the step from the two before,
  with `d = q²`, `0 ≤ q ≤ 1`: `E_d (u (k + 1), u k) = d^k E_d (u 1, u 0)` and
  `(1 - q) Σ u (k + 1)² ≤ d^k E_d (u 1, u 0)`. For `0 ≤ d < 1` (`q = √d < 1`), the field itself
  is bounded by a geometrically decaying envelope: `Σ u (k + 1)² ≤ d^k E_d (u 1, u 0) / (1 - √d)`,
  whose square root shrinks by `√d` per step (`energy_decay_sqrt`). The field need not shrink at
  every step: from a single unit cell and a zero previous field, the second step is larger.

No Courant condition beyond the scheme's own `C² = 1/2` and no lower bound on `d` is needed.
At `d = 1` (no damping) the energy is conserved but the lower bound is `0`, and the bound says
nothing about the field (the checkerboard mode of the scheme is marginal).

What is not proven here: a damping factor that differs between cells (the original's leaves,
`0.97 · 0.6`, and stones and the outside of the bowl, `0`); nonzero values in the cells that are
not updated (the original's border cells, which a drop can set and which the step then never
writes); the `f32` rounding of the program; and that the program's cell expression is this
step (described, not proven).

## Searched before writing

mathlib v4.19.0 has no discrete Laplacian on `ℤ × ℤ` and no finite difference scheme (the
search of takakazu's `WaveEnergy` applies). The sums are `finsum` over `ℤ × ℤ`, and the
symmetry of the neighbour sum is a translation of the index (`finsum_comp_equiv` with
`Equiv.addRight`), as in `WaveEnergy`.
-/

namespace WaterEnergy

open Function

/-- A field on the grid: a real value per cell. -/
abbrev Field := ℤ × ℤ → ℝ

def e₁ : ℤ × ℤ := (1, 0)
def e₂ : ℤ × ℤ := (0, 1)

/-- The sum of the four neighbours. -/
def nb (b : Field) (x : ℤ × ℤ) : ℝ := b (x + e₁) + b (x - e₁) + b (x + e₂) + b (x - e₂)

/-- `a` is the exact step from `b` and `c` on the cells `Ω` with the damping factor `d`, every
other cell held at `0`. -/
def IsStep (d : ℝ) (Ω : Finset (ℤ × ℤ)) (a b c : Field) : Prop :=
  (∀ x ∉ Ω, a x = 0) ∧ ∀ x ∈ Ω, a x = d * (nb b x / 2 - c x)

/-- Vanishing outside `Ω`. -/
def Vanish (Ω : Finset (ℤ × ℤ)) (f : Field) : Prop := ∀ x ∉ Ω, f x = 0

theorem step_vanish {d : ℝ} {Ω : Finset (ℤ × ℤ)} {a b c : Field} (h : IsStep d Ω a b c) :
    Vanish Ω a := h.1

/-- The energy density at a cell. -/
noncomputable def density (d : ℝ) (a b : Field) (x : ℤ × ℤ) : ℝ := a x ^ 2 - d / 2 * (a x * nb b x) + d * b x ^ 2

/-- The energy of two consecutive fields. -/
noncomputable def energy (d : ℝ) (a b : Field) : ℝ := ∑ᶠ x, density d a b x

/-- `Σ a²`. -/
noncomputable def norm2 (a : Field) : ℝ := ∑ᶠ x, a x ^ 2

/-! ## Finite supports -/

/-- A function that vanishes outside a finite set has a finite support. -/
theorem finite_of_vanish {f : ℤ × ℤ → ℝ} (S : Finset (ℤ × ℤ)) (h : ∀ x ∉ S, f x = 0) :
    (support f).Finite :=
  S.finite_toSet.subset fun x hx => by
    by_contra hS
    exact hx (h x hS)

theorem finite_shift {f : ℤ × ℤ → ℝ} (hf : (support f).Finite) (v : ℤ × ℤ) :
    (support fun x => f (x + v)).Finite := by
  have : (support fun x => f (x + v)) = (· + v) ⁻¹' support f := rfl
  rw [this]
  exact hf.preimage (add_left_injective v).injOn

theorem finite_mul_left {f : ℤ × ℤ → ℝ} (g : ℤ × ℤ → ℝ) (hf : (support f).Finite) :
    (support fun x => f x * g x).Finite :=
  hf.subset (support_mul_subset_left f g)

theorem finite_mul_right {g : ℤ × ℤ → ℝ} (f : ℤ × ℤ → ℝ) (hg : (support g).Finite) :
    (support fun x => f x * g x).Finite :=
  hg.subset (support_mul_subset_right f g)

theorem finite_const_mul {f : ℤ × ℤ → ℝ} (hf : (support f).Finite) (r : ℝ) :
    (support fun x => r * f x).Finite :=
  hf.subset (support_mul_subset_right (fun _ => r) f)

theorem finite_add {f g : ℤ × ℤ → ℝ} (hf : (support f).Finite) (hg : (support g).Finite) :
    (support fun x => f x + g x).Finite :=
  (hf.union hg).subset (support_add _ _)

theorem finite_sub {f g : ℤ × ℤ → ℝ} (hf : (support f).Finite) (hg : (support g).Finite) :
    (support fun x => f x - g x).Finite :=
  (hf.union hg).subset (support_sub _ _)

theorem finite_sq {f : ℤ × ℤ → ℝ} (hf : (support f).Finite) : (support fun x => f x ^ 2).Finite :=
  hf.subset fun x hx => by
    simp only [mem_support, ne_eq] at hx ⊢
    exact fun h => hx (by rw [h]; ring)

/-- A sum does not change under a translation of the index. -/
theorem finsum_shift (f : ℤ × ℤ → ℝ) (v : ℤ × ℤ) : ∑ᶠ x, f (x + v) = ∑ᶠ x, f x :=
  finsum_comp_equiv (Equiv.addRight v)

/-! ## The symmetry of the neighbour sum -/

/-- `Σ b (x) c (x + v) = Σ b (x - v) c (x)`. -/
theorem finsum_mul_shift (b c : Field) (v : ℤ × ℤ) :
    ∑ᶠ x, b x * c (x + v) = ∑ᶠ x, b (x - v) * c x := by
  rw [← finsum_shift (fun x => b (x - v) * c x) v]
  simp only [add_sub_cancel_right]

/-- `Σ b (S c) = Σ (S b) c` for fields of finite support. -/
theorem nb_symm (b c : Field) (hb : (support b).Finite) (hc : (support c).Finite) :
    ∑ᶠ x, b x * nb c x = ∑ᶠ x, nb b x * c x := by
  have fb : ∀ v : ℤ × ℤ, (support fun x => b x * c (x + v)).Finite := fun v => finite_mul_left _ hb
  have fc : ∀ v : ℤ × ℤ, (support fun x => b (x + v) * c x).Finite := fun v => finite_mul_right _ hc
  have hneg : ∀ (f : Field) x, f (x - e₁) = f (x + -e₁) ∧ f (x - e₂) = f (x + -e₂) :=
    fun f x => ⟨by rw [sub_eq_add_neg], by rw [sub_eq_add_neg]⟩
  have l : ∀ x, b x * nb c x = ((b x * c (x + e₁) + b x * c (x + -e₁)) + b x * c (x + e₂)) +
      b x * c (x + -e₂) := fun x => by
    simp only [nb, (hneg c x).1, (hneg c x).2]; ring
  have r : ∀ x, nb b x * c x = ((b (x + e₁) * c x + b (x + -e₁) * c x) + b (x + e₂) * c x) +
      b (x + -e₂) * c x := fun x => by
    simp only [nb, (hneg b x).1, (hneg b x).2]; ring
  rw [finsum_congr l, finsum_congr r,
    finsum_add_distrib (finite_add (finite_add (fb _) (fb _)) (fb _)) (fb _),
    finsum_add_distrib (finite_add (fb _) (fb _)) (fb _), finsum_add_distrib (fb _) (fb _),
    finsum_add_distrib (finite_add (finite_add (fc _) (fc _)) (fc _)) (fc _),
    finsum_add_distrib (finite_add (fc _) (fc _)) (fc _), finsum_add_distrib (fc _) (fc _),
    finsum_mul_shift b c e₁, finsum_mul_shift b c (-e₁), finsum_mul_shift b c e₂,
    finsum_mul_shift b c (-e₂)]
  have s : ∀ v : ℤ × ℤ, ∑ᶠ x, b (x - -v) * c x = ∑ᶠ x, b (x + v) * c x :=
    fun v => finsum_congr fun x => by rw [sub_neg_eq_add]
  have t : ∀ v : ℤ × ℤ, ∑ᶠ x, b (x + -v) * c x = ∑ᶠ x, b (x - v) * c x :=
    fun v => finsum_congr fun x => by rw [← sub_eq_add_neg]
  rw [s e₁, s e₂, t e₁, t e₂]
  ring

/-! ## The energy identity -/

theorem finite_nb {b : Field} (hb : (support b).Finite) : (support (nb b)).Finite := by
  have hneg : ∀ x, b (x - e₁) = b (x + -e₁) ∧ b (x - e₂) = b (x + -e₂) :=
    fun x => ⟨by rw [sub_eq_add_neg], by rw [sub_eq_add_neg]⟩
  have : nb b = fun x => ((b (x + e₁) + b (x + -e₁)) + b (x + e₂)) + b (x + -e₂) := by
    funext x; simp only [nb, (hneg x).1, (hneg x).2]
  rw [this]
  exact finite_add (finite_add (finite_add (finite_shift hb _) (finite_shift hb _))
    (finite_shift hb _)) (finite_shift hb _)

/-- The energy of one step: `E_d (a, b) = d · E_d (b, c)`, for every `d`, when `b` and `c`
vanish outside `Ω` (and `a` does, being a step). -/
theorem energy_step (d : ℝ) (Ω : Finset (ℤ × ℤ)) (a b c : Field) (h : IsStep d Ω a b c)
    (hb : Vanish Ω b) (hc : Vanish Ω c) :
    energy d a b = d * energy d b c := by
  obtain ⟨ha, hs⟩ := h
  have fa := finite_of_vanish Ω ha
  have fb := finite_of_vanish Ω hb
  have fc := finite_of_vanish Ω hc
  -- Pointwise: a² - (d/2) a (S b) = d² (c² - (S b) c / 2), at every cell.
  have pt : ∀ x, a x ^ 2 - d / 2 * (a x * nb b x) = d ^ 2 * (c x ^ 2 - nb b x * c x / 2) := by
    intro x
    by_cases hx : x ∈ Ω
    · rw [hs x hx]; ring
    · rw [ha x hx, hc x hx]; ring
  have fsb := finite_sq fb
  have fsc := finite_sq fc
  have fnc := finite_mul_right (nb b) fc
  have fbn := finite_mul_left (nb c) fb
  have fh : (support fun x => nb b x * c x / 2).Finite :=
    fnc.subset fun x hx h => hx (by simp [h])
  have lhs : energy d a b = d ^ 2 * (norm2 c - ∑ᶠ x, nb b x * c x / 2) + d * norm2 b := by
    have e : ∀ x, density d a b x = d ^ 2 * (c x ^ 2 - nb b x * c x / 2) + d * b x ^ 2 := fun x => by
      rw [density, pt x]
    rw [energy, finsum_congr e,
      finsum_add_distrib (finite_const_mul (finite_sub fsc fh) _) (finite_const_mul fsb _),
      ← mul_finsum _ _ (finite_sub fsc fh), finsum_sub_distrib fsc fh, ← mul_finsum _ _ fsb]
    simp only [norm2]
  have rhs : energy d b c = norm2 b - d / 2 * ∑ᶠ x, b x * nb c x + d * norm2 c := by
    have fd : (support fun x => d / 2 * (b x * nb c x)).Finite := finite_const_mul fbn _
    rw [energy]
    simp only [density]
    rw [finsum_add_distrib (finite_sub fsb fd) (finite_const_mul fsc _),
      finsum_sub_distrib fsb fd, ← mul_finsum _ _ fbn, ← mul_finsum _ _ fsc, norm2, norm2]
  have half : ∑ᶠ x, nb b x * c x / 2 = 1 / 2 * ∑ᶠ x, nb b x * c x := by
    rw [mul_finsum _ _ fnc]
    exact finsum_congr fun x => by ring
  rw [lhs, rhs, half, nb_symm b c fb fc]
  ring

/-! ## A lower bound of the energy -/

/-- For `0 ≤ q ≤ 1` and `d = q²`: `(1 - q) Σ a² + q² (1 - q) Σ b² ≤ E_d (a, b)`, for fields of
finite support. -/
theorem energy_lower (q : ℝ) (hq : 0 ≤ q) (Ω : Finset (ℤ × ℤ)) (a b : Field)
    (ha : Vanish Ω a) (hb : Vanish Ω b) :
    (1 - q) * norm2 a + q ^ 2 * (1 - q) * norm2 b ≤ energy (q ^ 2) a b := by
  have fa := finite_of_vanish Ω ha
  have fb := finite_of_vanish Ω hb
  have fsa := finite_sq fa
  have fsb := finite_sq fb
  let nb2 (x : ℤ × ℤ) : ℝ := b (x + e₁) ^ 2 + b (x - e₁) ^ 2 + b (x + e₂) ^ 2 + b (x - e₂) ^ 2
  let low (x : ℤ × ℤ) : ℝ := (1 - q) * a x ^ 2 + q ^ 2 * b x ^ 2 - q ^ 3 / 4 * nb2 x
  have hlow : ∀ x, low x ≤ density (q ^ 2) a b x := by
    intro x
    simp only [low, nb2, density, nb]
    nlinarith [mul_nonneg hq (sq_nonneg (a x - q * b (x + e₁))),
      mul_nonneg hq (sq_nonneg (a x - q * b (x - e₁))),
      mul_nonneg hq (sq_nonneg (a x - q * b (x + e₂))),
      mul_nonneg hq (sq_nonneg (a x - q * b (x - e₂)))]
  have fnb2 : (support nb2).Finite := by
    have := finite_nb fsb
    simpa [nb] using this
  have hnb2 : ∑ᶠ x, nb2 x = 4 * norm2 b := by
    have e : nb2 = nb fun x => b x ^ 2 := rfl
    have hneg : ∀ x, b (x - e₁) ^ 2 = b (x + -e₁) ^ 2 ∧ b (x - e₂) ^ 2 = b (x + -e₂) ^ 2 :=
      fun x => ⟨by rw [sub_eq_add_neg], by rw [sub_eq_add_neg]⟩
    have : ∀ x, nb2 x = ((b (x + e₁) ^ 2 + b (x + -e₁) ^ 2) + b (x + e₂) ^ 2) + b (x + -e₂) ^ 2 :=
      fun x => by simp only [nb2, (hneg x).1, (hneg x).2]
    have fs : ∀ v : ℤ × ℤ, (support fun x => b (x + v) ^ 2).Finite := fun v => finite_shift fsb v
    rw [finsum_congr this, finsum_add_distrib (finite_add (finite_add (fs _) (fs _)) (fs _)) (fs _),
      finsum_add_distrib (finite_add (fs _) (fs _)) (fs _), finsum_add_distrib (fs _) (fs _),
      finsum_shift (fun x => b x ^ 2), finsum_shift (fun x => b x ^ 2),
      finsum_shift (fun x => b x ^ 2), finsum_shift (fun x => b x ^ 2), norm2]
    ring
  have flow : (support low).Finite :=
    finite_sub (finite_add (finite_const_mul fsa _) (finite_const_mul fsb _)) (finite_const_mul fnb2 _)
  have hsum : ∑ᶠ x, low x = (1 - q) * norm2 a + q ^ 2 * (1 - q) * norm2 b := by
    simp only [low]
    rw [finsum_sub_distrib (finite_add (finite_const_mul fsa _) (finite_const_mul fsb _))
        (finite_const_mul fnb2 _),
      finsum_add_distrib (finite_const_mul fsa _) (finite_const_mul fsb _),
      ← mul_finsum _ _ fsa, ← mul_finsum _ _ fsb, ← mul_finsum _ _ fnb2, hnb2, norm2, norm2]
    ring
  have fden : (support (density (q ^ 2) a b)).Finite := by
    have := finite_add (finite_sub fsa (finite_const_mul (finite_mul_left (nb b) fa) (q ^ 2 / 2)))
      (finite_const_mul fsb (q ^ 2))
    simpa [density] using this
  have : 0 ≤ ∑ᶠ x, (density (q ^ 2) a b x - low x) := finsum_nonneg fun x => sub_nonneg.mpr (hlow x)
  rw [finsum_sub_distrib fden flow, hsum] at this
  simp only [energy]
  linarith

/-- With `0 ≤ q ≤ 1`, the energy is nonnegative. -/
theorem energy_nonneg (q : ℝ) (hq : 0 ≤ q) (hq1 : q ≤ 1) (Ω : Finset (ℤ × ℤ)) (a b : Field)
    (ha : Vanish Ω a) (hb : Vanish Ω b) : 0 ≤ energy (q ^ 2) a b := by
  have h := energy_lower q hq Ω a b ha hb
  have h1 : 0 ≤ norm2 a := finsum_nonneg fun x => sq_nonneg _
  have h2 : 0 ≤ norm2 b := finsum_nonneg fun x => sq_nonneg _
  have h3 : 0 ≤ 1 - q := by linarith
  have : 0 ≤ (1 - q) * norm2 a + q ^ 2 * (1 - q) * norm2 b := by positivity
  linarith

/-! ## Many steps -/

/-- For a sequence of fields that vanish outside `Ω`, in which each field is the step from the
two before it with the damping factor `d = q²`, `0 ≤ q ≤ 1`: for every `k`, the energy is
`d^k` times the initial one, and `(1 - q) Σ u (k + 1)² ≤ d^k E_d (u 1, u 0)`. -/
theorem energy_decay (q : ℝ) (hq : 0 ≤ q) (hq1 : q ≤ 1) (Ω : Finset (ℤ × ℤ)) (u : ℕ → Field)
    (h0 : Vanish Ω (u 0)) (h1 : Vanish Ω (u 1))
    (hstep : ∀ k, IsStep (q ^ 2) Ω (u (k + 2)) (u (k + 1)) (u k)) (k : ℕ) :
    energy (q ^ 2) (u (k + 1)) (u k) = (q ^ 2) ^ k * energy (q ^ 2) (u 1) (u 0) ∧
      (1 - q) * norm2 (u (k + 1)) ≤ (q ^ 2) ^ k * energy (q ^ 2) (u 1) (u 0) := by
  have hv : ∀ k, Vanish Ω (u k) := by
    intro k
    match k with
    | 0 => exact h0
    | 1 => exact h1
    | k + 2 => exact (hstep k).1
  have geo : ∀ k, energy (q ^ 2) (u (k + 1)) (u k) = (q ^ 2) ^ k * energy (q ^ 2) (u 1) (u 0) := by
    intro k
    induction k with
    | zero => simp
    | succ k ih =>
      rw [energy_step (q ^ 2) Ω _ _ _ (hstep k) (hv (k + 1)) (hv k), ih, pow_succ]
      ring
  refine ⟨geo k, ?_⟩
  have hl := energy_lower q hq Ω _ _ (hv (k + 1)) (hv k)
  have hs : 0 ≤ norm2 (u k) := finsum_nonneg fun x => sq_nonneg _
  have h3 : 0 ≤ 1 - q := by linarith
  have h2 : 0 ≤ q ^ 2 * (1 - q) * norm2 (u k) := by positivity
  rw [← geo k]
  linarith

/-- The damping factor `d` itself, `0 ≤ d < 1`: `(1 - √d) Σ u (k + 1)² ≤ d^k E_d (u 1, u 0)`
with `1 - √d > 0`, so `Σ u (k + 1)²` decays at least like `d^k`. -/
theorem energy_decay_sqrt (d : ℝ) (hd : 0 ≤ d) (hd1 : d < 1) (Ω : Finset (ℤ × ℤ)) (u : ℕ → Field)
    (h0 : Vanish Ω (u 0)) (h1 : Vanish Ω (u 1))
    (hstep : ∀ k, IsStep d Ω (u (k + 2)) (u (k + 1)) (u k)) (k : ℕ) :
    0 < 1 - Real.sqrt d ∧
      (1 - Real.sqrt d) * norm2 (u (k + 1)) ≤ d ^ k * energy d (u 1) (u 0) := by
  have hq : Real.sqrt d ^ 2 = d := Real.sq_sqrt hd
  have hlt : Real.sqrt d < 1 := by
    rw [show (1 : ℝ) = Real.sqrt 1 by simp]
    exact Real.sqrt_lt_sqrt hd hd1
  refine ⟨by linarith, ?_⟩
  have := (energy_decay (Real.sqrt d) (Real.sqrt_nonneg d) hlt.le Ω u h0 h1 (by rw [hq]; exact hstep) k).2
  rwa [hq] at this

end WaterEnergy
