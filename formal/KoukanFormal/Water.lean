import KoukanFormal.Sum
/-!
One step of the water surface (`elias_step` in `crates/koukan-nature/src/water/grid.rs`), in exact arithmetic, with a
damping factor of its own in every cell: an energy that no step increases, and so a bound for the height that holds for ever.
-/
open Lean.Grind Std

namespace KoukanFormal

variable {α : Type} [Field α] [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α]

/-- The cells that a step writes, on a grid of `n` a side: all but the border. -/
def Inner (n i j : Nat) : Prop := (0 < i ∧ i + 1 < n) ∧ 0 < j ∧ j + 1 < n

/-- The four neighbours of a cell, added. -/
def around (b : Nat → Nat → α) (i j : Nat) : α := b (i - 1) j + b (i + 1) j + b i (j - 1) + b i (j + 1)

/-- `a` is the height after `b`, and `b` the height after `c`. The border is not written. -/
def IsStep (n : Nat) (keep a b c : Nat → Nat → α) : Prop :=
  ∀ i j, (Inner n i j → a i j = (around b i j * (1 / 2) - c i j) * keep i j) ∧ (¬ Inner n i j → a i j = c i j)

/-- The step, as something to calculate: the height after `b`, with `c` before it. -/
def next (n : Nat) (keep b c : Nat → Nat → α) (i j : Nat) : α :=
  if (0 < i ∧ i + 1 < n) ∧ 0 < j ∧ j + 1 < n then (around b i j * (1 / 2) - c i j) * keep i j else c i j

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem next_isStep (n : Nat) (keep b c : Nat → Nat → α) : IsStep n keep (next n keep b c) b c :=
  fun _ _ => ⟨fun h => ite_eq_left h, fun h => ite_eq_right h⟩

/-- There is no water on the border, outside the grid and where nothing is kept, such as at a wall. -/
def Dry (n : Nat) (keep a : Nat → Nat → α) : Prop := ∀ i j, ¬ Inner n i j ∨ keep i j = 0 → a i j = 0

/-- The sum over the grid. -/
def total (n : Nat) (f : Nat → Nat → α) : α := sum n fun j => sum n fun i => f i j

/-- The energy of two heights that follow each other. -/
def energy (n : Nat) (keep a b : Nat → Nat → α) : α :=
  total n fun i j => (1 / keep i j + 1) / 2 * (a i j * a i j + b i j * b i j) - a i j * (around b i j * (1 / 2))

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem total_add (n : Nat) (f g : Nat → Nat → α) : total n (fun i j => f i j + g i j) = total n f + total n g := by
  simp only [total, sum_add]

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem total_mul (n : Nat) (r : α) (f : Nat → Nat → α) : total n (fun i j => r * f i j) = r * total n f := by
  simp only [total, sum_mul]

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem total_congr {n : Nat} {f g : Nat → Nat → α} (h : ∀ i j, i < n → j < n → f i j = g i j) : total n f = total n g :=
  sum_congr fun j hj => sum_congr fun i hi => h i j hi hj

theorem total_le {n : Nat} {f g : Nat → Nat → α} (h : ∀ i j, i < n → j < n → f i j ≤ g i j) : total n f ≤ total n g :=
  sum_le fun j hj => sum_le fun i hi => h i j hi hj

theorem le_total {n : Nat} {f : Nat → Nat → α} (h : ∀ i j, i < n → j < n → 0 ≤ f i j) {i j : Nat} (hi : i < n) (hj : j < n) :
    f i j ≤ total n f := by
  have := (le_sum (fun j hj => (le_sum (fun i hi => h i j hi hj) hi).1) hj).2
  have := (le_sum (fun i hi => h i j hi hj) hi).2
  simp only [total]
  grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
/-- Rows and columns of `total`, for the two halves of `around` -/
theorem total_around (n : Nat) (a b : Nat → Nat → α) :
    total n (fun i j => a i j * around b i j) =
      (sum n fun j => sum n fun i => a i j * (b (i - 1) j + b (i + 1) j)) +
        sum n fun i => sum n fun j => a i j * (b i (j - 1) + b i (j + 1)) := by
  rw [← sum_swap n n fun i j => a i j * (b i (j - 1) + b i (j + 1)), ← sum_add]
  refine sum_congr fun j _ => ?_
  rw [← sum_add]
  refine sum_congr fun i _ => ?_
  simp only [around]
  grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
/-- The neighbours of one height times another are the same both ways. -/
theorem around_comm {n : Nat} {keep a b : Nat → Nat → α} (ha : Dry n keep a) (hb : Dry n keep b) :
    total n (fun i j => a i j * around b i j) = total n fun i j => b i j * around a i j := by
  have edge {f : Nat → Nat → α} (hf : Dry n keep f) (k : Nat) : f k n = 0 ∧ f n k = 0 :=
    ⟨hf k n (.inl fun h => by have := h.2; omega), hf n k (.inl fun h => by have := h.1; omega)⟩
  cases n with
  | zero => rfl
  | succ n =>
    rw [total_around, total_around]
    congr 1 <;> refine sum_congr fun k _ => ?_ <;> have := edge ha k <;> have := edge hb k
    · have := sum_neighbours n (fun i => a i k) fun i => b i k
      grind
    · have := sum_neighbours n (fun j => a k j) fun j => b k j
      grind

/-- The neighbours add at most the squares. -/
theorem around_le {n : Nat} {keep a b : Nat → Nat → α} (hb : Dry n keep b) :
    total n (fun i j => a i j * (around b i j * (1 / 2))) ≤ total n fun i j => a i j * a i j + b i j * b i j := by
  have edge (k : Nat) : b k n = 0 ∧ b n k = 0 :=
    ⟨hb k n (.inl fun h => by have := h.2; omega), hb n k (.inl fun h => by have := h.1; omega)⟩
  have half : total n (fun i j => a i j * (around b i j * (1 / 2))) = 1 / 2 * total n fun i j => a i j * around b i j := by
    rw [← total_mul]
    exact total_congr fun i j _ _ => by grind
  rw [half, total_around]
  cases n with
  | zero => simp only [total, sum]; grind
  | succ n =>
    have row (f g : Nat → α) (hg : g (n + 1) = 0) :
        sum (n + 1) (fun i => f i * (g (i - 1) + g (i + 1))) ≤ sum (n + 1) fun i => f i * f i + g i * g i := by
      have := sum_neighbours_le n f g
      have := square_nonneg (g n)
      rw [hg] at *
      grind
    have rows := sum_le (n := n + 1) fun j _ => row (fun i => a i j) (fun i => b i j) (edge j).2
    have columns := sum_le (n := n + 1) fun i _ => row (fun j => a i j) (fun j => b i j) (edge i).1
    rw [← sum_swap (n + 1) (n + 1) fun i j => a i j * a i j + b i j * b i j] at columns
    generalize sum (n + 1) (fun j => sum (n + 1) fun i => a i j * (b (i - 1) j + b (i + 1) j)) = x at *
    generalize sum (n + 1) (fun i => sum (n + 1) fun j => a i j * (b i (j - 1) + b i (j + 1))) = y at *
    simp only [total]
    generalize sum (n + 1) (fun j => sum (n + 1) fun i => a i j * a i j + b i j * b i j) = z at *
    grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
/-- **What a step takes from the energy**, exactly. -/
theorem energy_step {n : Nat} {keep a b c : Nat → Nat → α} (h : IsStep n keep a b c) (ha : Dry n keep a) (hb : Dry n keep b)
    (hc : Dry n keep c) :
    energy n keep a b + total n (fun i j => (1 / keep i j - 1) / 2 * ((a i j - c i j) * (a i j - c i j))) =
      energy n keep b c := by
  have swap : total n (fun i j => b i j * (around c i j * (1 / 2))) = total n fun i j => c i j * (around b i j * (1 / 2)) := by
    have half (f g : Nat → Nat → α) : total n (fun i j => f i j * (around g i j * (1 / 2))) =
        1 / 2 * total n fun i j => f i j * around g i j := by
      rw [← total_mul]
      exact total_congr fun i j _ _ => by grind
    rw [half, half, around_comm hb hc]
  have split (f g : Nat → Nat → α) : energy n keep f g =
      total n (fun i j => (1 / keep i j + 1) / 2 * (f i j * f i j + g i j * g i j)) +
        -1 * total n fun i j => f i j * (around g i j * (1 / 2)) := by
    rw [← total_mul, ← total_add]
    exact total_congr fun i j _ _ => by grind
  rw [split b c, swap, ← total_mul, ← total_add, energy, ← total_add]
  refine total_congr fun i j _ _ => ?_
  by_cases hk : ¬ Inner n i j ∨ keep i j = 0
  · rw [ha i j hk, hc i j hk]
    grind
  · have hi : Inner n i j := Classical.not_not.mp fun h => hk (.inl h)
    have hk : keep i j ≠ 0 := fun h => hk (.inr h)
    have : around b i j * (1 / 2) = a i j * (1 / keep i j) + c i j := by
      rw [(h i j).1 hi]
      grind
    grind

theorem weight_le {k : α} (h : 0 < k) : 2 - k ≤ 1 / k := by
  have hw : 0 < 1 / k := by
    have := Field.IsOrdered.inv_pos_iff.mpr h
    grind
  have := OrderedRing.mul_nonneg (by grind : 0 ≤ 1 / k) (square_nonneg (1 - k))
  have hz : k * (1 / k) = 1 := by grind
  generalize 1 / k = w at *
  have : w * ((1 - k) * (1 - k)) = w - 2 * (k * w) + k * (k * w) := by grind
  rw [hz] at this
  grind

/-- **The energy says how high the water is**, if no cell with water keeps more than `most`. -/
theorem energy_lower {n : Nat} {keep a b : Nat → Nat → α} {most : α}
    (hk : ∀ i j, keep i j ≠ 0 → 0 < keep i j ∧ keep i j ≤ most) (ha : Dry n keep a) (hb : Dry n keep b) :
    (1 - most) / 2 * total n (fun i j => a i j * a i j + b i j * b i j) ≤ energy n keep a b := by
  rw [energy, ← total_mul]
  have le : total n (fun i j => (1 - most) / 2 * (a i j * a i j + b i j * b i j) + a i j * (around b i j * (1 / 2))) ≤
      total n fun i j => (1 - most) / 2 * (a i j * a i j + b i j * b i j) + (a i j * a i j + b i j * b i j) := by
    have := around_le (a := a) hb
    rw [total_add, total_add]
    grind
  have cells : total n (fun i j => (1 - most) / 2 * (a i j * a i j + b i j * b i j) + (a i j * a i j + b i j * b i j)) ≤
      total n fun i j => (1 / keep i j + 1) / 2 * (a i j * a i j + b i j * b i j) := total_le fun i j _ _ => by
    by_cases h0 : keep i j = 0
    · rw [ha i j (.inr h0), hb i j (.inr h0)]
      grind
    · have weight := weight_le (hk i j h0).1
      have := OrderedRing.mul_le_mul_of_nonneg_right (by grind : (1 - most) / 2 + 1 ≤ (1 / keep i j + 1) / 2)
        (by have := square_nonneg (a i j); have := square_nonneg (b i j); grind : 0 ≤ a i j * a i j + b i j * b i j)
      grind
  have split : total n (fun i j => (1 / keep i j + 1) / 2 * (a i j * a i j + b i j * b i j) - a i j * (around b i j * (1 / 2))) =
      total n (fun i j => (1 / keep i j + 1) / 2 * (a i j * a i j + b i j * b i j)) +
        -1 * total n fun i j => a i j * (around b i j * (1 / 2)) := by
    rw [← total_mul, ← total_add]
    exact total_congr fun i j _ _ => by grind
  rw [split]
  rw [total_add] at le
  grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem IsStep.dry {n : Nat} {keep a b c : Nat → Nat → α} (h : IsStep n keep a b c) (hc : Dry n keep c) : Dry n keep a := by
  intro i j hk
  by_cases hi : Inner n i j
  · rw [(h i j).1 hi, hk.resolve_left fun h => h hi]
    grind
  · rw [(h i j).2 hi, hc i j (.inl hi)]

/-- `a` is the height after a drop on `b`: it moves nothing where nothing is kept (`GridWater::poke`). -/
def IsDrop (keep a b : Nat → Nat → α) : Prop := ∀ i j, keep i j = 0 → a i j = b i j

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
/-- **No drop puts water on the border**, wherever it falls, if nothing is kept there. -/
theorem IsDrop.dry {n : Nat} {keep a b : Nat → Nat → α} (border : ∀ i j, ¬ Inner n i j → keep i j = 0)
    (h : IsDrop keep a b) (hb : Dry n keep b) : Dry n keep a :=
  fun i j hk => (h i j (hk.elim (border i j) id)).trans (hb i j hk)

/-- **Left alone, the water stays below a height that its first two states set, for ever**, however the damping
differs from cell to cell. -/
theorem bounded {n : Nat} {keep : Nat → Nat → α} {most : α} {u : Nat → Nat → Nat → α} (h1 : most ≤ 1)
    (hk : ∀ i j, keep i j ≠ 0 → 0 < keep i j ∧ keep i j ≤ most) (h0 : Dry n keep (u 0)) (hu : Dry n keep (u 1))
    (step : ∀ t, IsStep n keep (u (t + 2)) (u (t + 1)) (u t)) (t : Nat) {i j : Nat} (hi : i < n) (hj : j < n) :
    (1 - most) / 2 * (u t i j * u t i j) ≤ energy n keep (u 1) (u 0) := by
  have dry (t : Nat) : Dry n keep (u t) ∧ Dry n keep (u (t + 1)) := by
    induction t with
    | zero => exact ⟨h0, hu⟩
    | succ t ih => exact ⟨ih.2, (step t).dry ih.1⟩
  have falls (t : Nat) : energy n keep (u (t + 1)) (u t) ≤ energy n keep (u 1) (u 0) := by
    induction t with
    | zero => grind
    | succ t ih =>
      have := energy_step (step t) (dry (t + 1)).2 (dry t).2 (dry t).1
      have lost : total n (fun _ _ => (0 : α)) ≤ total n fun i j =>
          (1 / keep i j - 1) / 2 * ((u (t + 2) i j - u t i j) * (u (t + 2) i j - u t i j)) := total_le fun i j _ _ => by
        by_cases hz : keep i j = 0
        · rw [(dry (t + 1)).2 i j (.inr hz), (dry t).1 i j (.inr hz)]
          grind
        · have weight := weight_le (hk i j hz).1
          exact OrderedRing.mul_nonneg (by have := (hk i j hz).2; grind) (square_nonneg _)
      have zero : total n (fun _ _ => (0 : α)) = 0 := by
        have := total_mul n (0 : α) fun _ _ => 0
        grind
      grind
  have low := energy_lower hk (dry t).2 (dry t).1
  have cell := le_total (n := n) (f := fun i j => u (t + 1) i j * u (t + 1) i j + u t i j * u t i j) (fun i j _ _ => by
    have := square_nonneg (u (t + 1) i j)
    have := square_nonneg (u t i j)
    grind) hi hj
  have := OrderedRing.mul_le_mul_of_nonneg_left cell (by grind : 0 ≤ (1 - most) / 2)
  have := OrderedRing.mul_nonneg (by grind : 0 ≤ (1 - most) / 2) (square_nonneg (u (t + 1) i j))
  have := falls t
  grind

end KoukanFormal
