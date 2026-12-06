import KoukanEvident.Model
import Evidentc.Ir.U64

/-!
# 64-bit values as pairs of 32-bit words, through `Evidentc.Ir.U64`

WGSL has no 64-bit integer type, and `Evidentc.Ir` has only 32-bit words. Since takakazu #126,
evidentc writes a `u64` value as two `u32` variables `n_hi`, `n_lo` and computes with the pair
expressions of `Evidentc.Ir.U64` (`Pair.add`, `Pair.mul`, `Pair.xor`, `Pair.shr`, `Pair.shl`),
each proven there to compute the `BitVec 64` operation for every input (`Pair.eval_add`,
`Pair.eval_mul`, ...), without `bv_decide`. This module only connects them to the model:

* `lo_eq`, `hi_eq`: the model's `lo` and `hi` are `U64.lo` and `U64.hi`;
* `cons2`, `pairDecl_append`, `eval_var_cons2`: what a declaration `Pair.decl n p` does to the
  environment, and that the pair variable `n` then has the value of `p`;
* `hi_xor_shr`, `lo_xor_shl`: the one half of `z ^ (z >> k)` and `z ^ (z << k)` that a program
  computes when it does not declare the other half (an unread declaration is rejected by the
  checks of evidentc since takakazu #118);
* `mixBody`: the SplitMix64 finalizer up to its second product, and `mixBody_exec`, its effect
  on the environment, for every value of the source pair `x`.

The local pair arithmetic that this module held before (`addPair`, `mulPair`, `xorShrPair`, ...,
proven partly by `bv_decide`) is gone.
-/

namespace KoukanEvident

open Evidentc Evidentc.Ir
open Evidentc.Ir.U64 (Pair hi_append_lo hi_append lo_append ushiftRight_append_of_lt
  shiftLeft_append_of_lt execStmts_pairDecl)

theorem lo_eq (z : BitVec 64) : lo z = U64.lo z := rfl

theorem hi_eq (z : BitVec 64) : hi z = U64.hi z := by
  apply BitVec.eq_of_toNat_eq
  simp only [hi, U64.hi, BitVec.toNat_setWidth, BitVec.toNat_ushiftRight, BitVec.extractLsb'_toNat,
    Nat.shiftRight_eq_div_pow]

/-- The environment after `Pair.decl n p`, where `p` has the value `v`. -/
def cons2 (n : String) (v : BitVec 64) (env : Env) : Env :=
  (n ++ "_lo", true, U64.lo v) :: (n ++ "_hi", true, U64.hi v) :: env

theorem pairDecl_append {env : Env} {n : String} {p : Pair} {v : BitVec 64}
    (h : p.eval env = some v) (hr : p.lo.reads (n ++ "_hi") = false) (rest : List Stmt) :
    execStmts env (Pair.decl n p ++ rest) = execStmts (cons2 n v env) rest := by
  rw [execStmts_append, execStmts_pairDecl h hr]
  rfl

theorem eval_var_cons2 {n : String} (hn : (n ++ "_lo" = n ++ "_hi") = False) (v : BitVec 64)
    (env : Env) : (Pair.var n).eval (cons2 n v env) = some v := by
  rw [Pair.eval_var (mh := true) (ml := true) (h := U64.hi v) (l := U64.lo v), hi_append_lo]
  · simp [cons2, Env.lookup, hn]
  · simp [cons2, Env.lookup]

theorem hi_xor_shr (z : BitVec 64) {k : Nat} (hk : k < 32) :
    U64.hi (z ^^^ z >>> k) = U64.hi z ^^^ U64.hi z >>> k := by
  conv => lhs; rw [← hi_append_lo z]
  rw [ushiftRight_append_of_lt _ _ hk, BitVec.xor_append, hi_append]

theorem lo_xor_shl (z : BitVec 64) {k : Nat} (hk0 : 0 < k) (hk : k < 32) :
    U64.lo (z ^^^ z <<< k) = U64.lo z ^^^ U64.lo z <<< k := by
  conv => lhs; rw [← hi_append_lo z]
  rw [shiftLeft_append_of_lt _ _ hk0 hk, BitVec.xor_append, lo_append]

/-! ## The SplitMix64 finalizer on the pair `x` -/

/-- The first values of `mix64 x`: `a = x ^ (x >> 30)`, `b = a * mix1`, `c = b ^ (b >> 27)`. -/
def mixA (x : BitVec 64) : BitVec 64 := x ^^^ x >>> 30
def mixB (x : BitVec 64) : BitVec 64 := mixA x * mix1
def mixC (x : BitVec 64) : BitVec 64 := mixB x ^^^ mixB x >>> 27
/-- `d = c * mix2`; `mix64 x = d ^ (d >> 31)`. -/
def mixD (x : BitVec 64) : BitVec 64 := mixC x * mix2

theorem mix64_eq_mixD (x : BitVec 64) : mix64 x = mixD x ^^^ mixD x >>> 31 := rfl

/-- Declares the pairs `a`, `b`, `c` of `mix64`, from the pair variable `x`. -/
def mixBody : List Stmt :=
  Pair.decl "a" ((Pair.var "x").xor ((Pair.var "x").shr 30)) ++
    (Pair.decl "b" ((Pair.var "a").mul (Pair.lit mix1)) ++
      Pair.decl "c" ((Pair.var "b").xor ((Pair.var "b").shr 27)))

/-- The pair `d = c * mix2`. -/
def mixDPair : Pair := (Pair.var "c").mul (Pair.lit mix2)

/-- The environment after `mixBody`. -/
def mixEnv (x : BitVec 64) (env : Env) : Env :=
  cons2 "c" (mixC x) (cons2 "b" (mixB x) (cons2 "a" (mixA x) env))

theorem mixBody_exec {env : Env} {x : BitVec 64} (hx : (Pair.var "x").eval env = some x)
    (rest : List Stmt) : execStmts env (mixBody ++ rest) = execStmts (mixEnv x env) rest := by
  have ea : ((Pair.var "x").xor ((Pair.var "x").shr 30)).eval env = some (mixA x) := by
    rw [Pair.eval_xor, hx, Pair.eval_shr hx (by decide)]; rfl
  have eb : ((Pair.var "a").mul (Pair.lit mix1)).eval (cons2 "a" (mixA x) env) = some (mixB x) := by
    rw [Pair.eval_mul, eval_var_cons2 (by decide), Pair.eval_lit]; rfl
  have vb := eval_var_cons2 (n := "b") (by decide) (mixB x) (cons2 "a" (mixA x) env)
  have ec : ((Pair.var "b").xor ((Pair.var "b").shr 27)).eval
      (cons2 "b" (mixB x) (cons2 "a" (mixA x) env)) = some (mixC x) := by
    rw [Pair.eval_xor, vb, Pair.eval_shr vb (by decide)]; rfl
  rw [mixBody, List.append_assoc, List.append_assoc, pairDecl_append ea (by decide),
    pairDecl_append eb (by decide), pairDecl_append ec (by decide)]
  rfl

theorem mixD_eval (x : BitVec 64) (env : Env) : mixDPair.eval (mixEnv x env) = some (mixD x) := by
  rw [mixDPair, Pair.eval_mul, mixEnv, eval_var_cons2 (by decide), Pair.eval_lit]; rfl

end KoukanEvident
