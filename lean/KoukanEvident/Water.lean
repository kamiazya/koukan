import Evidentc.Ir.F32IndexedLower

/-!
# One step of koukan-nature's water surface grid

koukan-nature's water surface (`water::grid`, `GridWater`) keeps the heights of an `n × n`
grid of `f32` cells (`n = 128` by default) in two arrays, `now` and `before`, and a third
array `keep` of per-cell factors (the damping `DAMP = 0.97` inside the bowl, `0` outside,
`0.97 · 0.6` under a leaf). One step on the device (`GridWater::tick`, Hugo Elias's "2D
Water": Courant number squared `C² = 1/2` (`ELIAS`), the cross stencil, the damping applied to
the whole new height) is, for every interior cell `k = j * n + i` (`1 ≤ i, j ≤ n - 2`),

```
let around = now[k - 1] + now[k + 1] + now[k - n] + now[k + n];
before[k] = (around * 0.5 - before[k]) * keep[k];
```

followed by `swap(now, before)`. The border cells (the first and last row and column) are not
written, so both arrays keep their border values; the swap exchanges them.

`program n` is this loop as an `f32` indexed program of the IR
(`Evidentc.Ir.F32IndexedProgram`) over three arrays: `now` (read only), `before` (replaced by
the next field) and `keep` (read only). The `f32` expression is the original's, operation for
operation and in the same order: `(((((w + e) + no) + s) * 0.5) - p) * kp`, each operation
rounded once (Rust's `+` is left-associative). The swap is the caller's, as in the original.
The neighbours `k - 1` and `k - n` are the wrapping sums `k + (2^32 - 1)` and `k + (2^32 - n)`,
which the check of the IR proves in range from the interval of `k`.

`program_runWith` proves that the program leaves `now` and `keep` unchanged and `next` (the
reference: the formula at every interior cell, the old value of `before` at every border cell)
in `before`, for every side `3 ≤ n ≤ 2048` (`MAX_REFERENCE_N`), every binary32 interface and all
arrays of `n²` values. The proof is the one of takakazu's `experiments/wave-grid`
(`WaveGrid.program_runWith`), with a third array and the original's formula.

This module depends on Lean core and evidentc only (no mathlib). The stability of the exact
real-number step is proven in the separate package `energy/` (mathlib).
-/

namespace KoukanEvident.Water

open Evidentc

/-- The largest side for which the proofs hold: koukan-nature's `MAX_REFERENCE_N`. -/
def maxSide : Nat := 2048

/-- The side of the generated function: koukan-nature's `N`. -/
def side : Nat := 128

/-- The side is in the model: there is an interior cell, and the indices stay below `2^32`. -/
def valid (n : Nat) : Bool := decide (3 ≤ n) && decide (n ≤ maxSide)

/-- The value of the next height at a cell, from its four neighbours `w`, `e`, `no`, `s` in
`now`, its height `p` in `before` and its factor `kp` in `keep`:
`(((((w + e) + no) + s) * 0.5) - p) * kp`. -/
def cellExpr (w e no s p kp : Ir.FExpr) : Ir.FExpr :=
  .mul (.sub (.mul (.add (.add (.add w e) no) s) (.lit 5 1)) p) kp

/-- `a + k` as a `u32` expression. -/
def plus (a : Ir.Expr) (k : Nat) : Ir.Expr := .add a (.lit (BitVec.ofNat 32 k))

/-- The interior cell `k = (j + 1) * n + (i + 1)`. -/
def cellIndex (n : Nat) : Ir.Expr :=
  .add (.mul (plus (.var "j") 1) (.lit (BitVec.ofNat 32 n))) (plus (.var "i") 1)

def nowArray : Nat := 0
def beforeArray : Nat := 1
def keepArray : Nat := 2

/-- The body of the inner loop: one interior cell, read in the original's order. -/
def cellBody (n : Nat) : List Ir.FIStmt :=
  let k := cellIndex n
  [.load "west" nowArray (plus k (2 ^ 32 - 1)),
   .load "east" nowArray (plus k 1),
   .load "north" nowArray (plus k (2 ^ 32 - n)),
   .load "south" nowArray (plus k n),
   .load "old" beforeArray k,
   .load "factor" keepArray k,
   .store beforeArray k (cellExpr (.var "west") (.var "east") (.var "north") (.var "south")
     (.var "old") (.var "factor"))]

/-- The step as an `f32` indexed program over `now` (read only), `before` (replaced by the
next field) and `keep` (read only). -/
def program (n : Nat) : Ir.F32IndexedProgram where
  len := n * n
  arrays := [("now", false), ("before", true), ("keep", false)]
  body := [.loop "j" (n - 2) [.loop "i" (n - 2) (cellBody n)]]

/-! ## The reference -/

section

variable {F : Type} (ops : Binary32Ops F)

/-- The value of `cellExpr` over `ops`. -/
def cellValue (w e no s p kp : F) : F :=
  ops.mul (ops.sub (ops.mul (ops.add (ops.add (ops.add w e) no) s) (ops.ofDecimal 5 1)) p) kp

/-- Cell `k` of an `n × n` grid is an interior cell. -/
def Interior (n k : Nat) : Prop := 1 ≤ k / n ∧ k / n + 2 ≤ n ∧ 1 ≤ k % n ∧ k % n + 2 ≤ n

instance (n k : Nat) : Decidable (Interior n k) := by unfold Interior; infer_instance

/-- The default value of `getD`, never read in range. -/
def zero : F := ops.ofDecimal 0 0

/-- The next height at cell `k`, an interior cell. -/
def cellNext (n : Nat) (now before keep : List F) (k : Nat) : F :=
  cellValue ops (now.getD (k - 1) (zero ops)) (now.getD (k + 1) (zero ops))
    (now.getD (k - n) (zero ops)) (now.getD (k + n) (zero ops)) (before.getD k (zero ops))
    (keep.getD k (zero ops))

/-- The reference: `before` with every interior cell replaced by the step. -/
def next (n : Nat) (now before keep : List F) : List F :=
  (List.range (n * n)).map fun k =>
    if Interior n k then cellNext ops n now before keep k else before.getD k (zero ops)

/-- The cells that the loops have done before iteration `(j, i)`. -/
def Done (n j i k : Nat) : Prop := k / n - 1 < j ∨ (k / n - 1 = j ∧ k % n - 1 < i)

instance (n j i k : Nat) : Decidable (Done n j i k) := by unfold Done; infer_instance

/-- `before` after the iterations before `(j, i)`. -/
def mid (n : Nat) (now before keep : List F) (j i : Nat) : List F :=
  (List.range (n * n)).map fun k =>
    if Interior n k ∧ Done n j i k then cellNext ops n now before keep k else before.getD k (zero ops)

end

/-! ## Arithmetic of the indices -/

theorem toNat_ofNat_lt {k : Nat} (h : k < 2 ^ 32) : (BitVec.ofNat 32 k).toNat = k := by
  rw [BitVec.toNat_ofNat, Nat.mod_eq_of_lt h]

theorem cellIndex_eval (n : Nat) (hn : valid n = true) (j i : Nat) (hj : j + 2 < n)
    (hi : i + 2 < n) (env : Ir.Env) (hJ : env.lookup "j" = some (false, BitVec.ofNat 32 j))
    (hI : env.lookup "i" = some (false, BitVec.ofNat 32 i)) (d : Nat) (hd : d < 2 ^ 32) :
    ∃ x, (plus (cellIndex n) d).eval env = some x ∧
      x.toNat = ((j + 1) * n + (i + 1) + d) % 2 ^ 32 := by
  simp only [valid, Bool.and_eq_true, decide_eq_true_eq] at hn
  simp only [maxSide] at hn
  refine ⟨_, by simp [plus, cellIndex, Ir.Expr.eval, hJ, hI]; rfl, ?_⟩
  have hk : (j + 1) * n + (i + 1) < 2 ^ 32 := by
    have : (j + 1) * n ≤ 2048 * 2048 := Nat.mul_le_mul (by omega) hn.2
    omega
  have hmul : (j + 1) * n < 2 ^ 32 := by omega
  simp only [BitVec.toNat_add, BitVec.toNat_mul, toNat_ofNat_lt (show j < 2 ^ 32 by omega),
    toNat_ofNat_lt (show i < 2 ^ 32 by omega), toNat_ofNat_lt (show (1 : Nat) < 2 ^ 32 by omega),
    toNat_ofNat_lt (show n < 2 ^ 32 by omega), toNat_ofNat_lt hd, BitVec.toNat_ofNat]
  rw [Nat.mod_eq_of_lt (a := j + 1) (by omega), Nat.mod_eq_of_lt hmul,
    Nat.mod_eq_of_lt (a := i + 1) (by omega), Nat.mod_eq_of_lt hk]

theorem wrap_sub {k d : Nat} (hd : 1 ≤ d) (hdk : d ≤ k) (hk : k < 2 ^ 32) :
    (k + (2 ^ 32 - d)) % 2 ^ 32 = k - d := by
  rw [Ir.mod_two_pow_32_of_wrap (by omega) (by omega)]
  omega

theorem div_mod_cell {n j i : Nat} (hi : i + 1 < n) :
    ((j + 1) * n + (i + 1)) / n = j + 1 ∧ ((j + 1) * n + (i + 1)) % n = i + 1 := by
  have hn : 0 < n := by omega
  rw [Nat.add_comm, Nat.add_mul_div_right _ _ hn, Nat.add_mul_mod_self_right,
    Nat.div_eq_of_lt hi, Nat.mod_eq_of_lt hi]
  omega

theorem eq_of_div_mod {n k k' : Nat} (h1 : k / n = k' / n) (h2 : k % n = k' % n) : k = k' := by
  rw [← Nat.div_add_mod k n, ← Nat.div_add_mod k' n, h1, h2]

/-! ## One iteration -/

section

variable {F : Type} (ops : Binary32Ops F)

theorem exec_load (o : OobOf F) (st : Ir.FState F) (nm : String) (a : Nat) (e : Ir.Expr) (x : BitVec 32)
    (arr : List F) (v : F) (he : e.eval st.1 = some x) (ha : st.2.2[a]? = some arr)
    (hl : o.load arr x = some v) :
    (Ir.FIStmt.load nm a e).exec ops o st = some (st.1, (nm, v) :: st.2.1, st.2.2) := by
  simp only [Ir.FIStmt.exec, Option.bind_eq_bind, he, ha, hl, Option.bind_some]
  rfl

theorem exec_store (o : OobOf F) (st : Ir.FState F) (a : Nat) (e : Ir.Expr) (val : Ir.FExpr)
    (x : BitVec 32) (v : F) (arr arr' : List F) (he : e.eval st.1 = some x)
    (hv : val.evalWith ops st.1 st.2.1 = some v) (ha : st.2.2[a]? = some arr)
    (hs : o.store arr x v = some arr') :
    (Ir.FIStmt.store a e val).exec ops o st = some (st.1, st.2.1, st.2.2.set a arr') := by
  simp only [Ir.FIStmt.exec, Option.bind_eq_bind, he, hv, ha, hs, Option.bind_some]
  rfl

theorem execFIStmts_cons (o : OobOf F) (st st' : Ir.FState F) (s : Ir.FIStmt) (ss : List Ir.FIStmt)
    (h : s.exec ops o st = some st') : Ir.execFIStmts ops o st (s :: ss) = Ir.execFIStmts ops o st' ss := by
  simp only [Ir.execFIStmts, Option.bind_eq_bind, h, Option.bind_some]

theorem length_mid (n : Nat) (now before keep : List F) (j i : Nat) :
    (mid ops n now before keep j i).length = n * n := by simp [mid]

theorem load_getD (a : List F) (x : BitVec 32) (m : Nat) (hx : x.toNat = m) (hm : m < a.length) :
    OobOf.trap.load a x = some (a.getD m (zero ops)) := by
  subst hx
  rw [OobOf.load_eq _ hm, List.getD_eq_getElem?_getD, List.getElem?_eq_getElem hm]
  rfl

theorem cellExpr_eval (env : Ir.Env) (fenv : List (String × F)) (w e no s p kp : F)
    (hw : fenv.lookup "west" = some w) (he : fenv.lookup "east" = some e)
    (hno : fenv.lookup "north" = some no) (hs : fenv.lookup "south" = some s)
    (hp : fenv.lookup "old" = some p) (hk : fenv.lookup "factor" = some kp) :
    (cellExpr (.var "west") (.var "east") (.var "north") (.var "south") (.var "old")
      (.var "factor")).evalWith ops env fenv = some (cellValue ops w e no s p kp) := by
  simp [cellExpr, cellValue, Ir.FExpr.evalWith, hw, he, hno, hs, hp, hk]

theorem set_mid (n : Nat) (now before keep : List F) (j i : Nat) (hi : i + 2 < n) (hj : j + 2 < n) :
    (mid ops n now before keep j i).set ((j + 1) * n + (i + 1))
      (cellNext ops n now before keep ((j + 1) * n + (i + 1))) = mid ops n now before keep j (i + 1) := by
  obtain ⟨hdiv, hmod⟩ := div_mod_cell (n := n) (j := j) (i := i) (by omega)
  apply List.ext_getElem (by simp [mid])
  intro k h1 h2
  simp only [mid, List.getElem_set, List.getElem_map, List.getElem_range]
  by_cases hk : (j + 1) * n + (i + 1) = k
  · subst hk
    rw [if_pos rfl, if_pos ⟨by unfold Interior; omega, by unfold Done; omega⟩]
  · rw [if_neg hk]
    have : (Interior n k ∧ Done n j i k) ↔ (Interior n k ∧ Done n j (i + 1) k) := by
      unfold Done
      constructor
      · rintro ⟨h, h'⟩; exact ⟨h, by omega⟩
      · rintro ⟨h, h' | ⟨h', h''⟩⟩
        · exact ⟨h, Or.inl h'⟩
        · refine ⟨h, Or.inr ⟨h', ?_⟩⟩
          rcases Nat.lt_or_ge (k % n - 1) i with hlt | hge
          · exact hlt
          · exfalso
            unfold Interior at h
            exact hk (eq_of_div_mod (n := n) (by omega) (by omega))
    by_cases hc : Interior n k ∧ Done n j i k
    · rw [if_pos hc, if_pos (this.mp hc)]
    · rw [if_neg hc, if_neg (fun h => hc (this.mpr h))]

/-- One iteration of the inner loop does the cell `(j + 1) * n + (i + 1)`. -/
theorem iter (n : Nat) (hn : valid n = true) (now before keep : List F) (hc : now.length = n * n)
    (hkl : keep.length = n * n) (j i : Nat) (hj : j + 2 < n) (hi : i + 2 < n) :
    Ir.fLoopIter ops OobOf.trap "i" (cellBody n) i
      ([("j", false, BitVec.ofNat 32 j)], [], [now, mid ops n now before keep j i, keep]) =
      some ([("j", false, BitVec.ofNat 32 j)], [], [now, mid ops n now before keep j (i + 1), keep]) := by
  have hv := hn
  simp only [valid, Bool.and_eq_true, decide_eq_true_eq] at hv
  simp only [maxSide] at hv
  have hJ : Ir.Env.lookup [("i", false, BitVec.ofNat 32 i), ("j", false, BitVec.ofNat 32 j)] "j" =
      some (false, BitVec.ofNat 32 j) := by simp [Ir.Env.lookup]
  have hI : Ir.Env.lookup [("i", false, BitVec.ofNat 32 i), ("j", false, BitVec.ofNat 32 j)] "i" =
      some (false, BitVec.ofNat 32 i) := by simp [Ir.Env.lookup]
  obtain ⟨hdiv, hmod⟩ := div_mod_cell (n := n) (j := j) (i := i) (by omega)
  obtain ⟨k, hk⟩ : ∃ k, (j + 1) * n + (i + 1) = k := ⟨_, rfl⟩
  rw [hk] at hdiv hmod
  have hk' : k = j * n + n + (i + 1) := by rw [← hk, Nat.succ_mul]
  have hkN : k + n < n * n := by
    have h1 : (j + 2) * n ≤ (n - 1) * n := Nat.mul_le_mul_right _ (by omega)
    have h2 : (n - 1) * n = n * n - n := by rw [Nat.sub_mul, Nat.one_mul]
    have h3 : n ≤ n * n := Nat.le_mul_of_pos_left _ (by omega)
    rw [Nat.add_mul, h2] at h1
    omega
  have hkn : n + 1 ≤ k := by omega
  have hk32 : k + n < 2 ^ 32 := by
    have : n * n ≤ 2048 * 2048 := Nat.mul_le_mul hv.2 hv.2
    omega
  obtain ⟨x0, e0, t0⟩ := cellIndex_eval n hn j i (by omega) (by omega) _ hJ hI 0 (by omega)
  obtain ⟨x1, e1, t1⟩ := cellIndex_eval n hn j i (by omega) (by omega) _ hJ hI (2 ^ 32 - 1) (by omega)
  obtain ⟨x2, e2, t2⟩ := cellIndex_eval n hn j i (by omega) (by omega) _ hJ hI 1 (by omega)
  obtain ⟨x3, e3, t3⟩ := cellIndex_eval n hn j i (by omega) (by omega) _ hJ hI (2 ^ 32 - n) (by omega)
  obtain ⟨x4, e4, t4⟩ := cellIndex_eval n hn j i (by omega) (by omega) _ hJ hI n (by omega)
  rw [hk] at t0 t1 t2 t3 t4
  have e0' : (cellIndex n).eval [("i", false, BitVec.ofNat 32 i), ("j", false, BitVec.ofNat 32 j)] =
      some x0 := by simpa [plus, Ir.Expr.eval] using e0
  have t0' : x0.toNat = k := by rw [t0, Nat.add_zero, Nat.mod_eq_of_lt (by omega)]
  have t1' : x1.toNat = k - 1 := by rw [t1, wrap_sub (by omega) (by omega) (by omega)]
  have t2' : x2.toNat = k + 1 := by rw [t2, Nat.mod_eq_of_lt (by omega)]
  have t3' : x3.toNat = k - n := by rw [t3, wrap_sub (by omega) (by omega) (by omega)]
  have t4' : x4.toNat = k + n := by rw [t4, Nat.mod_eq_of_lt (by omega)]
  have hmlen := length_mid ops n now before keep j i
  have hold : (mid ops n now before keep j i).getD k (zero ops) = before.getD k (zero ops) := by
    rw [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem (by rw [hmlen]; omega)]
    simp only [mid, List.getElem_map, List.getElem_range, Option.getD_some]
    rw [if_neg (by unfold Done; omega)]
  have hstore : OobOf.trap.store (mid ops n now before keep j i) x0 (cellNext ops n now before keep k) =
      some (mid ops n now before keep j (i + 1)) := by
    rw [OobOf.store_eq _ (by rw [t0', hmlen]; omega), t0', ← hk]
    exact congrArg some (set_mid ops n now before keep j i hi hj)
  have hval := cellExpr_eval ops [("i", false, BitVec.ofNat 32 i), ("j", false, BitVec.ofNat 32 j)]
    [("factor", keep.getD k (zero ops)), ("old", (mid ops n now before keep j i).getD k (zero ops)),
      ("south", now.getD (k + n) (zero ops)), ("north", now.getD (k - n) (zero ops)),
      ("east", now.getD (k + 1) (zero ops)), ("west", now.getD (k - 1) (zero ops))]
    (now.getD (k - 1) (zero ops)) (now.getD (k + 1) (zero ops)) (now.getD (k - n) (zero ops))
    (now.getD (k + n) (zero ops)) (before.getD k (zero ops)) (keep.getD k (zero ops))
    (by simp [List.lookup]) (by simp [List.lookup]) (by simp [List.lookup]) (by simp [List.lookup])
    (by rw [← hold]; simp [List.lookup]) (by simp [List.lookup])
  have l1 := load_getD ops now x1 _ t1' (by omega)
  have l2 := load_getD ops now x2 _ t2' (by omega)
  have l3 := load_getD ops now x3 _ t3' (by omega)
  have l4 := load_getD ops now x4 _ t4' (by omega)
  have l5 := load_getD ops (mid ops n now before keep j i) x0 k t0' (by omega)
  have l6 := load_getD ops keep x0 k t0' (by omega)
  have pn : ∀ (env : Ir.Env) (fenv : List (String × F)),
      ((env, fenv, [now, mid ops n now before keep j i, keep]) : Ir.FState F).2.2[nowArray]? = some now :=
    fun _ _ => rfl
  have pb : ∀ (env : Ir.Env) (fenv : List (String × F)),
      ((env, fenv, [now, mid ops n now before keep j i, keep]) : Ir.FState F).2.2[beforeArray]? =
        some (mid ops n now before keep j i) := fun _ _ => rfl
  have pk : ∀ (env : Ir.Env) (fenv : List (String × F)),
      ((env, fenv, [now, mid ops n now before keep j i, keep]) : Ir.FState F).2.2[keepArray]? = some keep :=
    fun _ _ => rfl
  unfold Ir.fLoopIter cellBody
  rw [execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ x1 _ _ e1 (pn _ _) l1),
    execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ x2 _ _ e2 (pn _ _) l2),
    execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ x3 _ _ e3 (pn _ _) l3),
    execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ x4 _ _ e4 (pn _ _) l4),
    execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ x0 _ _ e0' (pb _ _) l5),
    execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ x0 _ _ e0' (pk _ _) l6),
    execFIStmts_cons ops _ _ _ _ _ (exec_store ops _ _ _ _ _ x0 _ _ _ e0' hval (pb _ _) hstore)]
  rfl

theorem inner_loop (n : Nat) (hn : valid n = true) (now before keep : List F) (hc : now.length = n * n)
    (hkl : keep.length = n * n) (j : Nat) (hj : j + 2 < n) :
    ∀ m, m + 2 ≤ n → forRange (Ir.fLoopIter ops OobOf.trap "i" (cellBody n)) m
      ([("j", false, BitVec.ofNat 32 j)], [], [now, mid ops n now before keep j 0, keep]) =
      some ([("j", false, BitVec.ofNat 32 j)], [], [now, mid ops n now before keep j m, keep])
  | 0, _ => rfl
  | m + 1, hm => by
    rw [forRange_succ, inner_loop n hn now before keep hc hkl j hj m (by omega), Option.bind_some,
      iter ops n hn now before keep hc hkl j m hj (by omega)]

theorem mid_row (n : Nat) (now before keep : List F) (j : Nat) :
    mid ops n now before keep j (n - 2) = mid ops n now before keep (j + 1) 0 := by
  unfold mid
  apply List.map_congr_left
  intro k _
  have : (Interior n k ∧ Done n j (n - 2) k) ↔ (Interior n k ∧ Done n (j + 1) 0 k) := by
    unfold Interior Done
    omega
  by_cases h : Interior n k ∧ Done n j (n - 2) k
  · rw [if_pos h, if_pos (this.mp h)]
  · rw [if_neg h, if_neg (fun h' => h (this.mpr h'))]

theorem outer_iter (n : Nat) (hn : valid n = true) (now before keep : List F) (hc : now.length = n * n)
    (hkl : keep.length = n * n) (j : Nat) (hj : j + 2 < n) :
    Ir.fLoopIter ops OobOf.trap "j" [.loop "i" (n - 2) (cellBody n)] j
      ([], [], [now, mid ops n now before keep j 0, keep]) =
      some ([], [], [now, mid ops n now before keep (j + 1) 0, keep]) := by
  unfold Ir.fLoopIter
  rw [execFIStmts_cons ops _ _ _ _ _ ((Ir.FIStmt.exec_loop ops _ _ _ _ _).trans
    (inner_loop ops n hn now before keep hc hkl j hj (n - 2) (by omega)))]
  simp only [Ir.execFIStmts, Option.map_some, mid_row]

theorem outer_loop (n : Nat) (hn : valid n = true) (now before keep : List F) (hc : now.length = n * n)
    (hkl : keep.length = n * n) :
    ∀ m, m + 2 ≤ n → forRange (Ir.fLoopIter ops OobOf.trap "j" [.loop "i" (n - 2) (cellBody n)]) m
      ([], [], [now, mid ops n now before keep 0 0, keep]) =
      some ([], [], [now, mid ops n now before keep m 0, keep])
  | 0, _ => rfl
  | m + 1, hm => by
    rw [forRange_succ, outer_loop n hn now before keep hc hkl m (by omega), Option.bind_some,
      outer_iter ops n hn now before keep hc hkl m (by omega)]

theorem mid_start (n : Nat) (now before keep : List F) (hb : before.length = n * n) :
    mid ops n now before keep 0 0 = before := by
  apply List.ext_getElem (by simp [mid, hb])
  intro k h1 h2
  simp only [mid, List.getElem_map, List.getElem_range]
  rw [if_neg (by unfold Done; omega), List.getD_eq_getElem?_getD, List.getElem?_eq_getElem h2,
    Option.getD_some]

theorem mid_end (n : Nat) (now before keep : List F) :
    mid ops n now before keep (n - 2) 0 = next ops n now before keep := by
  unfold mid next
  apply List.map_congr_left
  intro k _
  have : (Interior n k ∧ Done n (n - 2) 0 k) ↔ Interior n k := by
    unfold Interior Done
    omega
  by_cases h : Interior n k
  · rw [if_pos (this.mpr h), if_pos h]
  · rw [if_neg (fun h' => h (this.mp h')), if_neg h]

/-- The loop program leaves `now` and `keep` unchanged and the next field in `before`, over
every binary32 interface, for every valid side and all arrays of `n²` values. -/
theorem program_runWith (n : Nat) (hn : valid n = true) (now before keep : List F)
    (hc : now.length = n * n) (hb : before.length = n * n) (hkl : keep.length = n * n) :
    (program n).runWith ops OobOf.trap [now, before, keep] = some [now, next ops n now before keep, keep] := by
  have hv := hn
  simp only [valid, Bool.and_eq_true, decide_eq_true_eq] at hv
  simp only [Ir.F32IndexedProgram.runWith, program]
  simp only [eq_true (show [now, before, keep].length =
      [("now", false), ("before", true), ("keep", false)].length ∧
      ([now, before, keep].all fun x => x.length == n * n) = true from ⟨rfl, by simp [hc, hb, hkl]⟩),
    ↓reduceIte]
  rw [show [now, before, keep] = [now, mid ops n now before keep 0 0, keep] by
      rw [mid_start ops n now before keep hb],
    execFIStmts_cons ops _ _ _ _ _ ((Ir.FIStmt.exec_loop ops _ _ _ _ _).trans
      (outer_loop ops n hn now before keep hc hkl (n - 2) (by omega)))]
  simp only [Ir.execFIStmts, Option.map_some, mid_end]

end

/-! ## Rust and WGSL -/

def fnName : String := "water_tick"

theorem side_valid : valid side = true := by decide

theorem side_checked : (program side).checked = true := by decide

theorem stepRust_runWith {F : Type} (ops : Binary32Ops F) (n : Nat) (f : Rust.FIndexedFnDef)
    (hf : (program n).toRust? fnName = .ok f) (arrs : List (List F)) :
    f.run ops arrs = (program n).runWith ops OobOf.trap arrs :=
  (program n).toRust?_runWith ops fnName f hf arrs

theorem stepWgsl_runWith {F : Type} (ops : Binary32Ops F) (n : Nat) (f : Wgsl.FIndexedFnDef)
    (hf : (program n).toWgsl? fnName = .ok f) (o : OobOf F) (arrs : List (List F)) :
    f.run ops o arrs = (program n).runWith ops OobOf.trap arrs :=
  (program n).toWgsl?_runWith ops fnName f hf o arrs

/-- The Rust function `water_tick` leaves `now` and `keep` unchanged and replaces `before` by
the next field, over every binary32 interface, on all arrays of `n²` values; no index panics. -/
theorem stepRust_next {F : Type} (ops : Binary32Ops F) (n : Nat) (hn : valid n = true)
    (f : Rust.FIndexedFnDef) (hf : (program n).toRust? fnName = .ok f) (now before keep : List F)
    (hc : now.length = n * n) (hb : before.length = n * n) (hkl : keep.length = n * n) :
    f.run ops [now, before, keep] = some [now, next ops n now before keep, keep] := by
  rw [stepRust_runWith ops n f hf, program_runWith ops n hn now before keep hc hb hkl]

/-- The WGSL function `water_tick` does the same, for every outcome of an out-of-bounds access. -/
theorem stepWgsl_next {F : Type} (ops : Binary32Ops F) (n : Nat) (hn : valid n = true)
    (f : Wgsl.FIndexedFnDef) (hf : (program n).toWgsl? fnName = .ok f) (o : OobOf F)
    (now before keep : List F)
    (hc : now.length = n * n) (hb : before.length = n * n) (hkl : keep.length = n * n) :
    f.run ops o [now, before, keep] = some [now, next ops n now before keep, keep] := by
  rw [stepWgsl_runWith ops n f hf o, program_runWith ops n hn now before keep hc hb hkl]

/-! ## Flushing the subnormal heights (koukan #30)

In binary32 the damped field does not reach zero: for a subnormal `x = k · 2^-149` with
`k ≤ 16`, `x * 0.97` rounds back to `x`, and the undamped part of the step keeps such values
circulating, while the subnormal arithmetic makes each step much slower than a step on normal
numbers. `water_tick` keeps the original's expression unchanged. The separate program
`flushProgram` replaces every zero or subnormal height (`|x| < 2^-126`) by the zero of the same
sign and leaves every other value, a NaN and the infinities included, as it is: two comparisons,
and a product with `+0` that is chosen only where it is exact. The caller runs it on `now` and on `before` after
every `N`-th step (the swap and the cadence are the caller's).

`flushValue_of_normal`: under `Binary32.rne` every value with a nonzero exponent field (every
normal number, both infinities and every NaN) keeps its bits. `flushValue_of_small`: every value
with a zero exponent field (`±0` and the subnormal numbers) becomes `+0` or `-0` by its sign bit,
so `±0` keep their bits too. `flush_runWith`: the program applies `flushValue` to every cell. -/

/-- `2^-126`, the least positive normal binary32 number, as the decimal `m / 10^56` that rounds
to it (`tiny_bits`). -/
def tinyDec : Nat × Nat := ((10 ^ 56 + 2 ^ 125) / 2 ^ 126, 56)

def tinyE : Ir.FExpr := .lit tinyDec.1 tinyDec.2

def zeroE : Ir.FExpr := .lit 0 0

/-- `x * 0` where `-2^-126 < x < 2^-126`, and `x` otherwise (a NaN included). Where it is
chosen, `x` is `±0` or subnormal, so `x * 0` is the exact zero of the sign of `x`
(`mul_zero_of_small`). -/
def flushExpr (x : Ir.FExpr) : Ir.FExpr :=
  .selectLt x tinyE (.selectLt (.neg tinyE) x (.mul x zeroE) x) x

def heightsArray : Nat := 0

def flushBody : List Ir.FIStmt :=
  [.load "x" heightsArray (.var "k"), .store heightsArray (.var "k") (flushExpr (.var "x"))]

/-- The flush as an `f32` indexed program over one array of `n²` heights, written in place. -/
def flushProgram (n : Nat) : Ir.F32IndexedProgram where
  len := n * n
  arrays := [("heights", true)]
  body := [.loop "k" (n * n) flushBody]

section Flush

variable {F : Type} (ops : Binary32Ops F)

def tinyOf : F := ops.ofDecimal tinyDec.1 tinyDec.2

/-- The value of `flushExpr` over `ops`. -/
def flushValue (x : F) : F :=
  if ops.lt x (tinyOf ops) then (if ops.lt (ops.neg (tinyOf ops)) x then ops.mul x (zero ops) else x)
  else x

theorem flushExpr_eval (env : Ir.Env) (fenv : List (String × F)) (x : F)
    (hx : fenv.lookup "x" = some x) :
    (flushExpr (.var "x")).evalWith ops env fenv = some (flushValue ops x) := by
  simp only [flushExpr, tinyE, zeroE, Ir.FExpr.evalWith, hx, Option.bind_eq_bind,
    Option.bind_some, Option.pure_def]
  rfl

/-- The heights after the cells before `m` are flushed. -/
def fmid (a : List F) (m : Nat) : List F :=
  (List.range a.length).map fun k =>
    if k < m then flushValue ops (a.getD k (zero ops)) else a.getD k (zero ops)

theorem fmid_zero (a : List F) : fmid ops a 0 = a := by
  apply List.ext_getElem (by simp [fmid])
  intro k h1 h2
  simp only [fmid, List.getElem_map, List.getElem_range]
  rw [if_neg (by omega), List.getD_eq_getElem?_getD, List.getElem?_eq_getElem h2,
    Option.getD_some]

theorem fmid_all (a : List F) : fmid ops a a.length = a.map (flushValue ops) := by
  apply List.ext_getElem (by simp [fmid])
  intro k h1 h2
  simp only [fmid, List.getElem_map, List.getElem_range]
  have hk : k < a.length := by simpa [fmid] using h1
  rw [if_pos hk, List.getD_eq_getElem?_getD, List.getElem?_eq_getElem hk, Option.getD_some]

theorem flush_iter (a : List F) (hlen : a.length < 2 ^ 32) (m : Nat) (hm : m < a.length) :
    Ir.fLoopIter ops OobOf.trap "k" flushBody m ([], [], [fmid ops a m]) =
      some ([], [], [fmid ops a (m + 1)]) := by
  have hlm : (fmid ops a m).length = a.length := by simp [fmid]
  have ht : (BitVec.ofNat 32 m).toNat = m := toNat_ofNat_lt (by omega)
  have he : (Ir.Expr.var "k").eval [("k", false, BitVec.ofNat 32 m)] = some (BitVec.ofNat 32 m) := by
    simp [Ir.Expr.eval, Ir.Env.lookup]
  have hx : (fmid ops a m).getD m (zero ops) = a.getD m (zero ops) := by
    rw [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem (by rw [hlm]; omega)]
    simp only [fmid, List.getElem_map, List.getElem_range, Option.getD_some]
    rw [if_neg (by omega)]
  have hl := load_getD ops (fmid ops a m) (BitVec.ofNat 32 m) m ht (by rw [hlm]; exact hm)
  have hval := flushExpr_eval ops [("k", false, BitVec.ofNat 32 m)]
    [("x", (fmid ops a m).getD m (zero ops))] (a.getD m (zero ops)) (by rw [hx]; simp [List.lookup])
  have hset : (fmid ops a m).set m (flushValue ops (a.getD m (zero ops))) = fmid ops a (m + 1) := by
    apply List.ext_getElem (by simp [fmid])
    intro k h1 h2
    simp only [fmid, List.getElem_set, List.getElem_map, List.getElem_range]
    by_cases hk : m = k
    · subst hk; rw [if_pos rfl, if_pos (by omega)]
    · rw [if_neg hk]
      by_cases hk' : k < m
      · rw [if_pos hk', if_pos (by omega)]
      · rw [if_neg hk', if_neg (by omega)]
  have hs : OobOf.trap.store (fmid ops a m) (BitVec.ofNat 32 m) (flushValue ops (a.getD m (zero ops))) =
      some (fmid ops a (m + 1)) := by
    rw [OobOf.store_eq _ (by rw [ht, hlm]; exact hm), ht, hset]
  unfold Ir.fLoopIter flushBody
  rw [execFIStmts_cons ops _ _ _ _ _ (exec_load ops _ _ _ _ _ _ _ _ he rfl hl),
    execFIStmts_cons ops _ _ _ _ _ (exec_store ops _ _ _ _ _ _ _ _ _ he hval rfl hs)]
  rfl

theorem flush_loop (a : List F) (hlen : a.length < 2 ^ 32) :
    ∀ m, m ≤ a.length → forRange (Ir.fLoopIter ops OobOf.trap "k" flushBody) m
      ([], [], [fmid ops a 0]) = some ([], [], [fmid ops a m])
  | 0, _ => rfl
  | m + 1, hm => by
    rw [forRange_succ, flush_loop a hlen m (by omega), Option.bind_some,
      flush_iter ops a hlen m (by omega)]

/-- The flush program replaces every height `x` by `flushValue x`, over every binary32
interface, for every valid side and every array of `n²` values. -/
theorem flush_runWith (n : Nat) (hn : valid n = true) (a : List F) (ha : a.length = n * n) :
    (flushProgram n).runWith ops OobOf.trap [a] = some [a.map (flushValue ops)] := by
  have hv := hn
  simp only [valid, Bool.and_eq_true, decide_eq_true_eq] at hv
  simp only [maxSide] at hv
  have hlen : a.length < 2 ^ 32 := by
    have : n * n ≤ 2048 * 2048 := Nat.mul_le_mul hv.2 hv.2
    omega
  simp only [Ir.F32IndexedProgram.runWith, flushProgram]
  simp only [eq_true (show [a].length = [("heights", true)].length ∧
      ([a].all fun x => x.length == n * n) = true from ⟨rfl, by simp [ha]⟩), ↓reduceIte]
  rw [show [a] = [fmid ops a 0] by rw [fmid_zero], ← ha,
    execFIStmts_cons ops _ _ _ _ _ ((Ir.FIStmt.exec_loop ops _ _ _ _ _).trans
      (flush_loop ops a hlen a.length (Nat.le_refl _)))]
  simp only [Ir.execFIStmts, Option.map_some, fmid_all]

end Flush

def flushName : String := "water_flush"

theorem flush_checked : (flushProgram side).checked = true := by decide

/-- The Rust function `water_flush` replaces every height `x` by `flushValue x`, over every
binary32 interface; no index panics. -/
theorem flushRust_map {F : Type} (ops : Binary32Ops F) (n : Nat) (hn : valid n = true)
    (f : Rust.FIndexedFnDef) (hf : (flushProgram n).toRust? flushName = .ok f) (a : List F)
    (ha : a.length = n * n) :
    f.run ops [a] = some [a.map (flushValue ops)] := by
  rw [(flushProgram n).toRust?_runWith ops flushName f hf, flush_runWith ops n hn a ha]

/-- The WGSL function `water_flush` does the same, for every outcome of an out-of-bounds access. -/
theorem flushWgsl_map {F : Type} (ops : Binary32Ops F) (n : Nat) (hn : valid n = true)
    (f : Wgsl.FIndexedFnDef) (hf : (flushProgram n).toWgsl? flushName = .ok f) (o : OobOf F)
    (a : List F) (ha : a.length = n * n) :
    f.run ops o [a] = some [a.map (flushValue ops)] := by
  rw [(flushProgram n).toWgsl?_runWith ops flushName f hf o, flush_runWith ops n hn a ha]

/-! ### The flush on binary32 bit patterns -/

theorem tiny_bits : Binary32.rne.ofDecimal tinyDec.1 tinyDec.2 = 0x00800000 := by decide

theorem zero_bits : Binary32.rne.ofDecimal 0 0 = 0 := by decide

theorem units_of_expField_zero (x : BitVec 32) (h : Binary32.expField x = 0) :
    Binary32.units x = Binary32.fracField x := by
  simp [Binary32.units, h]

theorem units_of_expField_ne (x : BitVec 32) (h : Binary32.expField x ≠ 0) :
    2 ^ 23 ≤ Binary32.units x := by
  simp only [Binary32.units, if_neg h]
  exact Nat.le_trans (Nat.le_add_right _ _) (Nat.le_mul_of_pos_right _ (Nat.two_pow_pos _))

theorem lt_iff (x y : BitVec 32) (hx : Binary32.isNaN x = false) (hy : Binary32.isNaN y = false) :
    Binary32.lt x y = decide (Binary32.signedUnits x < Binary32.signedUnits y) := by
  simp [Binary32.lt, hx, hy]

/-- Claim `flush_keeps_normal`: under `Binary32.rne`, every value with a nonzero exponent field
(`2^-126 ≤ |x|`: every normal number, `±inf` and every NaN) keeps its bits. -/
theorem flushValue_of_normal (x : BitVec 32) (h : Binary32.expField x ≠ 0) :
    flushValue Binary32.rne x = x := by
  have hu := units_of_expField_ne x h
  have htn : Binary32.isNaN (0x00800000 : BitVec 32) = false := by decide
  have hnt : Binary32.isNaN (Binary32.neg 0x00800000) = false := by decide
  have hst : Binary32.signedUnits (0x00800000 : BitVec 32) = 2 ^ 23 := by decide
  have hsn : Binary32.signedUnits (Binary32.neg 0x00800000) = -2 ^ 23 := by decide
  simp only [flushValue, tinyOf, tiny_bits]
  show (if Binary32.lt x 0x00800000 then
      (if Binary32.lt (Binary32.neg 0x00800000) x then _ else x) else x) = x
  cases hn : Binary32.isNaN x
  · rw [lt_iff x _ hn htn, lt_iff _ x hnt hn, hst, hsn]
    unfold Binary32.signedUnits Binary32.signBit
    repeat' split
    all_goals (try simp only [decide_eq_true_eq] at *) <;> first | rfl | (exfalso; omega)
  · simp [Binary32.lt, hn]

/-- A zero or subnormal `x` times `+0` is the zero of the sign of `x`, under `Binary32.rne`. -/
theorem mul_zero_of_small (x : BitVec 32) (h : Binary32.expField x = 0) :
    Binary32.rne.mul x 0 = if Binary32.signBit x then 0x80000000 else 0 := by
  have hxn : Binary32.isNaN x = false := by simp [Binary32.isNaN, h]
  have hxi : Binary32.isInf x = false := by simp [Binary32.isInf, h]
  have h0n : Binary32.isNaN (0 : BitVec 32) = false := by decide
  have h0i : Binary32.isInf (0 : BitVec 32) = false := by decide
  have h0s : Binary32.signBit (0 : BitVec 32) = false := by decide
  have h0u : Binary32.units (0 : BitVec 32) = 0 := by decide
  have hr : Binary32.roundMag 0 (2 ^ 149) = 0 := by decide
  show Binary32.mulWith Binary32.ofRat x 0 = _
  simp only [Binary32.mulWith, hxn, h0n, hxi, h0i, h0s, h0u, Bool.or_false, Bool.false_eq_true,
    ↓reduceIte, Nat.mul_zero, Binary32.ofRat, hr, Binary32.signed]
  cases Binary32.signBit x <;> decide

/-- Claim `flush_zeroes_subnormal`: under `Binary32.rne`, every value with a zero exponent field
(`±0` and every subnormal number) becomes the zero of its sign: `-0` (`0x80000000`) if its sign
bit is set, `+0` otherwise. So `±0` keep their bits. -/
theorem flushValue_of_small (x : BitVec 32) (h : Binary32.expField x = 0) :
    flushValue Binary32.rne x = if Binary32.signBit x then 0x80000000 else 0 := by
  have hu := units_of_expField_zero x h
  have hxn : Binary32.isNaN x = false := by simp [Binary32.isNaN, h]
  have htn : Binary32.isNaN (0x00800000 : BitVec 32) = false := by decide
  have hnt : Binary32.isNaN (Binary32.neg 0x00800000) = false := by decide
  have hst : Binary32.signedUnits (0x00800000 : BitVec 32) = 2 ^ 23 := by decide
  have hsn : Binary32.signedUnits (Binary32.neg 0x00800000) = -2 ^ 23 := by decide
  simp only [flushValue, tinyOf, tiny_bits, zero, zero_bits]
  show (if Binary32.lt x 0x00800000 then
      (if Binary32.lt (Binary32.neg 0x00800000) x then Binary32.rne.mul x 0 else x) else x) = _
  rw [mul_zero_of_small x h, lt_iff x _ hxn htn, lt_iff _ x hnt hxn, hst, hsn]
  unfold Binary32.signedUnits Binary32.signBit
  rw [hu]
  -- x is ±0 or subnormal: its pattern is below 2^23, or 2^31 plus a number below 2^23.
  have hx := x.isLt
  have hexp : x.toNat / 2 ^ 23 % 2 ^ 8 = 0 := h
  unfold Binary32.fracField
  repeat' split
  all_goals (try simp only [decide_eq_true_eq] at *) <;> first | rfl | (exfalso; omega)

end KoukanEvident.Water
