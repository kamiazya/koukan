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

`pg_km_stable_r`, `_g`, `_b` and `pg_body_stable` are not in the original: they are `pg_km` and
`pg_body` with the reflectance written `q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q (q + 2)))`
(`reflStableR`, one `FExpr.selectLt`), which does not cancel at large `q` the way
`(1 + q) - sqrt(q q + 2 q)` does (`stable_counterexample`). The guard needs no NaN or infinity
test: `q < 0` is false on a NaN and on `±0`, and the division gives `+0` at `+inf`
(`stable_edges`).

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

/-- The stable reflectance of a ratio `q`: `sqrt(q)` if `q < 0`, otherwise
`1 / ((1 + q) + sqrt(q (q + 2)))`. -/
def reflStableR (q : F) : F :=
  if ops.lt q (Brush.zero ops) then ops.sqrt q
  else ops.div (Color.one ops)
    (ops.add (ops.add (Color.one ops) q) (ops.sqrt (ops.mul q (ops.add q (ops.ofDecimal 2 0)))))

/-- One channel of `pg_km_stable`: `kmChannel` with `reflStableR` in place of `reflR`. -/
def kmStableChannel (x y t w : F) : F :=
  ops.mul (reflStableR ops (Color.mixR ops (ksR ops (ops.div x w)) (ksR ops (ops.div y w)) t)) w

def kmStableR (ar ag ab br bg bb t : F) : F := kmStableChannel ops ar br t (scaleR ops ar ag ab br bg bb)
def kmStableG (ar ag ab br bg bb t : F) : F := kmStableChannel ops ag bg t (scaleR ops ar ag ab br bg bb)
def kmStableB (ar ag ab br bg bb t : F) : F := kmStableChannel ops ab bb t (scaleR ops ar ag ab br bg bb)

/-- `pg_body_stable` of one channel: `reflStableR (k / max(s, 1e-4))`. -/
def bodyStableR (k s : F) : F := reflStableR ops (ops.div k (Brush.maxR ops s (d ops (1, 4))))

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

/-- The declarations of `pg_km` of the channel whose inputs are `x` (of `a`) and `y` (of `b`), up
to the mixed ratio `k`. -/
def kmDecls (x y : String) : List (String × FExpr) :=
   [("m1", FExpr.max (v "a_r") (v "a_g")),
    ("m2", FExpr.max (v "a_b") (v "b_r")),
    ("m3", FExpr.max (v "m1") (v "m2")),
    ("m4", FExpr.max (v "b_g") (v "b_b")),
    ("m5", FExpr.max (v "m3") (v "m4")),
    ("w", FExpr.max lit1 (v "m5"))] ++
   [("a_x", .div (v x) (v "w"))] ++ ksDecls "a_" "a_x" ++
   [("b_y", .div (v y) (v "w"))] ++ ksDecls "b_" "b_y" ++
   [("k", mixE (v "a_ks") (v "b_ks") (v "t"))]

/-- `pg_km` of the channel whose inputs are `x` (of `a`) and `y` (of `b`). -/
def kmProgram (x y : String) : F32Program := ⟨kmParams, [], kmDecls x y, .mul (reflE "k") (v "w")⟩

def kmRProgram : F32Program := kmProgram "a_r" "b_r"
def kmGProgram : F32Program := kmProgram "a_g" "b_g"
def kmBProgram : F32Program := kmProgram "a_b" "b_b"

def bodyProgram : F32Program :=
  ⟨[("k", .f32), ("s", .f32)], [],
   [("q", .div (v "k") (FExpr.max (v "s") (l (1, 4))))],
   reflE "q"⟩

/-- `q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q (q + 2)))` of the variable `q`. -/
def reflStableE (q : String) : FExpr :=
  .selectLt (v q) (.lit 0 0) (.sqrt (v q))
    (.div lit1 (.add (.add lit1 (v q)) (.sqrt (.mul (v q) (.add (v q) (.lit 2 0))))))

/-- `pg_km_stable` of the channel whose inputs are `x` (of `a`) and `y` (of `b`). -/
def kmStableProgram (x y : String) : F32Program :=
  ⟨kmParams, [], kmDecls x y, .mul (reflStableE "k") (v "w")⟩

def kmStableRProgram : F32Program := kmStableProgram "a_r" "b_r"
def kmStableGProgram : F32Program := kmStableProgram "a_g" "b_g"
def kmStableBProgram : F32Program := kmStableProgram "a_b" "b_b"

def bodyStableProgram : F32Program :=
  ⟨[("k", .f32), ("s", .f32)], [],
   [("q", .div (v "k") (FExpr.max (v "s") (l (1, 4))))],
   reflStableE "q"⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("pg_ks", ksProgram), ("pg_km_r", kmRProgram), ("pg_km_g", kmGProgram),
   ("pg_km_b", kmBProgram), ("pg_body", bodyProgram),
   ("pg_km_stable_r", kmStableRProgram), ("pg_km_stable_g", kmStableGProgram),
   ("pg_km_stable_b", kmStableBProgram), ("pg_body_stable", bodyStableProgram)]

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

theorem kmStableRProgram_evalWith (ar ag ab br bg bb t : F) :
    kmStableRProgram.evalWith ops [.inr ar, .inr ag, .inr ab, .inr br, .inr bg, .inr bb, .inr t] =
      some (kmStableR ops ar ag ab br bg bb t) := rfl
theorem kmStableGProgram_evalWith (ar ag ab br bg bb t : F) :
    kmStableGProgram.evalWith ops [.inr ar, .inr ag, .inr ab, .inr br, .inr bg, .inr bb, .inr t] =
      some (kmStableG ops ar ag ab br bg bb t) := rfl
theorem kmStableBProgram_evalWith (ar ag ab br bg bb t : F) :
    kmStableBProgram.evalWith ops [.inr ar, .inr ag, .inr ab, .inr br, .inr bg, .inr bb, .inr t] =
      some (kmStableB ops ar ag ab br bg bb t) := rfl

theorem bodyStableProgram_evalWith (k s : F) :
    bodyStableProgram.evalWith ops [.inr k, .inr s] = some (bodyStableR ops k s) := rfl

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

/-! ## The stable reflectance under `Binary32.rne` -/

/-- Claim `stable_edges`: under `Binary32.rne`, `reflStableR` gives `+0` at `+inf`, `1` at `+0`
and at `-0`, and a NaN at a NaN, at `-1`, at the negative number nearest zero and at `-inf`
(`decide +kernel`). -/
theorem stable_edges :
    reflStableR Binary32.rne 0x7F800000 = 0 ∧
    reflStableR Binary32.rne 0 = 0x3F800000 ∧
    reflStableR Binary32.rne 0x80000000 = 0x3F800000 ∧
    Binary32.isNaN (reflStableR Binary32.rne 0x7FC00000) = true ∧
    Binary32.isNaN (reflStableR Binary32.rne 0xBF800000) = true ∧
    Binary32.isNaN (reflStableR Binary32.rne 0x80000001) = true ∧
    Binary32.isNaN (reflStableR Binary32.rne 0xFF800000) = true := by
  decide +kernel

/-- Claim `stable_counterexample`: at `k = 0x41159B1B` (9.350367546081543) and
`s = 0x37E54FBE` (2.733606015681289e-05), `q` is `0x47B69FD7` (93503.68), `pg_body` gives
`-0.0078125` and `pg_body_stable` `0x36B36D2E` (5.347326e-06) under `Binary32.rne`
(`decide +kernel`). -/
theorem stable_counterexample :
    Binary32.rne.div 0x41159B1B (Brush.maxR Binary32.rne 0x37E54FBE (d Binary32.rne (1, 4))) =
      0x47B69FD7 ∧
    bodyR Binary32.rne 0x41159B1B 0x37E54FBE = 0xBC000000 ∧
    bodyStableR Binary32.rne 0x41159B1B 0x37E54FBE = 0x36B36D2E := by
  decide +kernel

end KoukanEvident.Pigment
