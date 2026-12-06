import KoukanEvident.Brush
import KoukanEvident.Color

/-!
# The reflection of sky and cloud on a pond seen from above (koukan-art `impression.wgsl`)

The "envelope" technique of the impressionist painting styles paints still water seen from
above with the colours of the sky and the clouds it reflects. The original
(the pond function of koukan-art's `impression.wgsl`; a hand copy of its arithmetic is
`crate/tests/pond_original.wgsl`) first reads a texture to decide whether the pixel is under
water and whether the top centre of the frame is sky, and returns the colour unchanged if not.
Otherwise it computes, with `c` the colour, `p` the position scaled to a reference height, `pond`
two fields of a parameter struct (`pond.x` the weight of the reflection, `pond.y` the size of
the clouds) and `night` the night weight:

```
lab   = oklab(max(c, 0))
cloud = smoothstep(0.45, 0.75, value_noise(p / (pond.y, 0.45 pond.y) + 911))
water = (clamp(lab.L + 0.12, 0.35, 0.7), 0.012, -0.07)
sky   = (0.86, 0.025, 0.012)
refl  = mix(water, sky, cloud)
out   = max(from_oklab(mix(lab, refl, pond.x (1 - 0.6 night))), 0)
```

Only this arithmetic is modelled. The texture reads (`textureDimensions`, `bundle_at`, `kind_of`,
`sb_base`, `sb_under`) and the decision they feed stay with the caller, which calls the generated
functions only where the original applies the reflection. `pond.x`, `pond.y` (which the library
does not set), `night` (a uniform in the original) and `p` are arguments.

Everything is `f32` arithmetic on scalars (`Evidentc.Ir.F32Program`), with one rounding per
literal and operation. The IR's programs return one value (GAPS.md 31), so there is one program
per output component (`envelope_pond_r`, `_g`, `_b`), each recomputing the whole colour: three
cube roots, the noise and the three OKLab components. The parts are those of the existing
models, spliced, not copied:

* `oklab` and `from_oklab` are `KoukanEvident.Color`'s (with its cube root in place of
  `pow(x, 1/3)`, GAPS.md 30, and subtractions for the negative coefficients, GAPS.md 32);
* `value_noise` is `Color.noiseDecls` (with the IR's `floor`, GAPS.md 29);
* `smoothstep` with literal edges and `clamp(x, 0, 1)` are `Brush.cubicR` and `Brush.clamp01`
  (GAPS.md 35); `0.75 - 0.45` reads `0.45` from a declaration, as the brush stroke does with
  `1 - 0.6`, since the IR rejects arithmetic on literals alone;
* `clamp(x, 0.35, 0.7)` is `FExpr.clamp` (`clampR` below) and `mix` is `Color.mixR`;
* the literal `-0.07` is the IR's negation of `0.07`, declared once.

The outer `max(·, 0)` is kept, although `from_oklab` already ends with one.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.EnvelopePond

open Evidentc Evidentc.Ir

section Reading

variable {F : Type} (ops : Binary32Ops F)

def d (k : Nat × Nat) : F := ops.ofDecimal k.1 k.2

/-- `FExpr.clamp x lo hi`: `hi` if `hi < x`, otherwise `lo` if `x < lo`, otherwise `x`. -/
def clampR (x lo hi : F) : F := if ops.lt hi x then hi else if ops.lt x lo then lo else x

/-- The colour in OKLab after the reflection is mixed in: `mix(lab, refl, pond.x (1 - 0.6 night))`. -/
def mixedLab (cr cg cb px py pondX pondY night : F) : F × F × F :=
  let r := Color.maxZero ops cr
  let g := Color.maxZero ops cg
  let b := Color.maxZero ops cb
  let labL := Color.oklabL ops r g b
  let labA := Color.oklabA ops r g b
  let labB := Color.oklabB ops r g b
  let nz := Color.noiseR ops (ops.add (ops.div px pondY) (d ops (911, 0)))
    (ops.add (ops.div py (ops.mul (d ops (45, 2)) pondY)) (d ops (911, 0)))
  let cloud := Brush.cubicR ops (Brush.clamp01 ops
    (ops.div (ops.sub nz (d ops (45, 2))) (ops.sub (d ops (75, 2)) (d ops (45, 2)))))
  let wl := clampR ops (ops.add labL (d ops (12, 2))) (d ops (35, 2)) (d ops (7, 1))
  let reflL := Color.mixR ops wl (d ops (86, 2)) cloud
  let reflA := Color.mixR ops (d ops (12, 3)) (d ops (25, 3)) cloud
  let reflB := Color.mixR ops (ops.neg (d ops (7, 2))) (d ops (12, 3)) cloud
  let w := ops.mul pondX (ops.sub (Color.one ops) (ops.mul (d ops (6, 1)) night))
  (Color.mixR ops labL reflL w, Color.mixR ops labA reflA w, Color.mixR ops labB reflB w)

/-- The red of `max(from_oklab(mixedLab), 0)`. -/
def pondR (cr cg cb px py pondX pondY night : F) : F :=
  let m := mixedLab ops cr cg cb px py pondX pondY night
  Color.maxZero ops (Color.fromOklabR ops m.1 m.2.1 m.2.2)

def pondG (cr cg cb px py pondX pondY night : F) : F :=
  let m := mixedLab ops cr cg cb px py pondX pondY night
  Color.maxZero ops (Color.fromOklabG ops m.1 m.2.1 m.2.2)

def pondB (cr cg cb px py pondX pondY night : F) : F :=
  let m := mixedLab ops cr cg cb px py pondX pondY night
  Color.maxZero ops (Color.fromOklabB ops m.1 m.2.1 m.2.2)

end Reading

section Programs

open Color (v l lit0 lit1 maxZeroE mixE)

def params : List (String × Ty) :=
  [("cr", .f32), ("cg", .f32), ("cb", .f32), ("px", .f32), ("py", .f32), ("pond_x", .f32),
   ("pond_y", .f32), ("night", .f32)]

/-- The declarations up to the mixed colour `ol`, `oa`, `ob` and its `from_oklab` cubes. -/
def decls : List (String × FExpr) :=
  [("r", maxZeroE (v "cr")), ("g", maxZeroE (v "cg")), ("b", maxZeroE (v "cb"))] ++
  Color.oklabDecls ++
  [("lab_l", Color.oklabLProgram.result), ("lab_a", Color.oklabAProgram.result),
   ("lab_b", Color.oklabBProgram.result),
   ("sy", .mul (l (45, 2)) (v "pond_y")),
   ("nx", .add (.div (v "px") (v "pond_y")) (l (911, 0))),
   ("ny", .add (.div (v "py") (v "sy")) (l (911, 0)))] ++
  Color.noiseDecls "n_" "nx" "ny" ++
  [("nz", Color.noiseResult "n_"),
   ("e045", l (45, 2)),
   ("cq", .div (.sub (v "nz") (v "e045")) (.sub (l (75, 2)) (v "e045"))),
   ("cu", FExpr.clamp (v "cq") lit0 lit1),
   ("cloud", Brush.cubicE "cu"),
   ("wl", FExpr.clamp (.add (v "lab_l") (l (12, 2))) (l (35, 2)) (l (7, 1))),
   ("refl_l", mixE (v "wl") (l (86, 2)) (v "cloud")),
   ("refl_a", mixE (l (12, 3)) (l (25, 3)) (v "cloud")),
   ("wb", .neg (l (7, 2))),
   ("refl_b", mixE (v "wb") (l (12, 3)) (v "cloud")),
   ("w", .mul (v "pond_x") (.sub lit1 (.mul (l (6, 1)) (v "night")))),
   ("ol", mixE (v "lab_l") (v "refl_l") (v "w")),
   ("oa", mixE (v "lab_a") (v "refl_a") (v "w")),
   ("ob", mixE (v "lab_b") (v "refl_b") (v "w"))] ++
  Color.fromOklabDeclsOf (v "ol") (v "oa") (v "ob")

def program (lin : FExpr) : F32Program :=
  ⟨params, [], decls ++ [("lin", lin), ("fo", maxZeroE (v "lin"))], maxZeroE (v "fo")⟩

def rProgram : F32Program := program Color.fromOklabRLin
def gProgram : F32Program := program Color.fromOklabGLin
def bProgram : F32Program := program Color.fromOklabBLin

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("envelope_pond_r", rProgram), ("envelope_pond_g", gProgram), ("envelope_pond_b", bProgram)]

end Programs

theorem programs_checked : programs.all (fun p => p.2.checked) = true := by decide +kernel

theorem program_checked {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    p.checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this (n, p) h

section Eval

variable {F : Type} (ops : Binary32Ops F)

set_option maxRecDepth 100000

theorem rProgram_evalWith (cr cg cb px py pondX pondY night : F) :
    rProgram.evalWith ops [.inr cr, .inr cg, .inr cb, .inr px, .inr py, .inr pondX, .inr pondY, .inr night] =
      some (pondR ops cr cg cb px py pondX pondY night) := rfl
theorem gProgram_evalWith (cr cg cb px py pondX pondY night : F) :
    gProgram.evalWith ops [.inr cr, .inr cg, .inr cb, .inr px, .inr py, .inr pondX, .inr pondY, .inr night] =
      some (pondG ops cr cg cb px py pondX pondY night) := rfl
theorem bProgram_evalWith (cr cg cb px py pondX pondY night : F) :
    bProgram.evalWith ops [.inr cr, .inr cg, .inr cb, .inr px, .inr py, .inr pondX, .inr pondY, .inr night] =
      some (pondB ops cr cg cb px py pondX pondY night) := rfl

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

/-! ## Properties -/

/-- Claim `not_negative`: no component is below `0` (it may be `-0` or a NaN), for every input
and every interface on which `0 < 0` is false (`Binary32.rne` is one, `Color.rne_zero_not_lt`). -/
theorem not_negative {F : Type} (ops : Binary32Ops F) (h0 : ops.lt (Color.zero ops) (Color.zero ops) = false)
    (cr cg cb px py pondX pondY night : F) :
    ops.lt (pondR ops cr cg cb px py pondX pondY night) (Color.zero ops) = false ∧
    ops.lt (pondG ops cr cg cb px py pondX pondY night) (Color.zero ops) = false ∧
    ops.lt (pondB ops cr cg cb px py pondX pondY night) (Color.zero ops) = false :=
  ⟨Color.maxZero_not_lt ops h0 _, Color.maxZero_not_lt ops h0 _, Color.maxZero_not_lt ops h0 _⟩

/-- Claim `zero_weight`: under `Binary32.rne`, with `pond.x = 0` the result is
`from_oklab(oklab(c))`, the colour's own round trip, for `c` in `{0, 1/4, ..., 1}³`,
`p` in `{(0, 0), (37, 123)}`, `pond.y` in `{1, 8}` and `night` in `{0, 1}` (`native_decide`;
1000 points, three components each). -/
theorem zero_weight :
    (List.range 5).all (fun i => (List.range 5).all fun j => (List.range 5).all fun k =>
      [(0, 0), (37, 123)].all fun (x, y) => [1, 8].all fun s => [0, 1].all fun t =>
        let o := Binary32.rne
        let (r, g, b) := (Brush.frac i 2, Brush.frac j 2, Brush.frac k 2)
        let (px, py, ps, nt) := (o.ofDecimal x 0, o.ofDecimal y 0, o.ofDecimal s 0, o.ofDecimal t 0)
        let (L, A, B) := (Color.oklabL o r g b, Color.oklabA o r g b, Color.oklabB o r g b)
        pondR o r g b px py 0 ps nt == Color.fromOklabR o L A B &&
        pondG o r g b px py 0 ps nt == Color.fromOklabG o L A B &&
        pondB o r g b px py 0 ps nt == Color.fromOklabB o L A B) = true := by
  native_decide

end KoukanEvident.EnvelopePond
