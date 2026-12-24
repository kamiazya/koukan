import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower

/-!
# The width shape of one brush stroke (koukan-art `brush.wgsl`)

The original WESL module (a hand copy is `crate/tests/brush_original.wgsl`) has two functions:

* `cv_stroke_lift(speed) = mix(0.5, 0.05, speed)`: where the stroke starts to lift off (in the
  stroke coordinate `t`, from `-1` at the entry to `1` at the exit);
* `cv_stroke_width(t, speed, wide, half_len)`: the width factor along the stroke, the product of
  a swelling at the entry `1 + 0.08 (1 - smoothstep(-1, -0.6, t))`, a thinning towards the exit
  `mix(1, mix(0.7, 0.25, speed), smoothstep(lift, 1, t))` and a rounded corner at the entry
  `mix(0.6, 1, sqrt(1 - pow(1 - clamp((t + 1) / max(0.5 wide / max(half_len, 1e-3), 1e-3), 0, 1), 2)))`.

Everything is `f32` arithmetic on scalars, so it fits the `f32` programs of the shared IR
(`Evidentc.Ir.F32Program`). Each WGSL built-in is written by its definition in the WGSL
specification, with one rounding per literal and operation:

* `mix(a, b, t) = a · (1 - t) + b · t`;
* `smoothstep(lo, hi, x)`: `u = clamp((x - lo) / (hi - lo), 0, 1)`, then `(u · u) · (3 - 2 u)`;
* `clamp(x, 0, 1)` as `FExpr.clamp` and `max(a, b)` as `FExpr.max` (WGSL's definitions with `<`);
* `sqrt` and `/` as the IR's `sqrt` and `div`.

Three rewrites, the first two exact under round to nearest even, the third not:

* `t - (-1)` is written `t + 1` and `(-0.6) - (-1)` as `1 - 0.6`: IEEE 754 defines `a - b` as
  `a + (-b)`, and the literal `-0.6` is the negated `f32` of `0.6` (GAPS.md 32);
* the IR rejects arithmetic on literals alone, so `0.6` of `1 - 0.6` is a declaration
  (`e06`); the value is the same;
* `pow(w, 2.0)` is written `w · w` (`FExpr.pow w 2`). WGSL defines `pow(x, y)` only through
  `exp2(y · log2(x))` with an accuracy inherited from it, and the IR has no real power
  (GAPS.md 30); `w · w` is the correctly rounded square, and the target's `pow` need not be.
  This is the one place where the arithmetic of the original is not kept, and the difference is
  measured (brush-manifest.json, `width_measured_cpu`).

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Brush

open Evidentc Evidentc.Ir

section Reading

variable {F : Type} (ops : Binary32Ops F)

def d (k : Nat × Nat) : F := ops.ofDecimal k.1 k.2
def zero : F := ops.ofDecimal 0 0
def one : F := ops.ofDecimal 1 0

/-- WGSL `mix(a, b, t) = a · (1 - t) + b · t`. -/
def mixR (a b t : F) : F := ops.add (ops.mul a (ops.sub (one ops) t)) (ops.mul b t)

/-- `FExpr.clamp x 0 1`: `1` if `1 < x`, otherwise `0` if `x < 0`, otherwise `x`. -/
def clamp01 (x : F) : F :=
  if ops.lt (one ops) x then one ops else if ops.lt x (zero ops) then zero ops else x

/-- `FExpr.max a b`: `b` if `a < b`, otherwise `a`. -/
def maxR (a b : F) : F := if ops.lt a b then b else a

/-- The cubic of `smoothstep` on the clamped `u`: `(u · u) · (3 - 2 u)`. -/
def cubicR (u : F) : F :=
  ops.mul (ops.mul u u) (ops.sub (ops.ofDecimal 3 0) (ops.mul (ops.ofDecimal 2 0) u))

/-- `cv_stroke_lift(speed) = mix(0.5, 0.05, speed)`. -/
def liftR (speed : F) : F := mixR ops (d ops (5, 1)) (d ops (5, 2)) speed

/-- `cv_stroke_width(t, speed, wide, half_len)`. -/
def widthR (t speed wide half : F) : F :=
  let s1 := cubicR ops (clamp01 ops (ops.div (ops.add t (one ops))
    (ops.sub (one ops) (d ops (6, 1)))))
  let a := ops.add (one ops) (ops.mul (d ops (8, 2)) (ops.sub (one ops) s1))
  let lift := liftR ops speed
  let inner := mixR ops (d ops (7, 1)) (d ops (25, 2)) speed
  let s2 := cubicR ops (clamp01 ops (ops.div (ops.sub t lift) (ops.sub (one ops) lift)))
  let b := mixR ops (one ops) inner s2
  let den := maxR ops (ops.div (ops.mul (d ops (5, 1)) wide) (maxR ops half (d ops (1, 3)))) (d ops (1, 3))
  let w := ops.sub (one ops) (clamp01 ops (ops.div (ops.add t (one ops)) den))
  let r := ops.sqrt (ops.sub (one ops) (ops.mul w w))
  let c := mixR ops (d ops (6, 1)) (one ops) r
  ops.mul (ops.mul a b) c

end Reading

section Programs

def v (n : String) : FExpr := .var n
def l (k : Nat × Nat) : FExpr := .lit k.1 k.2
def lit0 : FExpr := .lit 0 0
def lit1 : FExpr := .lit 1 0

def mixE (a b t : FExpr) : FExpr := .add (.mul a (.sub lit1 t)) (.mul b t)
def cubicE (u : String) : FExpr := .mul (.mul (v u) (v u)) (.sub (.lit 3 0) (.mul (.lit 2 0) (v u)))

def liftProgram : F32Program :=
  ⟨[("speed", .f32)], [], [], mixE (l (5, 1)) (l (5, 2)) (v "speed")⟩

def widthParams : List (String × Ty) :=
  [("t", .f32), ("speed", .f32), ("wide", .f32), ("half_len", .f32)]

def widthProgram : F32Program :=
  ⟨widthParams, [],
   [("e06", l (6, 1)),
    ("q1", .div (.add (v "t") lit1) (.sub lit1 (v "e06"))),
    ("u1", FExpr.clamp (v "q1") lit0 lit1),
    ("s1", cubicE "u1"),
    ("fa", .add lit1 (.mul (l (8, 2)) (.sub lit1 (v "s1")))),
    ("lift", mixE (l (5, 1)) (l (5, 2)) (v "speed")),
    ("inner", mixE (l (7, 1)) (l (25, 2)) (v "speed")),
    ("q2", .div (.sub (v "t") (v "lift")) (.sub lit1 (v "lift"))),
    ("u2", FExpr.clamp (v "q2") lit0 lit1),
    ("s2", cubicE "u2"),
    ("fb", mixE lit1 (v "inner") (v "s2")),
    ("hl", FExpr.max (v "half_len") (l (1, 3))),
    ("q", .div (.mul (l (5, 1)) (v "wide")) (v "hl")),
    ("den", FExpr.max (v "q") (l (1, 3))),
    ("q3", .div (.add (v "t") lit1) (v "den")),
    ("u3", FExpr.clamp (v "q3") lit0 lit1),
    ("w", .sub lit1 (v "u3")),
    ("r", .sqrt (.sub lit1 (.pow "w" 2))),
    ("fc", mixE (l (6, 1)) lit1 (v "r"))],
   .mul (.mul (v "fa") (v "fb")) (v "fc")⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("cv_stroke_lift", liftProgram), ("cv_stroke_width", widthProgram)]

end Programs

theorem programs_checked : programs.all (fun p => p.2.checked) = true := by decide +kernel

theorem program_checked {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    p.checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this (n, p) h

section Eval

variable {F : Type} (ops : Binary32Ops F)

theorem liftProgram_evalWith (speed : F) :
    liftProgram.evalWith ops [.inr speed] = some (liftR ops speed) := rfl

theorem widthProgram_evalWith (t speed wide half : F) :
    widthProgram.evalWith ops [.inr t, .inr speed, .inr wide, .inr half] =
      some (widthR ops t speed wide half) := rfl

end Eval

def rust (n : String) (p : F32Program) : Rust.F32FnDef := p.toRust n
def wgsl (n : String) (p : F32Program) : Wgsl.F32FnDef := p.toWgsl n

/-- The Rust AST of every program returns what the program returns, on every input and for every
binary32 interface. -/
theorem rust_evalF32 {F : Type} (ops : Binary32Ops F) {n : String} {p : F32Program}
    (h : (n, p) ∈ programs) (args : List (BitVec 32 ⊕ F)) :
    (rust n p).evalF32 ops args = p.evalWith ops args :=
  Ir.F32Program.toRust_evalF32 ops n p (program_checked h) args

theorem wgsl_evalF32 {F : Type} (ops : Binary32Ops F) {n : String} {p : F32Program}
    (h : (n, p) ∈ programs) (args : List (BitVec 32 ⊕ F)) :
    (wgsl n p).evalF32 ops args = p.evalWith ops args :=
  Ir.F32Program.toWgsl_evalF32 ops n p (program_checked h) args

theorem wgsl_noConstArith {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    (wgsl n p).noConstArith = true :=
  Ir.F32Program.toWgsl_noConstArith n p (program_checked h)

/-! ## Properties -/

/-- The three clamped values lie in `[0, 1]` in the sense of the comparisons, over every binary32
interface where `0 < 1` and neither `1 < 0` nor `0 < 0` nor `1 < 1` holds: `clamp01 x` is `0`,
`1` or an `x` that is neither below `0` nor above `1`. -/
theorem clamp01_cases {F : Type} (ops : Binary32Ops F) (x : F) :
    clamp01 ops x = one ops ∨ clamp01 ops x = zero ops ∨
      (clamp01 ops x = x ∧ ops.lt (one ops) x = false ∧ ops.lt x (zero ops) = false) := by
  unfold clamp01
  by_cases h1 : ops.lt (one ops) x = true
  · simp [h1]
  · by_cases h0 : ops.lt x (zero ops) = true
    · simp [h1, h0]
    · simp only [Bool.not_eq_true] at h1 h0
      simp [h1, h0]

/-- Claim `lift_ends`: under `Binary32.rne`, `cv_stroke_lift(0)` is the `f32` `0.5` and
`cv_stroke_lift(1)` is the `f32` `0.05` (`native_decide`). -/
theorem lift_ends :
    liftR Binary32.rne (Binary32.rne.ofDecimal 0 0) = Binary32.rne.ofDecimal 5 1 ∧
    liftR Binary32.rne (Binary32.rne.ofDecimal 1 0) = Binary32.rne.ofDecimal 5 2 := by
  native_decide

/-- The `f32` `k / 2^s`. -/
def frac (k s : Nat) : BitVec 32 :=
  Binary32.rne.div (Binary32.rne.ofDecimal k 0) (Binary32.rne.ofDecimal (2 ^ s) 0)

/-- Claim `width_at_entry`: under `Binary32.rne`, at the entry `t = -1` the width factor is
`(1.08 · 1) · 0.6` rounded as the model rounds it, `0x3F25E355` (about `0.648`), for every
`speed` in `{0, 1/8, ..., 1}`, `wide` in `{1/8, ..., 4}` and `half_len` in `{1/8, ..., 4}`
(`native_decide`; 9 · 32 · 32 points). -/
theorem width_at_entry :
    (List.range 9).all (fun i => (List.range 32).all fun j => (List.range 32).all fun k =>
      widthR Binary32.rne (Binary32.rne.sub 0 (Binary32.rne.ofDecimal 1 0)) (frac i 3)
        (frac (j + 1) 3) (frac (k + 1) 3) == 0x3F25E355) = true := by
  native_decide

end KoukanEvident.Brush
