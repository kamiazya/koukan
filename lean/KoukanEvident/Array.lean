import KoukanEvident.Lower

/-!
# The 64-bit functions as programs with several result words, and the rewrites

`Kernel.lean` writes the seeding, `mix64` and `xorshift64` as one program per result word, so
a call that needs every word computes the shared values once per word: the seeding computes
each SplitMix64 output twice (once for its low word, once for its high word), and `mix64` and
`xorshift64` compute the 64-bit value twice. Here each of them is one `Evidentc.Ir.ArrayProgram`
(takakazu #100) that returns all its words:

* `seedWordsSource`: from the words of a seed, the four state words `[lo a, hi a, lo b, hi b]`
  of `a = mix64 (seed + golden)` and `b = mix64 (seed + 2 golden)`;
* `mixWordsSource`: `[lo (mix64 x), hi (mix64 x)]`;
* `xorshift64WordsSource`: `[lo (xorshift64 x), hi (xorshift64 x)]`.

Each declares the 64-bit values up to the last one as pairs (`Pair.decl`, as `Kernel.lean`),
and writes the last step in the results: `d ^ (d >> 31)` with `d = c * mix2` for SplitMix64,
`b ^ (b << 17)` for xorshift64. The results then read the halves of `d` (and of `b`) several
times, and the rewrite of evidentc (`Evidentc.Ir.ArrayProgram.rewrite`, takakazu #124:
constant folding, then shared subexpressions bound as `cse_N`) computes each of them once.
Since takakazu #128 the rewrite also shares subexpressions across the declarations at the end
of the body (here the whole body: it has no assignment or loop) and inside the expressions it
binds, so the 16-bit partial products that a 64-bit product by a constant uses twice (in
`b = a * mix1` and in `d`) are computed once; no restructuring of the programs was needed.
The generated functions are the rewritten programs (`seedWordsSource.rewrite.1`, ...). The
theorems:

* `seedWordsSource_eval`, `mixWordsSource_eval`, `xorshift64WordsSource_eval`: the programs
  return the model's words on every input, through the pair theorems of `Evidentc.Ir.U64`;
* `arraySources_checked` (`decide +kernel`), and with `ArrayProgram.rewrite_checked` and
  `ArrayProgram.rewrite_eval`, the same for the rewritten programs (`seedWordsProgram_eval`,
  ...);
* `seedWordsRust_eval`, ..., `xorshift64WordsWgsl_eval`: the Rust and WGSL ASTs, through
  `ArrayProgram.toRust_eval` and `ArrayProgram.toWgsl_eval`.

The rewritten programs are not checked by evaluating them in the kernel: `decide +kernel` on
`xorshift64WordsSource.rewrite.1.checked` succeeds, but on the SplitMix64 program it ran out of
memory (8 GB), so the checks come from `rewrite_checked` (see GAPS.md, item 12).
-/

namespace KoukanEvident

open Evidentc Evidentc.Ir
open Evidentc.Ir.U64 (Pair hi_append_lo execStmts_pairDecl)

theorem execStmts_nil' (env : Env) : execStmts env [] = some env := rfl

/-! ## SplitMix64 with named pairs -/

/-- `mixBody` with the names given: from the pair `x`, declares `a = x ^ (x >> 30)`,
`b = a * mix1`, `c = b ^ (b >> 27)`. `mixBody` is `mixBodyN "x" "a" "b" "c"`. -/
def mixBodyN (x a b c : String) : List Stmt :=
  Pair.decl a ((Pair.var x).xor ((Pair.var x).shr 30)) ++
    (Pair.decl b ((Pair.var a).mul (Pair.lit mix1)) ++
      Pair.decl c ((Pair.var b).xor ((Pair.var b).shr 27)))

theorem mixBodyN_mixBody : mixBodyN "x" "a" "b" "c" = mixBody := rfl

/-- The environment after `mixBodyN x a b c`. -/
def mixEnvN (a b c : String) (x : BitVec 64) (env : Env) : Env :=
  cons2 c (mixC x) (cons2 b (mixB x) (cons2 a (mixA x) env))

/-- The names of `mixBodyN` keep the declarations apart: the halves of each pair have
different names, and the lower half of each declared pair does not read its upper half. -/
abbrev MixNames (x a b c : String) : Prop :=
  a ++ "_lo" ≠ a ++ "_hi" ∧ b ++ "_lo" ≠ b ++ "_hi" ∧
    ((Pair.var x).xor ((Pair.var x).shr 30)).lo.reads (a ++ "_hi") = false ∧
    ((Pair.var a).mul (Pair.lit mix1)).lo.reads (b ++ "_hi") = false ∧
    ((Pair.var b).xor ((Pair.var b).shr 27)).lo.reads (c ++ "_hi") = false

theorem mixBodyN_exec {env : Env} {x a b c : String} {v : BitVec 64} (hn : MixNames x a b c)
    (hx : (Pair.var x).eval env = some v) (rest : List Stmt) :
    execStmts env (mixBodyN x a b c ++ rest) = execStmts (mixEnvN a b c v env) rest := by
  obtain ⟨na, nb, ra, rb, rc⟩ := hn
  have na := eq_false na
  have nb := eq_false nb
  have ea : ((Pair.var x).xor ((Pair.var x).shr 30)).eval env = some (mixA v) := by
    rw [Pair.eval_xor, hx, Pair.eval_shr hx (by decide)]; rfl
  have eb : ((Pair.var a).mul (Pair.lit mix1)).eval (cons2 a (mixA v) env) = some (mixB v) := by
    rw [Pair.eval_mul, eval_var_cons2 na, Pair.eval_lit]; rfl
  have vb := eval_var_cons2 nb (mixB v) (cons2 a (mixA v) env)
  have ec : ((Pair.var b).xor ((Pair.var b).shr 27)).eval
      (cons2 b (mixB v) (cons2 a (mixA v) env)) = some (mixC v) := by
    rw [Pair.eval_xor, vb, Pair.eval_shr vb (by decide)]; rfl
  rw [mixBodyN, List.append_assoc, List.append_assoc, pairDecl_append ea ra,
    pairDecl_append eb rb, pairDecl_append ec rc]
  rfl

/-- The last step of SplitMix64 from the pair `c`: `d ^ (d >> 31)` with `d = c * mix2`. -/
def mixOut (c : String) : Pair :=
  ((Pair.var c).mul (Pair.lit mix2)).xor (((Pair.var c).mul (Pair.lit mix2)).shr 31)

theorem mixOut_eval {env : Env} {c : String} {x : BitVec 64}
    (hc : (Pair.var c).eval env = some (mixC x)) : (mixOut c).eval env = some (mix64 x) := by
  have hd : ((Pair.var c).mul (Pair.lit mix2)).eval env = some (mixD x) := by
    rw [Pair.eval_mul, hc, Pair.eval_lit]; rfl
  rw [mixOut, Pair.eval_xor, hd, Pair.eval_shr hd (by decide), mix64_eq_mixD]
  rfl

/-- The two words of a pair whose value is `z`, low word first. -/
theorem pairWords_eval {env : Env} {p : Pair} {z : BitVec 64} (h : p.eval env = some z) :
    [p.lo, p.hi].mapM (·.eval env) = some [lo z, hi z] := by
  simp only [List.mapM_cons, List.mapM_nil, Pair.eval_lo h, Pair.eval_hi h, lo_eq, hi_eq,
    Option.bind_eq_bind, Option.bind_some, Option.pure_def]

/-- A pair variable whose halves the environment binds to the halves of `z`. -/
theorem pairVar_eval {env : Env} {n : String} {z : BitVec 64} {mh ml : Bool}
    (hh : env.lookup (n ++ "_hi") = some (mh, U64.hi z))
    (hl : env.lookup (n ++ "_lo") = some (ml, U64.lo z)) : (Pair.var n).eval env = some z := by
  rw [Pair.eval_var hh hl, hi_append_lo]

/-! ## The seeding: four words, each SplitMix64 output computed once -/

/-- From the words of a seed: `x = seed + golden` and `mixBody`, then `x2 = seed + 2 golden`
and `mixBody` on it (`a2`, `b2`, `c2`); the results are the low and high words of
`mix64 x` and of `mix64 x2`. -/
def seedWordsSource : ArrayProgram :=
  ⟨["seed_lo", "seed_hi"],
    Pair.decl "x" ((Pair.var "seed").add (Pair.lit golden)) ++ (mixBodyN "x" "a" "b" "c" ++
      (Pair.decl "x2" ((Pair.var "seed").add (Pair.lit (golden + golden))) ++
        mixBodyN "x2" "a2" "b2" "c2")),
    [(mixOut "c").lo, (mixOut "c").hi, (mixOut "c2").lo, (mixOut "c2").hi]⟩

/-- The environment after the body of `seedWordsSource`. -/
def seedWordsEnv (seed : BitVec 64) : Env :=
  mixEnvN "a2" "b2" "c2" (seed + (golden + golden))
    (cons2 "x2" (seed + (golden + golden))
      (mixEnvN "a" "b" "c" (seed + golden)
        (cons2 "x" (seed + golden) (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]))))

theorem seedWordsSource_exec (seed : BitVec 64) :
    execStmts (paramEnv seedWordsSource.params [lo seed, hi seed]) seedWordsSource.body =
      some (seedWordsEnv seed) := by
  have ex : ((Pair.var "seed").add (Pair.lit golden)).eval
      (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]) = some (seed + golden) := by
    rw [Pair.eval_add, seedVar_eval, Pair.eval_lit]; rfl
  have hs : (Pair.var "seed").eval (mixEnvN "a" "b" "c" (seed + golden)
      (cons2 "x" (seed + golden) (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]))) =
      some seed := pairVar_eval (mh := false) (ml := false) (by rw [← hi_eq]; rfl)
        (by rw [← lo_eq]; rfl)
  have ex2 : ((Pair.var "seed").add (Pair.lit (golden + golden))).eval
      (mixEnvN "a" "b" "c" (seed + golden)
        (cons2 "x" (seed + golden) (paramEnv ["seed_lo", "seed_hi"] [lo seed, hi seed]))) =
      some (seed + (golden + golden)) := by
    rw [Pair.eval_add, hs, Pair.eval_lit]; rfl
  simp only [seedWordsSource]
  rw [pairDecl_append ex rfl,
    mixBodyN_exec (by decide) (eval_var_cons2 (by decide) _ _),
    ← List.append_nil (Pair.decl "x2" _ ++ mixBodyN "x2" "a2" "b2" "c2"), List.append_assoc,
    pairDecl_append ex2 rfl, mixBodyN_exec (by decide) (eval_var_cons2 (by decide) _ _)]
  rfl

theorem seedWordsSource_eval (seed : BitVec 64) :
    seedWordsSource.eval [lo seed, hi seed] =
      some [(seedState seed).s0, (seedState seed).s1, (seedState seed).s2, (seedState seed).s3] := by
  rw [ArrayProgram.eval, if_pos ⟨by decide, rfl⟩, seedWordsSource_exec, Option.bind_eq_bind,
    Option.bind_some]
  have hc : (Pair.var "c").eval (seedWordsEnv seed) = some (mixC (seed + golden)) :=
    pairVar_eval (mh := true) (ml := true) rfl rfl
  have hc2 : (Pair.var "c2").eval (seedWordsEnv seed) =
      some (mixC (seed + (golden + golden))) :=
    pairVar_eval (mh := true) (ml := true) rfl rfl
  have h1 := pairWords_eval (mixOut_eval hc)
  have h2 := pairWords_eval (mixOut_eval hc2)
  simp only [List.mapM_cons, List.mapM_nil, Option.bind_eq_bind, Option.pure_def] at h1 h2
  simp only [seedWordsSource, List.mapM_cons, List.mapM_nil, Option.bind_eq_bind, Option.pure_def]
  cases e1 : (mixOut "c").lo.eval (seedWordsEnv seed) <;>
    cases e2 : (mixOut "c").hi.eval (seedWordsEnv seed) <;>
    cases e3 : (mixOut "c2").lo.eval (seedWordsEnv seed) <;>
    cases e4 : (mixOut "c2").hi.eval (seedWordsEnv seed) <;>
    simp_all [seedState_eq_raw, rawSeedState, BitVec.add_assoc]

/-! ## mix64: two words, computed once -/

/-- From the words of `x`: `mixBody`, then the low and high words of `mix64 x`. -/
def mixWordsSource : ArrayProgram :=
  ⟨["x_lo", "x_hi"], mixBody, [(mixOut "c").lo, (mixOut "c").hi]⟩

theorem mixWordsSource_eval (z : BitVec 64) :
    mixWordsSource.eval [lo z, hi z] = some [lo (mix64 z), hi (mix64 z)] := by
  rw [ArrayProgram.eval, if_pos ⟨by decide, rfl⟩]
  simp only [mixWordsSource]
  rw [← List.append_nil mixBody, mixBody_exec (xVar_eval z), execStmts_nil', Option.bind_eq_bind,
    Option.bind_some]
  have hc : (Pair.var "c").eval (mixEnv z (paramEnv ["x_lo", "x_hi"] [lo z, hi z])) =
      some (mixC z) := eval_var_cons2 (by decide) _ _
  exact pairWords_eval (mixOut_eval hc)

/-! ## xorshift64: two words, computed once -/

/-- `b ^ (b << 17)`, where `b = a ^ (a >> 7)` (`xs64B`) is written over the pair `a`. -/
def xs64Out : Pair := xs64B.xor (xs64B.shl 17)

/-- From the words of the state: `a = state ^ (state << 13)`, then the low and high words of
`b ^ (b << 17)`. -/
def xorshift64WordsSource : ArrayProgram :=
  ⟨["state_lo", "state_hi"], Pair.decl "a" xs64A, [xs64Out.lo, xs64Out.hi]⟩

theorem xorshift64WordsSource_eval (z : BitVec 64) :
    xorshift64WordsSource.eval [lo z, hi z] = some [lo (xorshift64 z), hi (xorshift64 z)] := by
  rw [ArrayProgram.eval, if_pos ⟨by decide, rfl⟩]
  simp only [xorshift64WordsSource]
  rw [← List.append_nil (Pair.decl "a" xs64A), xs64_exec, execStmts_nil', Option.bind_eq_bind,
    Option.bind_some]
  have hb := xs64B_eval z (paramEnv ["state_lo", "state_hi"] [lo z, hi z])
  have ho : xs64Out.eval (cons2 "a" (xs64AVal z) (paramEnv ["state_lo", "state_hi"] [lo z, hi z])) =
      some (xorshift64 z) := by
    rw [xs64Out, Pair.eval_xor, hb, Pair.eval_shl hb (by decide), xorshift64_eq]; rfl
  exact pairWords_eval ho

/-! ## The rewritten programs -/

theorem arraySources_checked :
    seedWordsSource.checked ∧ mixWordsSource.checked ∧ xorshift64WordsSource.checked := by
  decide +kernel

/-! The generated programs are the sources after the rewrite of evidentc,
`seedWordsSource.rewrite.1`, ... They are written out in every statement instead of being
named by a definition: at the evidentc revision they were written for, the kernel,
asked whether a constant `seedWordsProgram := seedWordsSource.rewrite.1` equals its body,
reduced the projection `(rewrite _).1` by evaluating the whole rewrite (it ran out of memory on
these programs, also with `abbrev`). The statements below never ask that. At the current pin naming
works (GAPS.md 12). -/

theorem arrayPrograms_checked :
    seedWordsSource.rewrite.1.checked ∧ mixWordsSource.rewrite.1.checked ∧
      xorshift64WordsSource.rewrite.1.checked :=
  ⟨ArrayProgram.rewrite_checked _ arraySources_checked.1,
    ArrayProgram.rewrite_checked _ arraySources_checked.2.1,
    ArrayProgram.rewrite_checked _ arraySources_checked.2.2⟩

theorem seedWordsProgram_eval (seed : BitVec 64) :
    seedWordsSource.rewrite.1.eval [lo seed, hi seed] =
      some [(seedState seed).s0, (seedState seed).s1, (seedState seed).s2, (seedState seed).s3] := by
  rw [ArrayProgram.rewrite_eval, seedWordsSource_eval]

theorem mixWordsProgram_eval (z : BitVec 64) :
    mixWordsSource.rewrite.1.eval [lo z, hi z] = some [lo (mix64 z), hi (mix64 z)] := by
  rw [ArrayProgram.rewrite_eval, mixWordsSource_eval]

theorem xorshift64WordsProgram_eval (z : BitVec 64) :
    xorshift64WordsSource.rewrite.1.eval [lo z, hi z] =
      some [lo (xorshift64 z), hi (xorshift64 z)] := by
  rw [ArrayProgram.rewrite_eval, xorshift64WordsSource_eval]

/-! ## The Rust and WGSL ASTs -/

def seedWordsRust : Rust.ArrayFnDef :=
  seedWordsSource.rewrite.1.toRust "xoshiro128pp_seed_words"
def seedWordsWgsl : Wgsl.ArrayFnDef :=
  seedWordsSource.rewrite.1.toWgsl "xoshiro128pp_seed_words"
def mixWordsRust : Rust.ArrayFnDef := mixWordsSource.rewrite.1.toRust "splitmix64_mix"
def mixWordsWgsl : Wgsl.ArrayFnDef := mixWordsSource.rewrite.1.toWgsl "splitmix64_mix"
def xorshift64WordsRust : Rust.ArrayFnDef :=
  xorshift64WordsSource.rewrite.1.toRust "xorshift64_step"
def xorshift64WordsWgsl : Wgsl.ArrayFnDef :=
  xorshift64WordsSource.rewrite.1.toWgsl "xorshift64_step"

theorem seedWordsRust_eval (seed : BitVec 64) :
    seedWordsRust.eval [lo seed, hi seed] =
      some [(seedState seed).s0, (seedState seed).s1, (seedState seed).s2, (seedState seed).s3] := by
  rw [seedWordsRust, ArrayProgram.toRust_eval _ _ arrayPrograms_checked.1, seedWordsProgram_eval]

theorem seedWordsWgsl_eval (seed : BitVec 64) :
    seedWordsWgsl.eval [lo seed, hi seed] =
      some [(seedState seed).s0, (seedState seed).s1, (seedState seed).s2, (seedState seed).s3] := by
  rw [seedWordsWgsl, ArrayProgram.toWgsl_eval _ _ arrayPrograms_checked.1, seedWordsProgram_eval]

theorem mixWordsRust_eval (z : BitVec 64) :
    mixWordsRust.eval [lo z, hi z] = some [lo (mix64 z), hi (mix64 z)] := by
  rw [mixWordsRust, ArrayProgram.toRust_eval _ _ arrayPrograms_checked.2.1, mixWordsProgram_eval]

theorem mixWordsWgsl_eval (z : BitVec 64) :
    mixWordsWgsl.eval [lo z, hi z] = some [lo (mix64 z), hi (mix64 z)] := by
  rw [mixWordsWgsl, ArrayProgram.toWgsl_eval _ _ arrayPrograms_checked.2.1, mixWordsProgram_eval]

theorem xorshift64WordsRust_eval (z : BitVec 64) :
    xorshift64WordsRust.eval [lo z, hi z] = some [lo (xorshift64 z), hi (xorshift64 z)] := by
  rw [xorshift64WordsRust, ArrayProgram.toRust_eval _ _ arrayPrograms_checked.2.2,
    xorshift64WordsProgram_eval]

theorem xorshift64WordsWgsl_eval (z : BitVec 64) :
    xorshift64WordsWgsl.eval [lo z, hi z] = some [lo (xorshift64 z), hi (xorshift64 z)] := by
  rw [xorshift64WordsWgsl, ArrayProgram.toWgsl_eval _ _ arrayPrograms_checked.2.2,
    xorshift64WordsProgram_eval]

theorem arrayWgsl_noConstArith :
    seedWordsWgsl.noConstArith = true ∧ mixWordsWgsl.noConstArith = true ∧
      xorshift64WordsWgsl.noConstArith = true :=
  ⟨ArrayProgram.toWgsl_noConstArith _ _ arrayPrograms_checked.1,
    ArrayProgram.toWgsl_noConstArith _ _ arrayPrograms_checked.2.1,
    ArrayProgram.toWgsl_noConstArith _ _ arrayPrograms_checked.2.2⟩

end KoukanEvident
