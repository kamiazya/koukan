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

The port adds one guard (koukan #33): `pond.y` is divided by, and the original gives a NaN in
every component for `pond.y = ±0` and tiny positive values (`1e-38`), even with the weight
`pond.x = 0`. No range of `pond.y` is written down in the original or here (the field belongs to
a parameter struct that the library does not set; the tests use `[0.5, 64]`), so the port floors
it: `pond.y` becomes `0.001` where `0 ≤ pond.y < 0.001` or `pond.y` is a NaN, and is unchanged
otherwise, so on `[0.5, 64]` (and every `pond.y` above `0.001`) no bit changes
(`pond_kept_of_le_half`), and a negative `pond.y` keeps its earlier value, a NaN included
(`floorY_of_kept`).

Only this arithmetic is modelled. The texture reads (`textureDimensions`, `bundle_at`, `kind_of`,
`sb_base`, `sb_under`) and the decision they feed stay with the caller, which calls the generated
functions only where the original applies the reflection. `pond.x`, `pond.y` (which the library
does not set), `night` (a uniform in the original) and `p` are arguments.

Everything is `f32` arithmetic on scalars (`Evidentc.Ir.F32Program`), with one rounding per
literal and operation. An `F32Program` returns one value (GAPS.md 31), so there is one program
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

/-- The size of the clouds `pond.y` after its floor (koukan #33): `pond.y` where `0.001 < pond.y`
or `pond.y < 0`, and `0.001` otherwise, that is for `0 ≤ pond.y < 0.001` (`-0` included) and a
NaN. The original divides by `pond.y` unguarded, so `±0` and tiny positive values give a NaN in
every component; a negative `pond.y` keeps the value it had. -/
def floorY (y : F) : F :=
  if ops.lt (d ops (1, 3)) y then y else if ops.lt y (ops.ofDecimal 0 0) then y else d ops (1, 3)

/-- The colour in OKLab after the reflection is mixed in: `mix(lab, refl, pond.x (1 - 0.6 night))`,
with `pond.y` as given (the reading of the original). -/
def mixedLabAt (cr cg cb px py pondX pondY night : F) : F × F × F :=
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

/-- The mixed colour of the port: `mixedLabAt` with `pond.y` after `floorY`. -/
def mixedLab (cr cg cb px py pondX pondY night : F) : F × F × F :=
  mixedLabAt ops cr cg cb px py pondX (floorY ops pondY) night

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
   ("ys", .selectLt (l (1, 3)) (v "pond_y") (v "pond_y")
      (.selectLt (v "pond_y") lit0 (v "pond_y") (l (1, 3)))),
   ("sy", .mul (l (45, 2)) (v "ys")),
   ("nx", .add (.div (v "px") (v "ys")) (l (911, 0))),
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

/-! ## The floor of `pond.y` -/

section Floor

variable {F : Type} (ops : Binary32Ops F)

/-- Where `0.001 < pond.y` or `pond.y < 0`, the floor changes nothing, over every binary32
interface. -/
theorem floorY_of_kept (y : F)
    (h : ops.lt (d ops (1, 3)) y = true ∨ ops.lt y (ops.ofDecimal 0 0) = true) :
    floorY ops y = y := by
  rcases h with h | h
  · simp [floorY, h]
  · cases h1 : ops.lt (d ops (1, 3)) y <;> simp [floorY, h, h1]

/-- Where neither holds, `pond.y` becomes `0.001`, over every binary32 interface. -/
theorem floorY_of_low (y : F) (h1 : ops.lt (d ops (1, 3)) y = false)
    (h2 : ops.lt y (ops.ofDecimal 0 0) = false) :
    floorY ops y = d ops (1, 3) := by
  simp [floorY, h1, h2]

end Floor

/-- The three components of the port, as a triple. -/
def pond (o : Binary32Ops (BitVec 32)) (cr cg cb px py pondX pondY night : BitVec 32) :
    BitVec 32 × BitVec 32 × BitVec 32 :=
  (pondR o cr cg cb px py pondX pondY night, pondG o cr cg cb px py pondX pondY night,
    pondB o cr cg cb px py pondX pondY night)

/-- The same from `mixedLabAt`, the reading of the original with `pond.y` as given. -/
def pondAt (o : Binary32Ops (BitVec 32)) (cr cg cb px py pondX pondY night : BitVec 32) :
    BitVec 32 × BitVec 32 × BitVec 32 :=
  let m := mixedLabAt o cr cg cb px py pondX pondY night
  (Color.maxZero o (Color.fromOklabR o m.1 m.2.1 m.2.2),
    Color.maxZero o (Color.fromOklabG o m.1 m.2.1 m.2.2),
    Color.maxZero o (Color.fromOklabB o m.1 m.2.1 m.2.2))

theorem pond_of_floorY (o : Binary32Ops (BitVec 32)) (cr cg cb px py pondX pondY night : BitVec 32) :
    pond o cr cg cb px py pondX pondY night = pondAt o cr cg cb px py pondX (floorY o pondY) night :=
  rfl

/-- `<` is asymmetric. -/
theorem lt_asymm {x y : BitVec 32} (h : Binary32.lt x y = true) : Binary32.lt y x = false := by
  simp only [Binary32.lt, Bool.and_eq_true, Bool.not_eq_true', decide_eq_true_eq] at h
  simp only [Binary32.lt, h.1.1, h.1.2, Bool.not_false, Bool.true_and, decide_eq_false_iff_not]
  omega

/-- Claim `floor_unchanged_from_half`: under `Binary32.rne`, for every `pond.y` with
`0.5 ≤ pond.y` (IEEE 754 `compareQuietLessEqual`, so not a NaN; the tests' `[0.5, 64]` among
them) the three components are those of the reading without the floor, bit for bit. -/
theorem pond_kept_of_le_half (cr cg cb px py pondX pondY night : BitVec 32)
    (h : Binary32.le 0x3F000000 pondY = true) :
    pond Binary32.rne cr cg cb px py pondX pondY night =
      pondAt Binary32.rne cr cg cb px py pondX pondY night := by
  rw [pond_of_floorY, floorY_of_kept]
  left
  have hd : Binary32.lt (d Binary32.rne (1, 3)) 0x3F000000 = true := by decide
  simp only [Binary32.le, Bool.and_eq_true, Bool.not_eq_true', decide_eq_true_eq] at h
  simp only [Binary32.lt, Bool.and_eq_true, Bool.not_eq_true', decide_eq_true_eq] at hd
  show Binary32.lt (d Binary32.rne (1, 3)) pondY = true
  simp only [Binary32.lt, hd.1.1, h.1.2, Bool.not_false, Bool.true_and, decide_eq_true_eq]
  omega

/-- Claim `floor_negative_unchanged`: under `Binary32.rne`, for every `pond.y < 0` (a negative
number or `-inf`) the components are those of the reading without the floor (a NaN where it
gives one). -/
theorem pond_kept_of_neg (cr cg cb px py pondX pondY night : BitVec 32)
    (h : Binary32.lt pondY 0 = true) :
    pond Binary32.rne cr cg cb px py pondX pondY night =
      pondAt Binary32.rne cr cg cb px py pondX pondY night := by
  rw [pond_of_floorY, floorY_of_kept]
  right
  rw [show Binary32.rne.ofDecimal 0 0 = 0 by decide]
  exact h

/-- `floorY` keeps `0.001` itself. -/
theorem floorY_floor : floorY Binary32.rne (d Binary32.rne (1, 3)) = d Binary32.rne (1, 3) :=
  floorY_of_low _ _ (by decide) (by decide)

/-- Claim `floor_low`: under `Binary32.rne`, for every `pond.y` with `0 ≤ pond.y < 0.001` (`±0`,
the subnormal numbers, `1e-38`, up to the `f32` below `0.001`) the three components are those at
`pond.y = 0.001`, bit for bit. -/
theorem pond_floor_of_low (cr cg cb px py pondX pondY night : BitVec 32)
    (h0 : Binary32.le 0 pondY = true) (h1 : Binary32.lt pondY (d Binary32.rne (1, 3)) = true) :
    pond Binary32.rne cr cg cb px py pondX pondY night =
      pond Binary32.rne cr cg cb px py pondX (d Binary32.rne (1, 3)) night := by
  rw [pond_of_floorY, pond_of_floorY, floorY_floor, floorY_of_low _ _ (lt_asymm h1)]
  rw [show Binary32.rne.ofDecimal 0 0 = 0 by decide]
  rw [Binary32.le_eq_not_lt] at h0
  simp only [Bool.and_eq_true, Bool.not_eq_true'] at h0
  exact h0.2

/-- Claim `floor_nan`: under `Binary32.rne`, a NaN `pond.y` gives the components at
`pond.y = 0.001`, bit for bit. -/
theorem pond_floor_of_nan (cr cg cb px py pondX pondY night : BitVec 32)
    (h : Binary32.isNaN pondY = true) :
    pond Binary32.rne cr cg cb px py pondX pondY night =
      pond Binary32.rne cr cg cb px py pondX (d Binary32.rne (1, 3)) night := by
  rw [pond_of_floorY, pond_of_floorY, floorY_floor,
    floorY_of_low _ _ (Binary32.lt_of_isNaN_right _ h) (Binary32.lt_of_isNaN_left h _)]

end KoukanEvident.EnvelopePond
