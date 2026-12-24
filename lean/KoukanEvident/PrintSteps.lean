import KoukanEvident.Brush
import KoukanEvident.Color

/-!
# Tone steps of a woodblock print (koukan-art `shin_hanga.wgsl`)

One function of the original WESL module (a hand copy is `crate/tests/print_original.wgsl`):
it gathers a smooth lightness `l` (0 to 1) into `steps` flat tones and softens the border between
two tones over a width set by `soft`:

```
s = l · steps
k = smoothstep(0.5 - soft, 0.5 + soft, fract(s))
print_steps(l, steps, soft) = (floor(s) + k) / steps
```

In the original, `steps` and `soft` are fields of a parameter struct that the library does not
set; here they are arguments.

Everything is `f32` arithmetic on scalars (`Evidentc.Ir.F32Program`), with one rounding per
literal and operation. The built-ins are written as in the existing kernels:

* `floor(s)` as the IR's `floor` and `fract(s)` as `s - floor(s)` (WGSL's definition, GAPS.md
  29); `floor(s)` is computed once and read twice;
* `smoothstep(lo, hi, x)` as `u = clamp((x - lo) / (hi - lo), 0, 1)`, then `(u · u) · (3 - 2 u)`,
  with `KoukanEvident.Brush.clamp01` and `cubicR` (GAPS.md 35).

WGSL leaves `smoothstep` indeterminate when `lo ≥ hi`. Over the real numbers that is `soft ≤ 0`;
in `f32` the edges are rounded, and under `Binary32.rne` both are `0.5` for every
`0 < soft ≤ 2^-26` as well (tested, not proved: `rounded_edges_threshold` in
`crate/tests/print.rs`). The formula is defined there and gives NaN where `fract(s) = 1/2`;
`nan_at_half` proves one such NaN, at `soft = 0`.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.PrintSteps

open Evidentc Evidentc.Ir

section Reading

variable {F : Type} (ops : Binary32Ops F)

/-- `print_steps(l, steps, soft)`. -/
def stepsR (l steps soft : F) : F :=
  let s := ops.mul l steps
  let fl := ops.floor s
  let f := ops.sub s fl
  let lo := ops.sub (Brush.d ops (5, 1)) soft
  let hi := ops.add (Brush.d ops (5, 1)) soft
  let k := Brush.cubicR ops (Brush.clamp01 ops (ops.div (ops.sub f lo) (ops.sub hi lo)))
  ops.div (ops.add fl k) steps

end Reading

section Programs

open Brush (v l lit0 lit1)

def program : F32Program :=
  ⟨[("l", .f32), ("steps", .f32), ("soft", .f32)], [],
   [("s", .mul (v "l") (v "steps")),
    ("fl", .floor (v "s")),
    ("f", .sub (v "s") (v "fl")),
    ("lo", .sub (l (5, 1)) (v "soft")),
    ("hi", .add (l (5, 1)) (v "soft")),
    ("q", .div (.sub (v "f") (v "lo")) (.sub (v "hi") (v "lo"))),
    ("u", FExpr.clamp (v "q") lit0 lit1),
    ("k", Brush.cubicE "u")],
   .div (.add (v "fl") (v "k")) (v "steps")⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) := [("print_steps", program)]

end Programs

theorem programs_checked : programs.all (fun p => p.2.checked) = true := by decide +kernel

theorem program_checked {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    p.checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this (n, p) h

theorem program_evalWith {F : Type} (ops : Binary32Ops F) (l steps soft : F) :
    program.evalWith ops [.inr l, .inr steps, .inr soft] = some (stepsR ops l steps soft) := rfl

def rust (n : String) (p : F32Program) : Rust.F32FnDef := p.toRust n
def wgsl (n : String) (p : F32Program) : Wgsl.F32FnDef := p.toWgsl n

/-- The Rust AST returns what the program returns, on every input and for every binary32
interface. -/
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

/-! ## Properties under `Binary32.rne` -/

/-- Claim `ends`: `print_steps(0, n, soft) = +0` and `print_steps(1, n, soft) = 1` for every
`n` in `{1, ..., 16}` and `soft` in `{0, 1/64, ..., 1/2}` (`native_decide`; 16 · 33 · 2 points). -/
theorem ends :
    (List.range 16).all (fun i => (List.range 33).all fun j =>
      let n := Binary32.rne.ofDecimal (i + 1) 0
      let soft := Brush.frac j 6
      stepsR Binary32.rne (Binary32.rne.ofDecimal 0 0) n soft == 0 &&
      stepsR Binary32.rne (Binary32.rne.ofDecimal 1 0) n soft == Binary32.rne.ofDecimal 1 0) = true := by
  native_decide

/-- Claim `nan_at_half`: at `soft = 0` the formula is NaN where `fract(s) = 1/2`, here
`print_steps(1/8, 4, 0)` (`s = 1/2`, `0 / 0` in the `smoothstep`). About `soft = 0` only: the same
NaN occurs wherever the rounded edges coincide and `fract(s) = 1/2`, and the formula gives 0 or 1
elsewhere (claim `edges_f32_precondition`). -/
theorem nan_at_half :
    Binary32.isNaN (stepsR Binary32.rne (Brush.frac 1 3) (Binary32.rne.ofDecimal 4 0)
      (Binary32.rne.ofDecimal 0 0)) = true := by
  native_decide

end KoukanEvident.PrintSteps
