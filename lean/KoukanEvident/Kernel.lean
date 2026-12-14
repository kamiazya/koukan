import KoukanEvident.Pair
import Evidentc

/-!
# The programs and their equivalence with the model

Each generated function is a straight-line program with `u32` parameters and one `u32`
result. A multi-word value (the four state words, a 64-bit seed) is passed as several
parameters and returned by several programs, one per word; the code that puts the words
together is fixed text in the generator.

Every program is in `Evidentc.Ir` (`^`, `<<`, `>>`, wrapping `+` and `*`, `rotl` by a
constant; the 64-bit values as pairs of words through `Evidentc.Ir.U64`, whose carry uses an
unsigned comparison and `select`), lowered by the proven lowerings of evidentc (`Evidentc.Ir.Program.toRust`,
`Evidentc.Ir.Program.toWgsl`; see `KoukanEvident.Lower`):

* `nextS0Program` … `nextS3Program`: the four words of `step s`;
* `xorshift32Program`; `xorshift64LoProgram`, `xorshift64HiProgram`: the two words of
  `xorshift64`, on the words of the state;
* `outputProgram`: `output s` from `s0` and `s3`;
* `seedProgram c tail r`: from the words of a seed, `x = seed + c` and the SplitMix64
  finalizer on the pair `x` (`mixBody`, then `tail`), then the result expression `r`
  (`mixLoTail`/`mixLoResult` for the low word, `mixHiTail`/`mixHiResult` for the high word).
  With `c = golden` and `c = golden + golden` it gives the four words of `seedState`; with
  `r = mixHiResult >> 16` it gives `unitOfNumerator`;
* `mixProgram tail r`: the SplitMix64 finalizer alone (`mix64`);
* `mix32Program`.

Each `_eval` theorem states the value of a program on every argument list of the right
shape, in terms of the model.

The generated code no longer uses the per-word programs of the seeding, `mix64` and
`xorshift64` (`seedS0Program` … `seedS3Program`, `mixLoProgram`, `mixHiProgram`,
`xorshift64LoProgram`, `xorshift64HiProgram`): `KoukanEvident.Array` writes each as one program
that returns all its words. They stay here, proven, as the baseline of the static cost
(`crate/cost.json`).
-/

namespace KoukanEvident

open Evidentc

theorem Ir.eval_of (p : Ir.Program) (args : List (BitVec 32))
    (hp : p.params.Nodup ∧ args.length = p.params.length) (v : BitVec 32)
    (h : (do let env ← Ir.execStmts (Ir.paramEnv p.params args) p.body; p.result.eval env) =
      some v) : p.eval args = some v := by
  unfold Ir.Program.eval
  rw [if_pos hp]
  exact h

/-! ## The state update, in `Evidentc.Ir` -/

open Ir in
def nextS0Program : Program := ⟨["s0", "s1", "s3"], [], .xor (.var "s0") (.xor (.var "s3") (.var "s1"))⟩

open Ir in
def nextS1Program : Program := ⟨["s0", "s1", "s2"], [], .xor (.var "s1") (.xor (.var "s2") (.var "s0"))⟩

open Ir in
def nextS2Program : Program :=
  ⟨["s0", "s1", "s2"], [], .xor (.xor (.var "s2") (.var "s0")) (.shl (.var "s1") 9)⟩

open Ir in
def nextS3Program : Program :=
  ⟨["s1", "s3"], [], .rotl (.xor (.var "s3") (.var "s1")) 11⟩

theorem nextS0Program_eval (s : State) : nextS0Program.eval [s.s0, s.s1, s.s3] = some (step s).s0 :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

theorem nextS1Program_eval (s : State) : nextS1Program.eval [s.s0, s.s1, s.s2] = some (step s).s1 :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

theorem nextS2Program_eval (s : State) : nextS2Program.eval [s.s0, s.s1, s.s2] = some (step s).s2 :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

theorem nextS3Program_eval (s : State) : nextS3Program.eval [s.s1, s.s3] = some (step s).s3 :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

theorem nextPrograms_checked :
    nextS0Program.checked ∧ nextS1Program.checked ∧ nextS2Program.checked ∧
      nextS3Program.checked := by decide

/-! ## xorshift32 and xorshift64, in `Evidentc.Ir` -/

open Ir in
def xorshift32Program : Program where
  params := ["state"]
  body := [.decl "x" (.var "state"),
    .assign "x" (.xor (.var "x") (.shl (.var "x") 13)),
    .assign "x" (.xor (.var "x") (.shr (.var "x") 17)),
    .assign "x" (.xor (.var "x") (.shl (.var "x") 5))]
  result := .var "x"

theorem xorshift32Program_eval (x : BitVec 32) : xorshift32Program.eval [x] = some (xorshift32 x) :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

open Ir
open Evidentc.Ir.U64 (Pair hi_append_lo hi_append lo_append ushiftRight_append_of_lt
  shiftLeft_append_of_lt execStmts_pairDecl)

/-! xorshift64 on the pair `state`: `a = state ^ (state << 13)`, `b = a ^ (a >> 7)`, and
`b ^ (b << 17)`, with the pair expressions of `Evidentc.Ir.U64`. The low word of the result
reads only the low word of `b`, so its program declares `b_lo` alone. -/

def xs64A : Pair := (Pair.var "state").xor ((Pair.var "state").shl 13)
def xs64B : Pair := (Pair.var "a").xor ((Pair.var "a").shr 7)

def xorshift64LoProgram : Ir.Program :=
  ⟨["state_lo", "state_hi"], Pair.decl "a" xs64A ++ [.decl "b_lo" xs64B.lo],
    .xor (.var "b_lo") (.shl (.var "b_lo") 17)⟩

def xorshift64HiProgram : Ir.Program :=
  ⟨["state_lo", "state_hi"], Pair.decl "a" xs64A ++ Pair.decl "b" xs64B,
    ((Pair.var "b").xor ((Pair.var "b").shl 17)).hi⟩

/-- The values of `a` and `b` in `xorshift64`. -/
def xs64AVal (z : BitVec 64) : BitVec 64 := z ^^^ z <<< 13
def xs64BVal (z : BitVec 64) : BitVec 64 := xs64AVal z ^^^ xs64AVal z >>> 7

theorem xorshift64_eq (z : BitVec 64) : xorshift64 z = xs64BVal z ^^^ xs64BVal z <<< 17 := rfl

theorem stateVar_eval (z : BitVec 64) :
    (Pair.var "state").eval (paramEnv ["state_lo", "state_hi"] [lo z, hi z]) = some z := by
  rw [Pair.eval_var (mh := false) (ml := false) (h := hi z) (l := lo z) rfl rfl, hi_eq, lo_eq,
    hi_append_lo]

theorem xs64_exec (z : BitVec 64) (rest : List Stmt) :
    execStmts (paramEnv ["state_lo", "state_hi"] [lo z, hi z]) (Pair.decl "a" xs64A ++ rest) =
      execStmts (cons2 "a" (xs64AVal z) (paramEnv ["state_lo", "state_hi"] [lo z, hi z])) rest := by
  have hs := stateVar_eval z
  have ea : xs64A.eval (paramEnv ["state_lo", "state_hi"] [lo z, hi z]) = some (xs64AVal z) := by
    rw [xs64A, Pair.eval_xor, hs, Pair.eval_shl hs (by decide)]; rfl
  exact pairDecl_append ea (by decide) rest

theorem xs64B_eval (z : BitVec 64) (env : Env) :
    xs64B.eval (cons2 "a" (xs64AVal z) env) = some (xs64BVal z) := by
  have va := eval_var_cons2 (n := "a") (by decide) (xs64AVal z) env
  rw [xs64B, Pair.eval_xor, va, Pair.eval_shr va (by decide)]; rfl

theorem xorshift64LoProgram_eval (z : BitVec 64) :
    xorshift64LoProgram.eval [lo z, hi z] = some (lo (xorshift64 z)) := by
  rw [Ir.Program.eval, if_pos ⟨by decide, rfl⟩]
  simp only [xorshift64LoProgram]
  rw [xs64_exec]
  simp only [execStmts, Stmt.exec, Pair.eval_lo (xs64B_eval z _), Option.bind_eq_bind,
    Option.pure_def, Option.bind_some]
  rw [xorshift64_eq, lo_eq (xs64BVal z ^^^ xs64BVal z <<< 17), lo_xor_shl _ (by decide) (by decide)]
  rfl

theorem xorshift64HiProgram_eval (z : BitVec 64) :
    xorshift64HiProgram.eval [lo z, hi z] = some (hi (xorshift64 z)) := by
  rw [Ir.Program.eval, if_pos ⟨by decide, rfl⟩]
  simp only [xorshift64HiProgram]
  rw [xs64_exec, ← List.append_nil (Pair.decl "b" xs64B), pairDecl_append (xs64B_eval z _) (by decide)]
  generalize hE : cons2 "b" (xs64BVal z)
    (cons2 "a" (xs64AVal z) (paramEnv ["state_lo", "state_hi"] [lo z, hi z])) = E
  have vb : (Pair.var "b").eval E = some (xs64BVal z) := by
    rw [← hE]; exact eval_var_cons2 (by decide) _ _
  have ez : ((Pair.var "b").xor ((Pair.var "b").shl 17)).eval E =
      some (xs64BVal z ^^^ xs64BVal z <<< 17) := by
    rw [Pair.eval_xor, vb, Pair.eval_shl vb (by decide)]; rfl
  rw [show execStmts E [] = some E from rfl, Option.bind_eq_bind, Option.bind_some, Pair.eval_hi ez,
    xorshift64_eq, hi_eq]

theorem xorshiftPrograms_checked :
    xorshift32Program.checked ∧ xorshift64LoProgram.checked ∧ xorshift64HiProgram.checked := by
  decide

/-! ## The output word, in `Evidentc.Ir` -/

open Ir in
def outputProgram : Program :=
  ⟨["s0", "s3"], [], .add (.rotl (.add (.var "s0") (.var "s3")) 7) (.var "s0")⟩

theorem outputProgram_eval (s : State) : outputProgram.eval [s.s0, s.s3] = some (output s) :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

/-! ## SplitMix64 on pairs of words, in `Evidentc.Ir`

Each 64-bit value is a pair of `u32` variables, computed with the pair expressions of
`Evidentc.Ir.U64` (`KoukanEvident.Pair`): `x = seed + c` (for the seeding programs; the `mix64`
programs take `x` as their parameters), then `mixBody` (`a`, `b`, `c`), then `d = c * mix2`, and
the result, one word of `d ^ (d >> 31)`. The high word of the result reads only the high word of
`d`, so its programs declare `d_hi` alone. Every declaration is assigned once and printed as `let`
(takakazu #118). -/


/-- From the words of a seed, `x = seed + c`, then `mixBody` and `tail`. -/
def seedProgram (c : BitVec 64) (tail : List Stmt) (result : Expr) : Program :=
  ⟨["seed_lo", "seed_hi"], Pair.decl "x" ((Pair.var "seed").add (Pair.lit c)) ++ (mixBody ++ tail),
    result⟩

/-- `mixBody` and `tail` from the words of `x`. -/
def mixProgram (tail : List Stmt) (result : Expr) : Program :=
  ⟨["x_lo", "x_hi"], mixBody ++ tail, result⟩

/-- The low word: declares the pair `d`, and returns the low word of `d ^ (d >> 31)`. -/
def mixLoTail : List Stmt := Pair.decl "d" mixDPair
def mixLoResult : Expr := ((Pair.var "d").xor ((Pair.var "d").shr 31)).lo

/-- The high word: declares `d_hi` alone, and returns `d_hi ^ (d_hi >> 31)`. -/
def mixHiTail : List Stmt := [.decl "d_hi" mixDPair.hi]
def mixHiResult : Expr := .xor (.var "d_hi") (.shr (.var "d_hi") 31)

theorem seedVar_eval (seed : BitVec 64) :
    (Pair.var "seed").eval (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]) = some seed := by
  rw [Pair.eval_var (mh := false) (ml := false) (h := hi seed) (l := lo seed) rfl rfl, hi_eq, lo_eq,
    hi_append_lo]

/-- The seeding programs, up to the tail: `x = seed + c`, then `mixBody`. -/
theorem seed_exec (c seed : BitVec 64) (tail : List Stmt) :
    execStmts (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed])
        (Pair.decl "x" ((Pair.var "seed").add (Pair.lit c)) ++ (mixBody ++ tail)) =
      execStmts (mixEnv (seed + c) (cons2 "x" (seed + c)
        (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]))) tail := by
  have ex : ((Pair.var "seed").add (Pair.lit c)).eval
      (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]) = some (seed + c) := by
    rw [Pair.eval_add, seedVar_eval, Pair.eval_lit]; rfl
  rw [pairDecl_append ex rfl, mixBody_exec (eval_var_cons2 (by decide) _ _)]

theorem xVar_eval (x : BitVec 64) :
    (Pair.var "x").eval (paramEnv ["x_lo", "x_hi"] [lo x, hi x]) = some x := by
  rw [Pair.eval_var (mh := false) (ml := false) (h := hi x) (l := lo x) rfl rfl, hi_eq, lo_eq,
    hi_append_lo]

/-- The low tail and result give the low word of `mix64 x`, after `mixBody` on every environment. -/
theorem mixLo_tail (x : BitVec 64) (env : Env) :
    (do let e ← execStmts (mixEnv x env) mixLoTail; mixLoResult.eval e) = some (lo (mix64 x)) := by
  rw [mixLoTail, execStmts_pairDecl (mixD_eval x env) (by decide), Option.bind_eq_bind,
    Option.bind_some]
  change Expr.eval (cons2 "d" (mixD x) (mixEnv x env)) mixLoResult = _
  have vd := eval_var_cons2 (n := "d") (by decide) (mixD x) (mixEnv x env)
  have ez : ((Pair.var "d").xor ((Pair.var "d").shr 31)).eval (cons2 "d" (mixD x) (mixEnv x env)) =
      some (mixD x ^^^ mixD x >>> 31) := by
    rw [Pair.eval_xor, vd, Pair.eval_shr vd (by decide)]; rfl
  rw [mixLoResult, Pair.eval_lo ez, mix64_eq_mixD, lo_eq]

/-- The high word of the result is `hi d ^ (hi d >> 31)`. -/
theorem mixHi_tail_env (x : BitVec 64) (env : Env) :
    execStmts (mixEnv x env) mixHiTail = some (("d_hi", true, U64.hi (mixD x)) :: mixEnv x env) := by
  simp only [mixHiTail, execStmts, Stmt.exec, Pair.eval_hi (mixD_eval x env), Option.bind_eq_bind,
    Option.pure_def, Option.bind_some]

theorem mixHi_tail (x : BitVec 64) (env : Env) :
    (do let e ← execStmts (mixEnv x env) mixHiTail; mixHiResult.eval e) = some (hi (mix64 x)) := by
  rw [mixHi_tail_env, Option.bind_eq_bind, Option.bind_some, mix64_eq_mixD, hi_eq,
    hi_xor_shr _ (by decide)]
  rfl

theorem unitOf_tail (x : BitVec 64) (env : Env) :
    (do let e ← execStmts (mixEnv x env) mixHiTail; (Expr.shr mixHiResult 16).eval e) =
      some (hi (mix64 x) >>> 16) := by
  rw [mixHi_tail_env, Option.bind_eq_bind, Option.bind_some, mix64_eq_mixD, hi_eq,
    hi_xor_shr _ (by decide)]
  rfl

def seedS0Program : Program := seedProgram golden mixLoTail mixLoResult
def seedS1Program : Program := seedProgram golden mixHiTail mixHiResult
def seedS2Program : Program := seedProgram (golden + golden) mixLoTail mixLoResult
def seedS3Program : Program := seedProgram (golden + golden) mixHiTail mixHiResult
def mixLoProgram : Program := mixProgram mixLoTail mixLoResult
def mixHiProgram : Program := mixProgram mixHiTail mixHiResult
def unitOfProgram : Program := seedProgram golden mixHiTail (.shr mixHiResult 16)

theorem seedProgram_eval (c seed : BitVec 64) (tail : List Stmt) (result : Expr) :
    (seedProgram c tail result).eval [lo seed, hi seed] =
      (do
        let e ← execStmts (mixEnv (seed + c) (cons2 "x" (seed + c)
          (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]))) tail
        result.eval e) := by
  rw [Ir.Program.eval]
  simp only [seedProgram]
  simp only [eq_true (show ["seed_lo", "seed_hi"].Nodup ∧
      [lo seed, hi seed].length = ["seed_lo", "seed_hi"].length from ⟨by decide, rfl⟩), ↓reduceIte]
  rw [seed_exec]

theorem mixProgram_eval (x : BitVec 64) (tail : List Stmt) (result : Expr) :
    (mixProgram tail result).eval [lo x, hi x] =
      (do
        let e ← execStmts (mixEnv x (paramEnv ["x_lo", "x_hi"] [lo x, hi x])) tail
        result.eval e) := by
  rw [Ir.Program.eval]
  simp only [mixProgram]
  simp only [eq_true (show ["x_lo", "x_hi"].Nodup ∧
      [lo x, hi x].length = ["x_lo", "x_hi"].length from ⟨by decide, rfl⟩), ↓reduceIte]
  rw [mixBody_exec (xVar_eval x)]

theorem seedS0Program_eval (seed : BitVec 64) :
    seedS0Program.eval [lo seed, hi seed] = some (seedState seed).s0 := by
  rw [seedS0Program, seedProgram_eval, mixLo_tail, seedState_eq_raw]
  rfl

theorem seedS1Program_eval (seed : BitVec 64) :
    seedS1Program.eval [lo seed, hi seed] = some (seedState seed).s1 := by
  rw [seedS1Program, seedProgram_eval, mixHi_tail, seedState_eq_raw]
  rfl

theorem seedS2Program_eval (seed : BitVec 64) :
    seedS2Program.eval [lo seed, hi seed] = some (seedState seed).s2 := by
  rw [seedS2Program, seedProgram_eval, mixLo_tail, seedState_eq_raw, ← BitVec.add_assoc]
  rfl

theorem seedS3Program_eval (seed : BitVec 64) :
    seedS3Program.eval [lo seed, hi seed] = some (seedState seed).s3 := by
  rw [seedS3Program, seedProgram_eval, mixHi_tail, seedState_eq_raw, ← BitVec.add_assoc]
  rfl

theorem mixLoProgram_eval (z : BitVec 64) : mixLoProgram.eval [lo z, hi z] = some (lo (mix64 z)) := by
  rw [mixLoProgram, mixProgram_eval, mixLo_tail]

theorem mixHiProgram_eval (z : BitVec 64) : mixHiProgram.eval [lo z, hi z] = some (hi (mix64 z)) := by
  rw [mixHiProgram, mixProgram_eval, mixHi_tail]

theorem hi_shr16_toNat (z : BitVec 64) : (hi z >>> 16).toNat = (z >>> 48).toNat := by
  simp only [hi, BitVec.toNat_ushiftRight, BitVec.toNat_setWidth, Nat.shiftRight_eq_div_pow]
  have := z.isLt
  omega

theorem unitOfProgram_eval (key : BitVec 64) :
    ∃ w, unitOfProgram.eval [lo key, hi key] = some w ∧ w.toNat = unitOfNumerator key := by
  refine ⟨_, ?_, hi_shr16_toNat (mix64 (key + golden))⟩
  rw [unitOfProgram, seedProgram_eval, unitOf_tail]

/-! ## mix32, in `Evidentc.Ir` -/

def mix32Program : Program where
  params := ["x"]
  body := [.decl "z" (.add (.var "x") (.lit 0x9e3779b9)),
    .assign "z" (.mul (.xor (.var "z") (.shr (.var "z") 16)) (.lit 0x85ebca6b)),
    .assign "z" (.mul (.xor (.var "z") (.shr (.var "z") 13)) (.lit 0xc2b2ae35))]
  result := .xor (.var "z") (.shr (.var "z") 16)

theorem mix32Program_eval (x : BitVec 32) : mix32Program.eval [x] = some (mix32 x) :=
  Ir.eval_of _ _ ⟨by decide, rfl⟩ _ rfl

theorem arithPrograms_checked :
    outputProgram.checked ∧ seedS0Program.checked ∧ seedS1Program.checked ∧
      seedS2Program.checked ∧ seedS3Program.checked ∧ mixLoProgram.checked ∧
      mixHiProgram.checked ∧ unitOfProgram.checked ∧ mix32Program.checked := by
  decide

end KoukanEvident
