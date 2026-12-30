/-!
Sums over the cells of a square grid, and the two facts about neighbours that the water needs.
-/
open Lean.Grind Std

namespace KoukanFormal

variable {α : Type} [Field α] [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α]

/-- `f 0 + … + f (n - 1)` -/
def sum : Nat → (Nat → α) → α
  | 0, _ => 0
  | n + 1, f => sum n f + f n

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem sum_succ (n : Nat) (f : Nat → α) : sum (n + 1) f = sum n f + f n := rfl

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem sum_add (n : Nat) (f g : Nat → α) : sum n (fun i => f i + g i) = sum n f + sum n g := by
  induction n with
  | zero => simp only [sum]; grind
  | succ n ih => simp only [sum]; grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem sum_mul (n : Nat) (r : α) (f : Nat → α) : sum n (fun i => r * f i) = r * sum n f := by
  induction n with
  | zero => simp only [sum]; grind
  | succ n ih => simp only [sum]; grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
theorem sum_congr {n : Nat} {f g : Nat → α} (h : ∀ i, i < n → f i = g i) : sum n f = sum n g := by
  induction n with
  | zero => rfl
  | succ n ih => simp only [sum]; rw [ih fun i hi => h i (by omega), h n (by omega)]

theorem sum_le {n : Nat} {f g : Nat → α} (h : ∀ i, i < n → f i ≤ g i) : sum n f ≤ sum n g := by
  induction n with
  | zero => simp only [sum]; grind
  | succ n ih =>
    simp only [sum]
    have := ih fun i hi => h i (by omega)
    have := h n (by omega)
    grind

theorem le_sum {n : Nat} {f : Nat → α} (h : ∀ i, i < n → 0 ≤ f i) {k : Nat} (hk : k < n) : 0 ≤ sum n f ∧ f k ≤ sum n f := by
  induction n with
  | zero => omega
  | succ n ih =>
    simp only [sum]
    have hn := h n (by omega)
    by_cases hkn : k < n
    · have := ih (fun i hi => h i (by omega)) hkn
      grind
    · have hk : k = n := by omega
      subst hk
      have : (0 : α) ≤ sum k f := by
        have := sum_le (n := k) (f := fun _ => 0) (g := f) fun i hi => h i (by omega)
        have h0 : sum k (fun _ => (0 : α)) = 0 := by
          have := sum_mul k (0 : α) fun _ => 0
          grind
        grind
      grind

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
/-- The order of rows and columns does not matter. -/
theorem sum_swap (n m : Nat) (f : Nat → Nat → α) : sum n (fun j => sum m fun i => f i j) = sum m fun i => sum n fun j => f i j := by
  induction n with
  | zero =>
    simp only [sum]
    have := sum_mul m (0 : α) fun _ => 0
    grind
  | succ n ih => simp only [sum]; rw [ih, ← sum_add]

omit [LE α] [LT α] [LawfulOrderLT α] [IsLinearOrder α] [OrderedRing α] in
/-- In a row, the neighbours of one times the other are the same both ways, but for the end of the row. -/
theorem sum_neighbours (n : Nat) (f g : Nat → α) :
    sum (n + 1) (fun i => f i * (g (i - 1) + g (i + 1))) =
      sum (n + 1) (fun i => g i * (f (i - 1) + f (i + 1))) + f n * g (n + 1) - f (n + 1) * g n := by
  induction n with
  | zero => simp only [sum]; grind
  | succ n ih =>
    rw [sum_succ (n + 1), sum_succ (n + 1), ih]
    simp only [Nat.add_sub_cancel]
    grind

theorem square_nonneg (x : α) : 0 ≤ x * x := by
  rcases (by grind : 0 ≤ x ∨ 0 ≤ -x) with h | h
  · exact OrderedRing.mul_nonneg h h
  · have := OrderedRing.mul_nonneg h h
    grind

/-- In a row, the neighbours add at most the squares, but for the end of the row. -/
theorem sum_neighbours_le (n : Nat) (f g : Nat → α) :
    2 * sum (n + 1) (fun i => f i * (g (i - 1) + g (i + 1))) ≤
      2 * sum (n + 1) (fun i => f i * f i + g i * g i) + g (n + 1) * g (n + 1) - g n * g n := by
  have square (x y : α) : 2 * (x * y) ≤ x * x + y * y := by
    have := square_nonneg (x - y)
    grind
  induction n with
  | zero =>
    simp only [sum]
    have := square (f 0) (g 0)
    have := square (f 0) (g (0 + 1))
    grind
  | succ n ih =>
    rw [sum_succ (n + 1), sum_succ (n + 1)]
    simp only [Nat.add_sub_cancel]
    have := square (f (n + 1)) (g n)
    have := square (f (n + 1)) (g (n + 1 + 1))
    grind

end KoukanFormal
