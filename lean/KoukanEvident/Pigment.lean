import KoukanEvident.Brush
import KoukanEvident.Color

/-!
# Kubelka–Munk pigment mixing (koukan-art `pigment.wgsl`)

Three functions of the original WESL module (a hand copy is `crate/tests/pigment_original.wgsl`),
on reflectances in linear RGB:

```
pg_ks(r)      = (1 - c) (1 - c) / (2 c)          with c = clamp(r, 0.005, 0.995), per channel
pg_km(a, b, t) = (1 + k - sqrt(k k + 2 k)) w      with w = max(1, the largest of the six channels
                                                    of a and b) and k = mix(pg_ks(a / w), pg_ks(b / w), t)
pg_body(k, s) = 1 + q - sqrt(q q + 2 q)          with q = k / max(s, 1e-4), per channel
```

`pg_ks` is the one-constant Kubelka–Munk ratio of absorption to scattering of a reflectance,
`pg_km` mixes two colours by mixing that ratio and returning to a reflectance (a colour brighter
than 1 is divided by its brightest channel first and multiplied back after), and `pg_body` is the
reflectance of a layer so thick that nothing below shows (in the original it reads `k` and `s` of a
`Pigment` struct).

The original works on `vec3<f32>`. The IR's programs return one value (GAPS.md 31):

* `pg_ks` and `pg_body` compute each channel from that channel alone, so one scalar program
  each (`pg_ks(r)`, `pg_body(k, s)`) is the whole function, called once per channel;
* each channel of `pg_km` depends on all six input channels through `w`, so there is one program
  per output channel (`pg_km_r`, `_g`, `_b`), each recomputing `w`.

Everything is `f32` arithmetic on scalars (`Evidentc.Ir.F32Program`), with one rounding per
literal and operation. The built-ins are written as in the existing kernels:

* `mix(a, b, t) = a · (1 - t) + b · t` (WGSL's definition, `Color.mixR`; GAPS.md 35);
* `max(a, b)` as `FExpr.max` (`a < b ? b : a`, WGSL's definition with `<`), also for two variables,
  where it is not IEEE 754 `maxNum` on a NaN (GAPS.md 37, 44); `clamp(x, lo, hi)` as `FExpr.clamp`;
* `sqrt` and `/` as the IR's `sqrt` and `div`.

The nested `max` of `w` is evaluated in the original's order, each `max` bound by a declaration
(`FExpr.max` prints its operands twice). `pg_film` (it needs `tanh`, which the IR does not have)
and the other functions of the file are not ported.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Pigment

open Evidentc Evidentc.Ir

section Reading

variable {F : Type} (ops : Binary32Ops F)

def d (k : Nat × Nat) : F := ops.ofDecimal k.1 k.2

/-- `FExpr.clamp x lo hi`: `hi` if `hi < x`, otherwise `lo` if `x < lo`, otherwise `x`. -/
def clampR (x lo hi : F) : F := if ops.lt hi x then hi else if ops.lt x lo then lo else x

/-- `pg_ks` of one channel: `(1 - c) (1 - c) / (2 c)` with `c = clamp(r, 0.005, 0.995)`. -/
def ksR (r : F) : F :=
  let c := clampR ops r (d ops (5, 3)) (d ops (995, 3))
  let u := ops.sub (Color.one ops) c
  ops.div (ops.mul u u) (ops.mul (ops.ofDecimal 2 0) c)

/-- The reflectance of a ratio `k`: `(1 + k) - sqrt(k k + 2 k)`. -/
def reflR (k : F) : F :=
  ops.sub (ops.add (Color.one ops) k) (ops.sqrt (ops.add (ops.mul k k) (ops.mul (ops.ofDecimal 2 0) k)))

/-- `w = max(1, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b)))`. -/
def scaleR (ar ag ab br bg bb : F) : F :=
  Brush.maxR ops (Color.one ops)
    (Brush.maxR ops (Brush.maxR ops (Brush.maxR ops ar ag) (Brush.maxR ops ab br)) (Brush.maxR ops bg bb))

/-- One channel of `pg_km`, from the channel `x` of `a`, `y` of `b`, `t` and the scale `w`. -/
def kmChannel (x y t w : F) : F :=
  ops.mul (reflR ops (Color.mixR ops (ksR ops (ops.div x w)) (ksR ops (ops.div y w)) t)) w

def kmR (ar ag ab br bg bb t : F) : F := kmChannel ops ar br t (scaleR ops ar ag ab br bg bb)
def kmG (ar ag ab br bg bb t : F) : F := kmChannel ops ag bg t (scaleR ops ar ag ab br bg bb)
def kmB (ar ag ab br bg bb t : F) : F := kmChannel ops ab bb t (scaleR ops ar ag ab br bg bb)

/-- `pg_body` of one channel: `reflR (k / max(s, 1e-4))`. -/
def bodyR (k s : F) : F := reflR ops (ops.div k (Brush.maxR ops s (d ops (1, 4))))

end Reading

section Programs

open Color (v l lit1 mixE)

/-- The declarations of `pg_ks` of the variable `x`, prefixed with `p`, the result in `{p}ks`. -/
def ksDecls (p x : String) : List (String × FExpr) :=
  [(s!"{p}c", FExpr.clamp (v x) (l (5, 3)) (l (995, 3))),
   (s!"{p}u", .sub lit1 (v s!"{p}c")),
   (s!"{p}ks", .div (.mul (v s!"{p}u") (v s!"{p}u")) (.mul (.lit 2 0) (v s!"{p}c")))]

/-- `(1 + k) - sqrt(k k + 2 k)` of the variable `k`. -/
def reflE (k : String) : FExpr :=
  .sub (.add lit1 (v k)) (.sqrt (.add (.mul (v k) (v k)) (.mul (.lit 2 0) (v k))))

def ksProgram : F32Program := ⟨[("r", .f32)], [], ksDecls "" "r", v "ks"⟩

def kmParams : List (String × Ty) :=
  [("a_r", .f32), ("a_g", .f32), ("a_b", .f32), ("b_r", .f32), ("b_g", .f32), ("b_b", .f32),
   ("t", .f32)]

/-- `pg_km` of the channel whose inputs are `x` (of `a`) and `y` (of `b`). -/
def kmProgram (x y : String) : F32Program :=
  ⟨kmParams, [],
   [("m1", FExpr.max (v "a_r") (v "a_g")),
    ("m2", FExpr.max (v "a_b") (v "b_r")),
    ("m3", FExpr.max (v "m1") (v "m2")),
    ("m4", FExpr.max (v "b_g") (v "b_b")),
    ("m5", FExpr.max (v "m3") (v "m4")),
    ("w", FExpr.max lit1 (v "m5"))] ++
   [("a_x", .div (v x) (v "w"))] ++ ksDecls "a_" "a_x" ++
   [("b_y", .div (v y) (v "w"))] ++ ksDecls "b_" "b_y" ++
   [("k", mixE (v "a_ks") (v "b_ks") (v "t"))],
   .mul (reflE "k") (v "w")⟩

def kmRProgram : F32Program := kmProgram "a_r" "b_r"
def kmGProgram : F32Program := kmProgram "a_g" "b_g"
def kmBProgram : F32Program := kmProgram "a_b" "b_b"

def bodyProgram : F32Program :=
  ⟨[("k", .f32), ("s", .f32)], [],
   [("q", .div (v "k") (FExpr.max (v "s") (l (1, 4))))],
   reflE "q"⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("pg_ks", ksProgram), ("pg_km_r", kmRProgram), ("pg_km_g", kmGProgram),
   ("pg_km_b", kmBProgram), ("pg_body", bodyProgram)]

end Programs

theorem programs_checked : programs.all (fun p => p.2.checked) = true := by decide +kernel

theorem program_checked {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    p.checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this (n, p) h

section Eval

variable {F : Type} (ops : Binary32Ops F)

theorem ksProgram_evalWith (r : F) : ksProgram.evalWith ops [.inr r] = some (ksR ops r) := rfl

theorem kmRProgram_evalWith (ar ag ab br bg bb t : F) :
    kmRProgram.evalWith ops [.inr ar, .inr ag, .inr ab, .inr br, .inr bg, .inr bb, .inr t] =
      some (kmR ops ar ag ab br bg bb t) := rfl
theorem kmGProgram_evalWith (ar ag ab br bg bb t : F) :
    kmGProgram.evalWith ops [.inr ar, .inr ag, .inr ab, .inr br, .inr bg, .inr bb, .inr t] =
      some (kmG ops ar ag ab br bg bb t) := rfl
theorem kmBProgram_evalWith (ar ag ab br bg bb t : F) :
    kmBProgram.evalWith ops [.inr ar, .inr ag, .inr ab, .inr br, .inr bg, .inr bb, .inr t] =
      some (kmB ops ar ag ab br bg bb t) := rfl

theorem bodyProgram_evalWith (k s : F) :
    bodyProgram.evalWith ops [.inr k, .inr s] = some (bodyR ops k s) := rfl

end Eval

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

/-! ## The scale `w` on an unordered channel (GAPS.md 44) -/

/-- Claim `scale_of_unordered_first`: if `a.r` compares false with every value (a NaN on
`Binary32.rne`), `w` is `1` whatever the other five channels are, so the other channels are
mixed as if no channel were above 1. Every interface. -/
theorem scale_of_unordered_first {F : Type} (ops : Binary32Ops F) (ar ag ab br bg bb : F)
    (h : ∀ y, ops.lt ar y = false ∧ ops.lt y ar = false) :
    scaleR ops ar ag ab br bg bb = Color.one ops := by
  simp [scaleR, Brush.maxR, (h _).1, (h _).2]

/-- Claim `scale_of_unordered_last`: if `b.b` compares false with every value, it is skipped:
`w` is the scale of the other five channels. Every interface. With `scale_of_unordered_first`, a
NaN in one channel gives different scales depending on its place, where IEEE 754 `maxNum` would
skip it in every place. -/
theorem scale_of_unordered_last {F : Type} (ops : Binary32Ops F) (ar ag ab br bg bb : F)
    (h : ∀ y, ops.lt bb y = false ∧ ops.lt y bb = false) :
    scaleR ops ar ag ab br bg bb =
      Brush.maxR ops (Color.one ops)
        (Brush.maxR ops (Brush.maxR ops (Brush.maxR ops ar ag) (Brush.maxR ops ab br)) bg) := by
  unfold scaleR
  rw [show Brush.maxR ops bg bb = bg by simp [Brush.maxR, (h bg).2]]

end KoukanEvident.Pigment
