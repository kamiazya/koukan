import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower

/-!
# Colour grading: white balance and vignette parameters (koukan-art `grading.rs`)

The original (a hand copy is `crates/original/koukan-art/src/grading.rs`) is Rust on glam and
derives from Google Filament 1.77 (`ColorGrading.cpp` and `ColorSpaceUtils.h`, Copyright (C) 2020
The Android Open Source Project; `PostProcessManager.cpp`, Copyright (C) 2016 The Android Open
Source Project; `inline_vignette.fs`; Apache License 2.0). Ported:

* `grading_in(temperature)`: the 3×3 matrix from linear sRGB into the working space (linear
  Rec. 2020) with a white balance by CIECAT16 (von Kries): the D-series chromaticity of the white
  for the temperature, its LMS, and the product
  `XYZ_TO_REC2020 · CIECAT16_TO_XYZ · diag(D65_LMS / lms) · XYZ_TO_CIECAT16 · REC2020_TO_XYZ ·
  XYZ_TO_REC2020 · SRGB_TO_XYZ`, evaluated left to right as the original does;
* `grading_out()`: `XYZ_TO_SRGB · REC2020_TO_XYZ`;
* `white_balance(temperature) = grading_out() · grading_in(temperature)`;
* `vignette_parameters(v, width, height)`: the shader parameters mid point, radius and aspect
  (the fourth is the feather, unchanged).

Not ported: `vignette_at` (it raises to the powers `params.y` and `5 params.w`, and the IR has
no real power, GAPS.md 30) and the constant `LUMINANCE_REC2020` (no arithmetic).

One function per matrix entry (`grading_in_ij`, `grading_out_ij`, `white_balance_ij`, row `i`,
column `j`) and one per vignette parameter, each recomputing what it shares (GAPS.md 31). The
arithmetic of glam 0.33 is kept: `Mat3 · Vec3` is `(c₀ x + c₁ y) + c₂ z` over the columns `cₖ`,
`Mat3 · Mat3` is that per column, `Mat3::from_diagonal` puts literal zeros off the diagonal (and
they are multiplied, as in the original), `Vec3 / Vec3` divides per component. Rust's
`f32::max` and `f32::min` of a value and a literal are written as one comparison that returns the
literal on a NaN (`k.max(0)` as `(0 < k) ? k : 0`), and `f32::clamp(-1, 1)` as `FExpr.clamp`;
both agree with Rust on every input but, possibly, the sign of a zero, which does not reach the
results here (`x` subtracts the products with `0.066` and `0.0214`). The `u32` maximum
`height.max(1)` is a `u32` select.

A negative literal `-c` is the IR's negation of the literal, declared once (`f10 = -0.6666738`),
as Rust reads it. One rewrite forced by the IR, exact: arithmetic on literals alone (the constant
matrix products, `3.0 - 2.2`) reads the literals through declarations, because the IR rejects
`+`, `-`, `*` and `/` with no variable (the values are the same).

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Grading

open Evidentc Evidentc.Ir

/-- A decimal literal of the original, `±m / 10^e`. -/
structure Lit where
  neg : Bool
  m : Nat
  e : Nat
  deriving Repr, DecidableEq


/-- `XYZ_TO_SRGB` of the original, in its order (`Mat3::from_cols_array`: column by column). -/
def sM : List Lit :=
  [⟨false, 32404542, 7⟩, ⟨true, 969266, 6⟩, ⟨false, 556434, 7⟩, ⟨true, 15371385, 7⟩, ⟨false, 18760108, 7⟩, ⟨true, 2040259, 7⟩, ⟨true, 4985314, 7⟩, ⟨false, 41556, 6⟩, ⟨false, 10572252, 7⟩]

/-- `SRGB_TO_XYZ` of the original, in its order (`Mat3::from_cols_array`: column by column). -/
def gM : List Lit :=
  [⟨false, 412456, 6⟩, ⟨false, 212673, 6⟩, ⟨false, 193339, 7⟩, ⟨false, 357576, 6⟩, ⟨false, 715152, 6⟩, ⟨false, 119192, 6⟩, ⟨false, 180438, 6⟩, ⟨false, 72175, 6⟩, ⟨false, 950304, 6⟩]

/-- `REC2020_TO_XYZ` of the original, in its order (`Mat3::from_cols_array`: column by column). -/
def eM : List Lit :=
  [⟨false, 636953, 6⟩, ⟨false, 2626983, 7⟩, ⟨false, 0, 1⟩, ⟨false, 1446169, 7⟩, ⟨false, 6780088, 7⟩, ⟨false, 280731, 7⟩, ⟨false, 1688558, 7⟩, ⟨false, 592929, 7⟩, ⟨false, 10608272, 7⟩]

/-- `XYZ_TO_REC2020` of the original, in its order (`Mat3::from_cols_array`: column by column). -/
def fM : List Lit :=
  [⟨false, 17166634, 7⟩, ⟨true, 6666738, 7⟩, ⟨false, 176425, 7⟩, ⟨true, 3556733, 7⟩, ⟨false, 16164557, 7⟩, ⟨true, 42777, 6⟩, ⟨true, 2533681, 7⟩, ⟨false, 157683, 7⟩, ⟨false, 9422433, 7⟩]

/-- `XYZ_TO_CIECAT16` of the original, in its order (`Mat3::from_cols_array`: column by column). -/
def cM : List Lit :=
  [⟨false, 401288, 6⟩, ⟨true, 250268, 6⟩, ⟨true, 2079, 6⟩, ⟨false, 650173, 6⟩, ⟨false, 1204414, 6⟩, ⟨false, 48952, 6⟩, ⟨true, 51461, 6⟩, ⟨false, 45854, 6⟩, ⟨false, 953127, 6⟩]

/-- `CIECAT16_TO_XYZ` of the original, in its order (`Mat3::from_cols_array`: column by column). -/
def bM : List Lit :=
  [⟨false, 1862068, 6⟩, ⟨false, 387527, 6⟩, ⟨true, 15841, 6⟩, ⟨true, 1011255, 6⟩, ⟨false, 621447, 6⟩, ⟨true, 34123, 6⟩, ⟨false, 149187, 6⟩, ⟨true, 8974, 6⟩, ⟨false, 1049964, 6⟩]

/-! ## The f32 reading (the model) -/

section Reading

variable {F : Type} (ops : Binary32Ops F)

def d (k : Nat × Nat) : F := ops.ofDecimal k.1 k.2
def zero : F := ops.ofDecimal 0 0
def one : F := ops.ofDecimal 1 0

/-- A literal of the original: the negation `-c` for a negative one. -/
def litR (c : Lit) : F :=
  if c.neg then ops.neg (ops.ofDecimal c.m c.e) else ops.ofDecimal c.m c.e

/-- Entry `(i, j)` (row, column) of a matrix given column by column. -/
def mat (M : List Lit) (i j : Nat) : F := litR ops (M.getD (3 * j + i) ⟨false, 0, 0⟩)

/-- glam's `Mat3 · Mat3`, entry `(i, j)`: `(a i0 b 0j + a i1 b 1j) + a i2 b 2j`. -/
def mm (a b : Nat → Nat → F) (i j : Nat) : F :=
  ops.add (ops.add (ops.mul (a i 0) (b 0 j)) (ops.mul (a i 1) (b 1 j))) (ops.mul (a i 2) (b 2 j))

def negOne : F := ops.neg (one ops)

/-- `temperature.clamp(-1.0, 1.0)` as `FExpr.clamp`. -/
def clampR (t : F) : F :=
  if ops.lt (one ops) t then one ops else if ops.lt t (negOne ops) then negOne ops else t

/-- `k.max(0.0)` as `(0 < k) ? k : 0`. -/
def kpOf (k : F) : F := if ops.lt (zero ops) k then k else zero ops

/-- `k.min(0.0)` as `(k < 0) ? k : 0`. -/
def knOf (k : F) : F := if ops.lt k (zero ops) then k else zero ops

/-- `x = D65_X - k.max(0) · 0.066 - k.min(0) · 0.0214`. -/
def xOf (kp kn : F) : F :=
  ops.sub (ops.sub (d ops (31271, 5)) (ops.mul kp (d ops (66, 3)))) (ops.mul kn (d ops (214, 4)))

/-- `y = 2.87 x - 3 x x - 0.275`, left to right. -/
def yOf (x : F) : F :=
  ops.sub (ops.sub (ops.mul (d ops (287, 2)) x) (ops.mul (ops.mul (ops.ofDecimal 3 0) x) x))
    (d ops (275, 3))

/-- `D65_LMS`. -/
def lmsD65 : Nat → Nat × Nat
  | 0 => (975533, 6)
  | 1 => (1016483, 6)
  | _ => (1084837, 6)

/-- Component `r` of `D65_LMS / (XYZ_TO_CIECAT16 · (x / y', 1, (1 - x - y) / y'))`, with
`y' = y.max(1e-5)` as `(1e-5 < y) ? y : 1e-5`. -/
def diagOf (kp kn : F) (r : Nat) : F :=
  let x := xOf ops kp kn
  let y := yOf ops x
  let ym := if ops.lt (d ops (1, 5)) y then y else d ops (1, 5)
  let cx := ops.div x ym
  let cz := ops.div (ops.sub (ops.sub (one ops) x) y) ym
  ops.div (d ops (lmsD65 r))
    (ops.add (ops.add (ops.mul (mat ops cM r 0) cx) (ops.mul (mat ops cM r 1) (one ops)))
      (ops.mul (mat ops cM r 2) cz))

/-- `Mat3::from_diagonal(D65_LMS / lms)`. -/
def diagM (kp kn : F) (i j : Nat) : F := if i = j then diagOf ops kp kn i else zero ops

/-- `grading_in` from `k.max(0)` and `k.min(0)`. -/
def gradingKP (kp kn : F) : Nat → Nat → F :=
  mm ops (mm ops (mm ops (mm ops (mm ops (mm ops (mat ops fM) (mat ops bM)) (diagM ops kp kn))
    (mat ops cM)) (mat ops eM)) (mat ops fM)) (mat ops gM)

/-- `grading_in` from the clamped temperature `k`. -/
def gradingK (k : F) : Nat → Nat → F := gradingKP ops (kpOf ops k) (knOf ops k)

def gradingIn (t : F) : Nat → Nat → F := gradingK ops (clampR ops t)

def gradingOut : Nat → Nat → F := mm ops (mat ops sM) (mat ops eM)

def whiteBalance (t : F) : Nat → Nat → F := mm ops (gradingOut ops) (gradingIn ops t)

/-- `oval = v.roundness.min(0.5) · 2`, the minimum as `(r < 0.5) ? r : 0.5`. -/
def ovalR (rd : F) : F :=
  ops.mul (if ops.lt rd (d ops (5, 1)) then rd else d ops (5, 1)) (ops.ofDecimal 2 0)

/-- `circle = (v.roundness.max(0.5) - 0.5) · 2`, the maximum as `(0.5 < r) ? r : 0.5`. -/
def circleR (rd : F) : F :=
  ops.mul (ops.sub (if ops.lt (d ops (5, 1)) rd then rd else d ops (5, 1)) (d ops (5, 1)))
    (ops.ofDecimal 2 0)

/-- The first vignette parameter, `(1 - mid_point) · mix(2.2, 3, oval) · (1 - 0.1 feather)` with
the original's `mix(a, b, t) = a + (b - a) t`. -/
def vMid (mid rd fe : F) : F :=
  let oval := ovalR ops rd
  let e22 := d ops (22, 1)
  let span := ops.sub (ops.ofDecimal 3 0) e22
  ops.mul (ops.mul (ops.sub (one ops) mid) (ops.add e22 (ops.mul span oval)))
    (ops.sub (one ops) (ops.mul (d ops (1, 1)) fe))

/-- The lower end of the clamp of `roundness` to `[0, 1]` that upstream Filament applies
(`saturate` in `FView::setVignetteOptions`; the original and its source `getVignetteParameters`
have none): `0` where `roundness < 0`, and `roundness` itself otherwise, so `±0`, the values of
`[0, 1]`, those above `1` and a NaN pass unchanged. The upper end is not written: from `0.5` on,
and for a NaN, `ovalR`'s `min(·, 0.5)` already gives the `oval` of `1` (`vRadius_of_not_lt_half`). -/
def lowR (rd : F) : F := if ops.lt rd (ops.ofDecimal 0 0) then ops.ofDecimal 0 0 else rd

/-- `roundness' · mix(1 + 4 (1 - feather), 1, sqrt(oval))` with `roundness' = (1 - oval) · 6 +
oval`, from `oval`. -/
def radiusOf (oval fe : F) : F :=
  let rnd := ops.add (ops.mul (ops.sub (one ops) oval) (ops.ofDecimal 6 0)) oval
  let ma := ops.add (one ops) (ops.mul (ops.ofDecimal 4 0) (ops.sub (one ops) fe))
  ops.mul rnd (ops.add ma (ops.mul (ops.sub (one ops) ma) (ops.sqrt oval)))

/-- The second, `radiusOf(oval)` of the roundness after `lowR`. Without `lowR` (the original), a
negative roundness gives a negative `oval` and the `sqrt` a NaN (koukan #33). -/
def vRadius (rd fe : F) : F := radiusOf ops (ovalR ops (lowR ops rd)) fe

/-- The third, `mix(1, width as f32 / height.max(1) as f32, circle)`. -/
def vAspect (rd : F) (w h : BitVec 32) : F :=
  let q := ops.div (ops.ofU32 w) (ops.ofU32 (if CmpOp.apply .lt h 1 then 1 else h))
  ops.add (one ops) (ops.mul (ops.sub q (one ops)) (circleR ops rd))

end Reading


/-! ## The IR programs -/

section Programs

def v (n : String) : FExpr := .var n
def l (k : Nat × Nat) : FExpr := .lit k.1 k.2
def lit0 : FExpr := .lit 0 0
def lit1 : FExpr := .lit 1 0

def tParams : List (String × Ty) := [("temperature", .f32)]

/-- Entry `(0, 0)` (row, column) of `grading_in`. -/
def gradingIn00Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g00", .lit 412456 6),
    ("g10", .lit 212673 6),
    ("g20", .lit 193339 7),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_0", .add (.add (.mul (v "r0p5_0") (v "g00")) (.mul (v "r0p5_1") (v "g10"))) (.mul (v "r0p5_2") (v "g20")))],
   v "r0p6_0"⟩

/-- Entry `(0, 0)` of `grading_out`. -/
def gradingOut00Program : F32Program :=
  ⟨[], [],
   [("s00", .lit 32404542 7),
    ("s01", .neg (.lit 15371385 7)),
    ("s02", .neg (.lit 4985314 7)),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1)],
   .add (.add (.mul (v "s00") (v "e00")) (.mul (v "s01") (v "e10"))) (.mul (v "s02") (v "e20"))⟩

/-- Entry `(0, 0)` of `white_balance`. -/
def whiteBalance00Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g00", .lit 412456 6),
    ("g10", .lit 212673 6),
    ("g20", .lit 193339 7),
    ("s00", .lit 32404542 7),
    ("s01", .neg (.lit 15371385 7)),
    ("s02", .neg (.lit 4985314 7)),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_0", .add (.add (.mul (v "r0p5_0") (v "g00")) (.mul (v "r0p5_1") (v "g10"))) (.mul (v "r0p5_2") (v "g20"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_0", .add (.add (.mul (v "r1p5_0") (v "g00")) (.mul (v "r1p5_1") (v "g10"))) (.mul (v "r1p5_2") (v "g20"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_0", .add (.add (.mul (v "r2p5_0") (v "g00")) (.mul (v "r2p5_1") (v "g10"))) (.mul (v "r2p5_2") (v "g20"))),
    ("o0", .add (.add (.mul (v "s00") (v "e00")) (.mul (v "s01") (v "e10"))) (.mul (v "s02") (v "e20"))),
    ("o1", .add (.add (.mul (v "s00") (v "e01")) (.mul (v "s01") (v "e11"))) (.mul (v "s02") (v "e21"))),
    ("o2", .add (.add (.mul (v "s00") (v "e02")) (.mul (v "s01") (v "e12"))) (.mul (v "s02") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_0")) (.mul (v "o1") (v "r1p6_0"))) (.mul (v "o2") (v "r2p6_0"))⟩

/-- Entry `(0, 1)` (row, column) of `grading_in`. -/
def gradingIn01Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g01", .lit 357576 6),
    ("g11", .lit 715152 6),
    ("g21", .lit 119192 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_1", .add (.add (.mul (v "r0p5_0") (v "g01")) (.mul (v "r0p5_1") (v "g11"))) (.mul (v "r0p5_2") (v "g21")))],
   v "r0p6_1"⟩

/-- Entry `(0, 1)` of `grading_out`. -/
def gradingOut01Program : F32Program :=
  ⟨[], [],
   [("s00", .lit 32404542 7),
    ("s01", .neg (.lit 15371385 7)),
    ("s02", .neg (.lit 4985314 7)),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7)],
   .add (.add (.mul (v "s00") (v "e01")) (.mul (v "s01") (v "e11"))) (.mul (v "s02") (v "e21"))⟩

/-- Entry `(0, 1)` of `white_balance`. -/
def whiteBalance01Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g01", .lit 357576 6),
    ("g11", .lit 715152 6),
    ("g21", .lit 119192 6),
    ("s00", .lit 32404542 7),
    ("s01", .neg (.lit 15371385 7)),
    ("s02", .neg (.lit 4985314 7)),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_1", .add (.add (.mul (v "r0p5_0") (v "g01")) (.mul (v "r0p5_1") (v "g11"))) (.mul (v "r0p5_2") (v "g21"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_1", .add (.add (.mul (v "r1p5_0") (v "g01")) (.mul (v "r1p5_1") (v "g11"))) (.mul (v "r1p5_2") (v "g21"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_1", .add (.add (.mul (v "r2p5_0") (v "g01")) (.mul (v "r2p5_1") (v "g11"))) (.mul (v "r2p5_2") (v "g21"))),
    ("o0", .add (.add (.mul (v "s00") (v "e00")) (.mul (v "s01") (v "e10"))) (.mul (v "s02") (v "e20"))),
    ("o1", .add (.add (.mul (v "s00") (v "e01")) (.mul (v "s01") (v "e11"))) (.mul (v "s02") (v "e21"))),
    ("o2", .add (.add (.mul (v "s00") (v "e02")) (.mul (v "s01") (v "e12"))) (.mul (v "s02") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_1")) (.mul (v "o1") (v "r1p6_1"))) (.mul (v "o2") (v "r2p6_1"))⟩

/-- Entry `(0, 2)` (row, column) of `grading_in`. -/
def gradingIn02Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g02", .lit 180438 6),
    ("g12", .lit 72175 6),
    ("g22", .lit 950304 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_2", .add (.add (.mul (v "r0p5_0") (v "g02")) (.mul (v "r0p5_1") (v "g12"))) (.mul (v "r0p5_2") (v "g22")))],
   v "r0p6_2"⟩

/-- Entry `(0, 2)` of `grading_out`. -/
def gradingOut02Program : F32Program :=
  ⟨[], [],
   [("s00", .lit 32404542 7),
    ("s01", .neg (.lit 15371385 7)),
    ("s02", .neg (.lit 4985314 7)),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7)],
   .add (.add (.mul (v "s00") (v "e02")) (.mul (v "s01") (v "e12"))) (.mul (v "s02") (v "e22"))⟩

/-- Entry `(0, 2)` of `white_balance`. -/
def whiteBalance02Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g02", .lit 180438 6),
    ("g12", .lit 72175 6),
    ("g22", .lit 950304 6),
    ("s00", .lit 32404542 7),
    ("s01", .neg (.lit 15371385 7)),
    ("s02", .neg (.lit 4985314 7)),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_2", .add (.add (.mul (v "r0p5_0") (v "g02")) (.mul (v "r0p5_1") (v "g12"))) (.mul (v "r0p5_2") (v "g22"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_2", .add (.add (.mul (v "r1p5_0") (v "g02")) (.mul (v "r1p5_1") (v "g12"))) (.mul (v "r1p5_2") (v "g22"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_2", .add (.add (.mul (v "r2p5_0") (v "g02")) (.mul (v "r2p5_1") (v "g12"))) (.mul (v "r2p5_2") (v "g22"))),
    ("o0", .add (.add (.mul (v "s00") (v "e00")) (.mul (v "s01") (v "e10"))) (.mul (v "s02") (v "e20"))),
    ("o1", .add (.add (.mul (v "s00") (v "e01")) (.mul (v "s01") (v "e11"))) (.mul (v "s02") (v "e21"))),
    ("o2", .add (.add (.mul (v "s00") (v "e02")) (.mul (v "s01") (v "e12"))) (.mul (v "s02") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_2")) (.mul (v "o1") (v "r1p6_2"))) (.mul (v "o2") (v "r2p6_2"))⟩

/-- Entry `(1, 0)` (row, column) of `grading_in`. -/
def gradingIn10Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g00", .lit 412456 6),
    ("g10", .lit 212673 6),
    ("g20", .lit 193339 7),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_0", .add (.add (.mul (v "r1p5_0") (v "g00")) (.mul (v "r1p5_1") (v "g10"))) (.mul (v "r1p5_2") (v "g20")))],
   v "r1p6_0"⟩

/-- Entry `(1, 0)` of `grading_out`. -/
def gradingOut10Program : F32Program :=
  ⟨[], [],
   [("s10", .neg (.lit 969266 6)),
    ("s11", .lit 18760108 7),
    ("s12", .lit 41556 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1)],
   .add (.add (.mul (v "s10") (v "e00")) (.mul (v "s11") (v "e10"))) (.mul (v "s12") (v "e20"))⟩

/-- Entry `(1, 0)` of `white_balance`. -/
def whiteBalance10Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g00", .lit 412456 6),
    ("g10", .lit 212673 6),
    ("g20", .lit 193339 7),
    ("s10", .neg (.lit 969266 6)),
    ("s11", .lit 18760108 7),
    ("s12", .lit 41556 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_0", .add (.add (.mul (v "r0p5_0") (v "g00")) (.mul (v "r0p5_1") (v "g10"))) (.mul (v "r0p5_2") (v "g20"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_0", .add (.add (.mul (v "r1p5_0") (v "g00")) (.mul (v "r1p5_1") (v "g10"))) (.mul (v "r1p5_2") (v "g20"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_0", .add (.add (.mul (v "r2p5_0") (v "g00")) (.mul (v "r2p5_1") (v "g10"))) (.mul (v "r2p5_2") (v "g20"))),
    ("o0", .add (.add (.mul (v "s10") (v "e00")) (.mul (v "s11") (v "e10"))) (.mul (v "s12") (v "e20"))),
    ("o1", .add (.add (.mul (v "s10") (v "e01")) (.mul (v "s11") (v "e11"))) (.mul (v "s12") (v "e21"))),
    ("o2", .add (.add (.mul (v "s10") (v "e02")) (.mul (v "s11") (v "e12"))) (.mul (v "s12") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_0")) (.mul (v "o1") (v "r1p6_0"))) (.mul (v "o2") (v "r2p6_0"))⟩

/-- Entry `(1, 1)` (row, column) of `grading_in`. -/
def gradingIn11Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g01", .lit 357576 6),
    ("g11", .lit 715152 6),
    ("g21", .lit 119192 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_1", .add (.add (.mul (v "r1p5_0") (v "g01")) (.mul (v "r1p5_1") (v "g11"))) (.mul (v "r1p5_2") (v "g21")))],
   v "r1p6_1"⟩

/-- Entry `(1, 1)` of `grading_out`. -/
def gradingOut11Program : F32Program :=
  ⟨[], [],
   [("s10", .neg (.lit 969266 6)),
    ("s11", .lit 18760108 7),
    ("s12", .lit 41556 6),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7)],
   .add (.add (.mul (v "s10") (v "e01")) (.mul (v "s11") (v "e11"))) (.mul (v "s12") (v "e21"))⟩

/-- Entry `(1, 1)` of `white_balance`. -/
def whiteBalance11Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g01", .lit 357576 6),
    ("g11", .lit 715152 6),
    ("g21", .lit 119192 6),
    ("s10", .neg (.lit 969266 6)),
    ("s11", .lit 18760108 7),
    ("s12", .lit 41556 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_1", .add (.add (.mul (v "r0p5_0") (v "g01")) (.mul (v "r0p5_1") (v "g11"))) (.mul (v "r0p5_2") (v "g21"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_1", .add (.add (.mul (v "r1p5_0") (v "g01")) (.mul (v "r1p5_1") (v "g11"))) (.mul (v "r1p5_2") (v "g21"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_1", .add (.add (.mul (v "r2p5_0") (v "g01")) (.mul (v "r2p5_1") (v "g11"))) (.mul (v "r2p5_2") (v "g21"))),
    ("o0", .add (.add (.mul (v "s10") (v "e00")) (.mul (v "s11") (v "e10"))) (.mul (v "s12") (v "e20"))),
    ("o1", .add (.add (.mul (v "s10") (v "e01")) (.mul (v "s11") (v "e11"))) (.mul (v "s12") (v "e21"))),
    ("o2", .add (.add (.mul (v "s10") (v "e02")) (.mul (v "s11") (v "e12"))) (.mul (v "s12") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_1")) (.mul (v "o1") (v "r1p6_1"))) (.mul (v "o2") (v "r2p6_1"))⟩

/-- Entry `(1, 2)` (row, column) of `grading_in`. -/
def gradingIn12Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g02", .lit 180438 6),
    ("g12", .lit 72175 6),
    ("g22", .lit 950304 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_2", .add (.add (.mul (v "r1p5_0") (v "g02")) (.mul (v "r1p5_1") (v "g12"))) (.mul (v "r1p5_2") (v "g22")))],
   v "r1p6_2"⟩

/-- Entry `(1, 2)` of `grading_out`. -/
def gradingOut12Program : F32Program :=
  ⟨[], [],
   [("s10", .neg (.lit 969266 6)),
    ("s11", .lit 18760108 7),
    ("s12", .lit 41556 6),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7)],
   .add (.add (.mul (v "s10") (v "e02")) (.mul (v "s11") (v "e12"))) (.mul (v "s12") (v "e22"))⟩

/-- Entry `(1, 2)` of `white_balance`. -/
def whiteBalance12Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g02", .lit 180438 6),
    ("g12", .lit 72175 6),
    ("g22", .lit 950304 6),
    ("s10", .neg (.lit 969266 6)),
    ("s11", .lit 18760108 7),
    ("s12", .lit 41556 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_2", .add (.add (.mul (v "r0p5_0") (v "g02")) (.mul (v "r0p5_1") (v "g12"))) (.mul (v "r0p5_2") (v "g22"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_2", .add (.add (.mul (v "r1p5_0") (v "g02")) (.mul (v "r1p5_1") (v "g12"))) (.mul (v "r1p5_2") (v "g22"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_2", .add (.add (.mul (v "r2p5_0") (v "g02")) (.mul (v "r2p5_1") (v "g12"))) (.mul (v "r2p5_2") (v "g22"))),
    ("o0", .add (.add (.mul (v "s10") (v "e00")) (.mul (v "s11") (v "e10"))) (.mul (v "s12") (v "e20"))),
    ("o1", .add (.add (.mul (v "s10") (v "e01")) (.mul (v "s11") (v "e11"))) (.mul (v "s12") (v "e21"))),
    ("o2", .add (.add (.mul (v "s10") (v "e02")) (.mul (v "s11") (v "e12"))) (.mul (v "s12") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_2")) (.mul (v "o1") (v "r1p6_2"))) (.mul (v "o2") (v "r2p6_2"))⟩

/-- Entry `(2, 0)` (row, column) of `grading_in`. -/
def gradingIn20Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g00", .lit 412456 6),
    ("g10", .lit 212673 6),
    ("g20", .lit 193339 7),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_0", .add (.add (.mul (v "r2p5_0") (v "g00")) (.mul (v "r2p5_1") (v "g10"))) (.mul (v "r2p5_2") (v "g20")))],
   v "r2p6_0"⟩

/-- Entry `(2, 0)` of `grading_out`. -/
def gradingOut20Program : F32Program :=
  ⟨[], [],
   [("s20", .lit 556434 7),
    ("s21", .neg (.lit 2040259 7)),
    ("s22", .lit 10572252 7),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1)],
   .add (.add (.mul (v "s20") (v "e00")) (.mul (v "s21") (v "e10"))) (.mul (v "s22") (v "e20"))⟩

/-- Entry `(2, 0)` of `white_balance`. -/
def whiteBalance20Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g00", .lit 412456 6),
    ("g10", .lit 212673 6),
    ("g20", .lit 193339 7),
    ("s20", .lit 556434 7),
    ("s21", .neg (.lit 2040259 7)),
    ("s22", .lit 10572252 7),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_0", .add (.add (.mul (v "r0p5_0") (v "g00")) (.mul (v "r0p5_1") (v "g10"))) (.mul (v "r0p5_2") (v "g20"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_0", .add (.add (.mul (v "r1p5_0") (v "g00")) (.mul (v "r1p5_1") (v "g10"))) (.mul (v "r1p5_2") (v "g20"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_0", .add (.add (.mul (v "r2p5_0") (v "g00")) (.mul (v "r2p5_1") (v "g10"))) (.mul (v "r2p5_2") (v "g20"))),
    ("o0", .add (.add (.mul (v "s20") (v "e00")) (.mul (v "s21") (v "e10"))) (.mul (v "s22") (v "e20"))),
    ("o1", .add (.add (.mul (v "s20") (v "e01")) (.mul (v "s21") (v "e11"))) (.mul (v "s22") (v "e21"))),
    ("o2", .add (.add (.mul (v "s20") (v "e02")) (.mul (v "s21") (v "e12"))) (.mul (v "s22") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_0")) (.mul (v "o1") (v "r1p6_0"))) (.mul (v "o2") (v "r2p6_0"))⟩

/-- Entry `(2, 1)` (row, column) of `grading_in`. -/
def gradingIn21Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g01", .lit 357576 6),
    ("g11", .lit 715152 6),
    ("g21", .lit 119192 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_1", .add (.add (.mul (v "r2p5_0") (v "g01")) (.mul (v "r2p5_1") (v "g11"))) (.mul (v "r2p5_2") (v "g21")))],
   v "r2p6_1"⟩

/-- Entry `(2, 1)` of `grading_out`. -/
def gradingOut21Program : F32Program :=
  ⟨[], [],
   [("s20", .lit 556434 7),
    ("s21", .neg (.lit 2040259 7)),
    ("s22", .lit 10572252 7),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7)],
   .add (.add (.mul (v "s20") (v "e01")) (.mul (v "s21") (v "e11"))) (.mul (v "s22") (v "e21"))⟩

/-- Entry `(2, 1)` of `white_balance`. -/
def whiteBalance21Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g01", .lit 357576 6),
    ("g11", .lit 715152 6),
    ("g21", .lit 119192 6),
    ("s20", .lit 556434 7),
    ("s21", .neg (.lit 2040259 7)),
    ("s22", .lit 10572252 7),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_1", .add (.add (.mul (v "r0p5_0") (v "g01")) (.mul (v "r0p5_1") (v "g11"))) (.mul (v "r0p5_2") (v "g21"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_1", .add (.add (.mul (v "r1p5_0") (v "g01")) (.mul (v "r1p5_1") (v "g11"))) (.mul (v "r1p5_2") (v "g21"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_1", .add (.add (.mul (v "r2p5_0") (v "g01")) (.mul (v "r2p5_1") (v "g11"))) (.mul (v "r2p5_2") (v "g21"))),
    ("o0", .add (.add (.mul (v "s20") (v "e00")) (.mul (v "s21") (v "e10"))) (.mul (v "s22") (v "e20"))),
    ("o1", .add (.add (.mul (v "s20") (v "e01")) (.mul (v "s21") (v "e11"))) (.mul (v "s22") (v "e21"))),
    ("o2", .add (.add (.mul (v "s20") (v "e02")) (.mul (v "s21") (v "e12"))) (.mul (v "s22") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_1")) (.mul (v "o1") (v "r1p6_1"))) (.mul (v "o2") (v "r2p6_1"))⟩

/-- Entry `(2, 2)` (row, column) of `grading_in`. -/
def gradingIn22Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g02", .lit 180438 6),
    ("g12", .lit 72175 6),
    ("g22", .lit 950304 6),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_2", .add (.add (.mul (v "r2p5_0") (v "g02")) (.mul (v "r2p5_1") (v "g12"))) (.mul (v "r2p5_2") (v "g22")))],
   v "r2p6_2"⟩

/-- Entry `(2, 2)` of `grading_out`. -/
def gradingOut22Program : F32Program :=
  ⟨[], [],
   [("s20", .lit 556434 7),
    ("s21", .neg (.lit 2040259 7)),
    ("s22", .lit 10572252 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7)],
   .add (.add (.mul (v "s20") (v "e02")) (.mul (v "s21") (v "e12"))) (.mul (v "s22") (v "e22"))⟩

/-- Entry `(2, 2)` of `white_balance`. -/
def whiteBalance22Program : F32Program :=
  ⟨tParams, [],
   [("f00", .lit 17166634 7),
    ("f10", .neg (.lit 6666738 7)),
    ("f20", .lit 176425 7),
    ("f01", .neg (.lit 3556733 7)),
    ("f11", .lit 16164557 7),
    ("f21", .neg (.lit 42777 6)),
    ("f02", .neg (.lit 2533681 7)),
    ("f12", .lit 157683 7),
    ("f22", .lit 9422433 7),
    ("b00", .lit 1862068 6),
    ("b10", .lit 387527 6),
    ("b20", .neg (.lit 15841 6)),
    ("b01", .neg (.lit 1011255 6)),
    ("b11", .lit 621447 6),
    ("b21", .neg (.lit 34123 6)),
    ("b02", .lit 149187 6),
    ("b12", .neg (.lit 8974 6)),
    ("b22", .lit 1049964 6),
    ("c00", .lit 401288 6),
    ("c10", .neg (.lit 250268 6)),
    ("c20", .neg (.lit 2079 6)),
    ("c01", .lit 650173 6),
    ("c11", .lit 1204414 6),
    ("c21", .lit 48952 6),
    ("c02", .neg (.lit 51461 6)),
    ("c12", .lit 45854 6),
    ("c22", .lit 953127 6),
    ("e00", .lit 636953 6),
    ("e10", .lit 2626983 7),
    ("e20", .lit 0 1),
    ("e01", .lit 1446169 7),
    ("e11", .lit 6780088 7),
    ("e21", .lit 280731 7),
    ("e02", .lit 1688558 7),
    ("e12", .lit 592929 7),
    ("e22", .lit 10608272 7),
    ("g02", .lit 180438 6),
    ("g12", .lit 72175 6),
    ("g22", .lit 950304 6),
    ("s20", .lit 556434 7),
    ("s21", .neg (.lit 2040259 7)),
    ("s22", .lit 10572252 7),
    ("c_neg1", .neg lit1),
    ("k", FExpr.clamp (v "temperature") (v "c_neg1") lit1),
    ("kp", .selectLt lit0 (v "k") (v "k") lit0),
    ("kn", .selectLt (v "k") lit0 (v "k") lit0),
    ("x", .sub (.sub (l (31271, 5)) (.mul (v "kp") (l (66, 3)))) (.mul (v "kn") (l (214, 4)))),
    ("y", .sub (.sub (.mul (l (287, 2)) (v "x")) (.mul (.mul (.lit 3 0) (v "x")) (v "x"))) (l (275, 3))),
    ("ym", .selectLt (l (1, 5)) (v "y") (v "y") (l (1, 5))),
    ("cx", .div (v "x") (v "ym")),
    ("cz", .div (.sub (.sub lit1 (v "x")) (v "y")) (v "ym")),
    ("lms0", .add (.add (.mul (v "c00") (v "cx")) (.mul (v "c01") lit1)) (.mul (v "c02") (v "cz"))),
    ("lms1", .add (.add (.mul (v "c10") (v "cx")) (.mul (v "c11") lit1)) (.mul (v "c12") (v "cz"))),
    ("lms2", .add (.add (.mul (v "c20") (v "cx")) (.mul (v "c21") lit1)) (.mul (v "c22") (v "cz"))),
    ("d0", .div (l (975533, 6)) (v "lms0")),
    ("d1", .div (l (1016483, 6)) (v "lms1")),
    ("d2", .div (l (1084837, 6)) (v "lms2")),
    ("r0p1_0", .add (.add (.mul (v "f00") (v "b00")) (.mul (v "f01") (v "b10"))) (.mul (v "f02") (v "b20"))),
    ("r0p1_1", .add (.add (.mul (v "f00") (v "b01")) (.mul (v "f01") (v "b11"))) (.mul (v "f02") (v "b21"))),
    ("r0p1_2", .add (.add (.mul (v "f00") (v "b02")) (.mul (v "f01") (v "b12"))) (.mul (v "f02") (v "b22"))),
    ("r0p2_0", .add (.add (.mul (v "r0p1_0") (v "d0")) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") lit0)),
    ("r0p2_1", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") (v "d1"))) (.mul (v "r0p1_2") lit0)),
    ("r0p2_2", .add (.add (.mul (v "r0p1_0") lit0) (.mul (v "r0p1_1") lit0)) (.mul (v "r0p1_2") (v "d2"))),
    ("r0p3_0", .add (.add (.mul (v "r0p2_0") (v "c00")) (.mul (v "r0p2_1") (v "c10"))) (.mul (v "r0p2_2") (v "c20"))),
    ("r0p3_1", .add (.add (.mul (v "r0p2_0") (v "c01")) (.mul (v "r0p2_1") (v "c11"))) (.mul (v "r0p2_2") (v "c21"))),
    ("r0p3_2", .add (.add (.mul (v "r0p2_0") (v "c02")) (.mul (v "r0p2_1") (v "c12"))) (.mul (v "r0p2_2") (v "c22"))),
    ("r0p4_0", .add (.add (.mul (v "r0p3_0") (v "e00")) (.mul (v "r0p3_1") (v "e10"))) (.mul (v "r0p3_2") (v "e20"))),
    ("r0p4_1", .add (.add (.mul (v "r0p3_0") (v "e01")) (.mul (v "r0p3_1") (v "e11"))) (.mul (v "r0p3_2") (v "e21"))),
    ("r0p4_2", .add (.add (.mul (v "r0p3_0") (v "e02")) (.mul (v "r0p3_1") (v "e12"))) (.mul (v "r0p3_2") (v "e22"))),
    ("r0p5_0", .add (.add (.mul (v "r0p4_0") (v "f00")) (.mul (v "r0p4_1") (v "f10"))) (.mul (v "r0p4_2") (v "f20"))),
    ("r0p5_1", .add (.add (.mul (v "r0p4_0") (v "f01")) (.mul (v "r0p4_1") (v "f11"))) (.mul (v "r0p4_2") (v "f21"))),
    ("r0p5_2", .add (.add (.mul (v "r0p4_0") (v "f02")) (.mul (v "r0p4_1") (v "f12"))) (.mul (v "r0p4_2") (v "f22"))),
    ("r0p6_2", .add (.add (.mul (v "r0p5_0") (v "g02")) (.mul (v "r0p5_1") (v "g12"))) (.mul (v "r0p5_2") (v "g22"))),
    ("r1p1_0", .add (.add (.mul (v "f10") (v "b00")) (.mul (v "f11") (v "b10"))) (.mul (v "f12") (v "b20"))),
    ("r1p1_1", .add (.add (.mul (v "f10") (v "b01")) (.mul (v "f11") (v "b11"))) (.mul (v "f12") (v "b21"))),
    ("r1p1_2", .add (.add (.mul (v "f10") (v "b02")) (.mul (v "f11") (v "b12"))) (.mul (v "f12") (v "b22"))),
    ("r1p2_0", .add (.add (.mul (v "r1p1_0") (v "d0")) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") lit0)),
    ("r1p2_1", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") (v "d1"))) (.mul (v "r1p1_2") lit0)),
    ("r1p2_2", .add (.add (.mul (v "r1p1_0") lit0) (.mul (v "r1p1_1") lit0)) (.mul (v "r1p1_2") (v "d2"))),
    ("r1p3_0", .add (.add (.mul (v "r1p2_0") (v "c00")) (.mul (v "r1p2_1") (v "c10"))) (.mul (v "r1p2_2") (v "c20"))),
    ("r1p3_1", .add (.add (.mul (v "r1p2_0") (v "c01")) (.mul (v "r1p2_1") (v "c11"))) (.mul (v "r1p2_2") (v "c21"))),
    ("r1p3_2", .add (.add (.mul (v "r1p2_0") (v "c02")) (.mul (v "r1p2_1") (v "c12"))) (.mul (v "r1p2_2") (v "c22"))),
    ("r1p4_0", .add (.add (.mul (v "r1p3_0") (v "e00")) (.mul (v "r1p3_1") (v "e10"))) (.mul (v "r1p3_2") (v "e20"))),
    ("r1p4_1", .add (.add (.mul (v "r1p3_0") (v "e01")) (.mul (v "r1p3_1") (v "e11"))) (.mul (v "r1p3_2") (v "e21"))),
    ("r1p4_2", .add (.add (.mul (v "r1p3_0") (v "e02")) (.mul (v "r1p3_1") (v "e12"))) (.mul (v "r1p3_2") (v "e22"))),
    ("r1p5_0", .add (.add (.mul (v "r1p4_0") (v "f00")) (.mul (v "r1p4_1") (v "f10"))) (.mul (v "r1p4_2") (v "f20"))),
    ("r1p5_1", .add (.add (.mul (v "r1p4_0") (v "f01")) (.mul (v "r1p4_1") (v "f11"))) (.mul (v "r1p4_2") (v "f21"))),
    ("r1p5_2", .add (.add (.mul (v "r1p4_0") (v "f02")) (.mul (v "r1p4_1") (v "f12"))) (.mul (v "r1p4_2") (v "f22"))),
    ("r1p6_2", .add (.add (.mul (v "r1p5_0") (v "g02")) (.mul (v "r1p5_1") (v "g12"))) (.mul (v "r1p5_2") (v "g22"))),
    ("r2p1_0", .add (.add (.mul (v "f20") (v "b00")) (.mul (v "f21") (v "b10"))) (.mul (v "f22") (v "b20"))),
    ("r2p1_1", .add (.add (.mul (v "f20") (v "b01")) (.mul (v "f21") (v "b11"))) (.mul (v "f22") (v "b21"))),
    ("r2p1_2", .add (.add (.mul (v "f20") (v "b02")) (.mul (v "f21") (v "b12"))) (.mul (v "f22") (v "b22"))),
    ("r2p2_0", .add (.add (.mul (v "r2p1_0") (v "d0")) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") lit0)),
    ("r2p2_1", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") (v "d1"))) (.mul (v "r2p1_2") lit0)),
    ("r2p2_2", .add (.add (.mul (v "r2p1_0") lit0) (.mul (v "r2p1_1") lit0)) (.mul (v "r2p1_2") (v "d2"))),
    ("r2p3_0", .add (.add (.mul (v "r2p2_0") (v "c00")) (.mul (v "r2p2_1") (v "c10"))) (.mul (v "r2p2_2") (v "c20"))),
    ("r2p3_1", .add (.add (.mul (v "r2p2_0") (v "c01")) (.mul (v "r2p2_1") (v "c11"))) (.mul (v "r2p2_2") (v "c21"))),
    ("r2p3_2", .add (.add (.mul (v "r2p2_0") (v "c02")) (.mul (v "r2p2_1") (v "c12"))) (.mul (v "r2p2_2") (v "c22"))),
    ("r2p4_0", .add (.add (.mul (v "r2p3_0") (v "e00")) (.mul (v "r2p3_1") (v "e10"))) (.mul (v "r2p3_2") (v "e20"))),
    ("r2p4_1", .add (.add (.mul (v "r2p3_0") (v "e01")) (.mul (v "r2p3_1") (v "e11"))) (.mul (v "r2p3_2") (v "e21"))),
    ("r2p4_2", .add (.add (.mul (v "r2p3_0") (v "e02")) (.mul (v "r2p3_1") (v "e12"))) (.mul (v "r2p3_2") (v "e22"))),
    ("r2p5_0", .add (.add (.mul (v "r2p4_0") (v "f00")) (.mul (v "r2p4_1") (v "f10"))) (.mul (v "r2p4_2") (v "f20"))),
    ("r2p5_1", .add (.add (.mul (v "r2p4_0") (v "f01")) (.mul (v "r2p4_1") (v "f11"))) (.mul (v "r2p4_2") (v "f21"))),
    ("r2p5_2", .add (.add (.mul (v "r2p4_0") (v "f02")) (.mul (v "r2p4_1") (v "f12"))) (.mul (v "r2p4_2") (v "f22"))),
    ("r2p6_2", .add (.add (.mul (v "r2p5_0") (v "g02")) (.mul (v "r2p5_1") (v "g12"))) (.mul (v "r2p5_2") (v "g22"))),
    ("o0", .add (.add (.mul (v "s20") (v "e00")) (.mul (v "s21") (v "e10"))) (.mul (v "s22") (v "e20"))),
    ("o1", .add (.add (.mul (v "s20") (v "e01")) (.mul (v "s21") (v "e11"))) (.mul (v "s22") (v "e21"))),
    ("o2", .add (.add (.mul (v "s20") (v "e02")) (.mul (v "s21") (v "e12"))) (.mul (v "s22") (v "e22")))],
   .add (.add (.mul (v "o0") (v "r0p6_2")) (.mul (v "o1") (v "r1p6_2"))) (.mul (v "o2") (v "r2p6_2"))⟩

def vMidProgram : F32Program :=
  ⟨[("mid_point", .f32), ("roundness", .f32), ("feather", .f32)], [],
   [("oval", .mul (.selectLt (v "roundness") (l (5, 1)) (v "roundness") (l (5, 1))) (.lit 2 0)),
    ("e22", l (22, 1)),
    ("span", .sub (.lit 3 0) (v "e22"))],
   .mul (.mul (.sub lit1 (v "mid_point")) (.add (v "e22") (.mul (v "span") (v "oval"))))
     (.sub lit1 (.mul (l (1, 1)) (v "feather")))⟩

def vRadiusProgram : F32Program :=
  ⟨[("roundness", .f32), ("feather", .f32)], [],
   [("rc", .selectLt (v "roundness") lit0 lit0 (v "roundness")),
    ("oval", .mul (.selectLt (v "rc") (l (5, 1)) (v "rc") (l (5, 1))) (.lit 2 0)),
    ("rnd", .add (.mul (.sub lit1 (v "oval")) (.lit 6 0)) (v "oval")),
    ("ma", .add lit1 (.mul (.lit 4 0) (.sub lit1 (v "feather"))))],
   .mul (v "rnd") (.add (v "ma") (.mul (.sub lit1 (v "ma")) (.sqrt (v "oval"))))⟩

def vAspectProgram : F32Program :=
  ⟨[("roundness", .f32), ("width", .u32), ("height", .u32)], [],
   [("circle", .mul (.sub (.selectLt (l (5, 1)) (v "roundness") (v "roundness") (l (5, 1))) (l (5, 1)))
      (.lit 2 0)),
    ("q", .div (.ofU32 (.var "width"))
      (.ofU32 (.select .lt (.var "height") (.lit 1) (.lit 1) (.var "height"))))],
   .add lit1 (.mul (.sub (v "q") lit1) (v "circle"))⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("grading_in_00", gradingIn00Program), ("grading_in_01", gradingIn01Program),
   ("grading_in_02", gradingIn02Program), ("grading_in_10", gradingIn10Program),
   ("grading_in_11", gradingIn11Program), ("grading_in_12", gradingIn12Program),
   ("grading_in_20", gradingIn20Program), ("grading_in_21", gradingIn21Program),
   ("grading_in_22", gradingIn22Program),
   ("grading_out_00", gradingOut00Program), ("grading_out_01", gradingOut01Program),
   ("grading_out_02", gradingOut02Program), ("grading_out_10", gradingOut10Program),
   ("grading_out_11", gradingOut11Program), ("grading_out_12", gradingOut12Program),
   ("grading_out_20", gradingOut20Program), ("grading_out_21", gradingOut21Program),
   ("grading_out_22", gradingOut22Program),
   ("white_balance_00", whiteBalance00Program), ("white_balance_01", whiteBalance01Program),
   ("white_balance_02", whiteBalance02Program), ("white_balance_10", whiteBalance10Program),
   ("white_balance_11", whiteBalance11Program), ("white_balance_12", whiteBalance12Program),
   ("white_balance_20", whiteBalance20Program), ("white_balance_21", whiteBalance21Program),
   ("white_balance_22", whiteBalance22Program),
   ("vignette_mid_point", vMidProgram), ("vignette_radius", vRadiusProgram),
   ("vignette_aspect", vAspectProgram)]

def gradingInProgram : Nat → Nat → F32Program
  | 0, 0 => gradingIn00Program | 0, 1 => gradingIn01Program | 0, 2 => gradingIn02Program
  | 1, 0 => gradingIn10Program | 1, 1 => gradingIn11Program | 1, 2 => gradingIn12Program
  | 2, 0 => gradingIn20Program | 2, 1 => gradingIn21Program | _, _ => gradingIn22Program

def gradingOutProgram : Nat → Nat → F32Program
  | 0, 0 => gradingOut00Program | 0, 1 => gradingOut01Program | 0, 2 => gradingOut02Program
  | 1, 0 => gradingOut10Program | 1, 1 => gradingOut11Program | 1, 2 => gradingOut12Program
  | 2, 0 => gradingOut20Program | 2, 1 => gradingOut21Program | _, _ => gradingOut22Program

def whiteBalanceProgram : Nat → Nat → F32Program
  | 0, 0 => whiteBalance00Program | 0, 1 => whiteBalance01Program | 0, 2 => whiteBalance02Program
  | 1, 0 => whiteBalance10Program | 1, 1 => whiteBalance11Program | 1, 2 => whiteBalance12Program
  | 2, 0 => whiteBalance20Program | 2, 1 => whiteBalance21Program | _, _ => whiteBalance22Program

end Programs

/-- Every program passes evidentc's check (evaluated by the kernel, `decide +kernel`). -/
theorem programs_checked : programs.all (fun p => p.2.checked) = true := by decide +kernel

theorem program_checked {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    p.checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this (n, p) h

/-! ## The programs return the readings, over every binary32 interface -/

section Eval

variable {F : Type} (ops : Binary32Ops F)

theorem gradingInProgram_evalWith (t : F) : ∀ i j, i < 3 → j < 3 →
    (gradingInProgram i j).evalWith ops [.inr t] = some (gradingIn ops t i j)
  | 0, 0, _, _ => rfl | 0, 1, _, _ => rfl | 0, 2, _, _ => rfl
  | 1, 0, _, _ => rfl | 1, 1, _, _ => rfl | 1, 2, _, _ => rfl
  | 2, 0, _, _ => rfl | 2, 1, _, _ => rfl | 2, 2, _, _ => rfl
  | i + 3, _, h, _ => absurd h (by omega)
  | _, j + 3, _, h => absurd h (by omega)

theorem gradingOutProgram_evalWith : ∀ i j, i < 3 → j < 3 →
    (gradingOutProgram i j).evalWith ops [] = some (gradingOut ops i j)
  | 0, 0, _, _ => rfl | 0, 1, _, _ => rfl | 0, 2, _, _ => rfl
  | 1, 0, _, _ => rfl | 1, 1, _, _ => rfl | 1, 2, _, _ => rfl
  | 2, 0, _, _ => rfl | 2, 1, _, _ => rfl | 2, 2, _, _ => rfl
  | i + 3, _, h, _ => absurd h (by omega)
  | _, j + 3, _, h => absurd h (by omega)

set_option maxRecDepth 100000 in
set_option maxHeartbeats 0 in
theorem whiteBalanceProgram_evalWith (t : F) : ∀ i j, i < 3 → j < 3 →
    (whiteBalanceProgram i j).evalWith ops [.inr t] = some (whiteBalance ops t i j)
  | 0, 0, _, _ => rfl | 0, 1, _, _ => rfl | 0, 2, _, _ => rfl
  | 1, 0, _, _ => rfl | 1, 1, _, _ => rfl | 1, 2, _, _ => rfl
  | 2, 0, _, _ => rfl | 2, 1, _, _ => rfl | 2, 2, _, _ => rfl
  | i + 3, _, h, _ => absurd h (by omega)
  | _, j + 3, _, h => absurd h (by omega)

theorem vMidProgram_evalWith (mid rd fe : F) :
    vMidProgram.evalWith ops [.inr mid, .inr rd, .inr fe] = some (vMid ops mid rd fe) := rfl

theorem vRadiusProgram_evalWith (rd fe : F) :
    vRadiusProgram.evalWith ops [.inr rd, .inr fe] = some (vRadius ops rd fe) := rfl

theorem vAspectProgram_evalWith (rd : F) (w h : BitVec 32) :
    vAspectProgram.evalWith ops [.inr rd, .inl w, .inl h] = some (vAspect ops rd w h) := rfl

end Eval

/-! ## Rust and WGSL -/

def rust (n : String) (p : F32Program) : Rust.F32FnDef := p.toRust n
def wgsl (n : String) (p : F32Program) : Wgsl.F32FnDef := p.toWgsl n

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

section Props

variable {F : Type} (ops : Binary32Ops F)

/-- `grading_in` depends on the clamped temperature `k` only through `k.max(0)` and `k.min(0)`:
every `k` that is neither above nor below `0` (a zero of either sign, or a NaN under IEEE 754
comparisons) gives the matrix of `+0`, over every binary32 interface on which `0 < 0` is false. -/
theorem gradingK_of_unordered (h00 : ops.lt (zero ops) (zero ops) = false) (k : F)
    (h1 : ops.lt (zero ops) k = false) (h2 : ops.lt k (zero ops) = false) :
    gradingK ops k = gradingK ops (zero ops) := by
  simp only [gradingK, kpOf, knOf, h1, h2, h00]
  rfl

/-- Above `1` the temperature is clamped to `1`, over every binary32 interface. -/
theorem gradingIn_of_above (t : F) (h : ops.lt (one ops) t = true) :
    gradingIn ops t = gradingK ops (one ops) := by
  simp [gradingIn, clampR, h]

/-- Below `-1` and not above `1`, it is clamped to `-1`. -/
theorem gradingIn_of_below (t : F) (h1 : ops.lt (one ops) t = false)
    (h : ops.lt t (negOne ops) = true) :
    gradingIn ops t = gradingK ops (negOne ops) := by
  simp [gradingIn, clampR, h, h1]

/-- Where `roundness < 0` is false, the clamp of the roundness changes nothing: `vRadius` is the
reading without it, `radiusOf(ovalR(roundness))`, over every binary32 interface. -/
theorem vRadius_of_not_neg (rd fe : F) (h : ops.lt rd (ops.ofDecimal 0 0) = false) :
    vRadius ops rd fe = radiusOf ops (ovalR ops rd) fe := by
  simp [vRadius, lowR, h]

/-- Where `roundness < 0`, the radius is that of the roundness `0`, over every binary32
interface. -/
theorem vRadius_of_neg (rd fe : F) (h : ops.lt rd (ops.ofDecimal 0 0) = true) :
    vRadius ops rd fe = vRadius ops (ops.ofDecimal 0 0) fe := by
  simp [vRadius, lowR, h]

/-- Where neither `roundness < 0` nor `roundness < 0.5` holds (from `0.5` on, and a NaN), the
radius is that of `oval = 0.5 · 2`, whatever the roundness: the upper end of the clamp to
`[0, 1]` would change nothing. Over every binary32 interface. -/
theorem vRadius_of_not_lt_half (rd fe : F) (h0 : ops.lt rd (ops.ofDecimal 0 0) = false)
    (h : ops.lt rd (d ops (5, 1)) = false) :
    vRadius ops rd fe = radiusOf ops (ops.mul (d ops (5, 1)) (ops.ofDecimal 2 0)) fe := by
  simp [vRadius, lowR, ovalR, h0, h]

end Props

set_option maxRecDepth 100000 in
theorem gradingIn_of_unordered (x : BitVec 32) (hc : clampR Binary32.rne x = x)
    (h1 : Binary32.rne.lt (zero Binary32.rne) x = false)
    (h2 : Binary32.rne.lt x (zero Binary32.rne) = false) :
    gradingIn Binary32.rne x = gradingIn Binary32.rne 0 := by
  have h00 : Binary32.rne.lt (zero Binary32.rne) (zero Binary32.rne) = false := by decide
  have hc0 : clampR Binary32.rne 0 = 0 := by decide
  have h01 : Binary32.rne.lt (zero Binary32.rne) 0 = false := by decide
  have h02 : Binary32.rne.lt 0 (zero Binary32.rne) = false := by decide
  simp only [gradingIn, hc, hc0]
  rw [gradingK_of_unordered Binary32.rne h00 x h1 h2, gradingK_of_unordered Binary32.rne h00 0 h01 h02]

set_option maxRecDepth 100000 in
/-- Claim `grading_in_unordered`: under `Binary32.rne`, `grading_in` of a NaN (the quiet NaN
`0x7FC00000` and the signalling `0x7F800001`, each with both signs) and of `-0` is
`grading_in(+0)`. Through `gradingK_of_unordered`; the comparisons by `decide`. -/
theorem gradingIn_unordered :
    gradingIn Binary32.rne 0x7FC00000 = gradingIn Binary32.rne 0 ∧
    gradingIn Binary32.rne 0xFFC00000 = gradingIn Binary32.rne 0 ∧
    gradingIn Binary32.rne 0x7F800001 = gradingIn Binary32.rne 0 ∧
    gradingIn Binary32.rne 0xFF800001 = gradingIn Binary32.rne 0 ∧
    gradingIn Binary32.rne 0x80000000 = gradingIn Binary32.rne 0 :=
  ⟨gradingIn_of_unordered _ (by decide) (by decide) (by decide),
   gradingIn_of_unordered _ (by decide) (by decide) (by decide),
   gradingIn_of_unordered _ (by decide) (by decide) (by decide),
   gradingIn_of_unordered _ (by decide) (by decide) (by decide),
   gradingIn_of_unordered _ (by decide) (by decide) (by decide)⟩

/-- `<` is asymmetric. -/
theorem lt_asymm {x y : BitVec 32} (h : Binary32.lt x y = true) : Binary32.lt y x = false := by
  simp only [Binary32.lt, Bool.and_eq_true, Bool.not_eq_true', decide_eq_true_eq] at h
  simp only [Binary32.lt, h.1.1, h.1.2, Bool.not_false, Bool.true_and, decide_eq_false_iff_not]
  omega

/-- Claim `radius_unclamped_from_zero`: under `Binary32.rne`, for every roundness with `0 ≤
roundness` (IEEE 754 `compareQuietLessEqual`: `±0`, all of `[0, 1]`, above `1`, `+inf`; not a
NaN) the radius is the reading without the clamp, bit for bit. -/
theorem vRadius_of_nonneg (rd fe : BitVec 32) (h : Binary32.le 0 rd = true) :
    vRadius Binary32.rne rd fe = radiusOf Binary32.rne (ovalR Binary32.rne rd) fe := by
  apply vRadius_of_not_neg
  rw [show Binary32.rne.ofDecimal 0 0 = 0 by decide]
  rw [Binary32.le_eq_not_lt] at h
  simp only [Bool.and_eq_true, Bool.not_eq_true'] at h
  exact h.2

/-- Claim `radius_below_zero`: under `Binary32.rne`, for every roundness below `0` (a negative
number or `-inf`; not `-0`) the radius is that of the roundness `+0`. -/
theorem vRadius_of_lt_zero (rd fe : BitVec 32) (h : Binary32.lt rd 0 = true) :
    vRadius Binary32.rne rd fe = vRadius Binary32.rne 0 fe := by
  have h0 : Binary32.rne.ofDecimal 0 0 = 0 := by decide
  have := vRadius_of_neg Binary32.rne rd fe (by rw [h0]; exact h)
  rwa [h0] at this

/-- Claim `radius_above_one_and_nan`: under `Binary32.rne`, for every roundness above `1` and for
every NaN the radius is that of the roundness `1`, as if the roundness were clamped to `[0, 1]`
(and as the original and the reading without the clamp give). -/
theorem vRadius_of_above_one (rd fe : BitVec 32) (h : Binary32.lt 0x3F800000 rd = true) :
    vRadius Binary32.rne rd fe = vRadius Binary32.rne 0x3F800000 fe := by
  have h0 : Binary32.rne.lt rd (Binary32.rne.ofDecimal 0 0) = false := by
    cases hc : Binary32.rne.lt rd (Binary32.rne.ofDecimal 0 0)
    · rfl
    · have := Binary32.lt_trans h hc
      exact absurd this (by decide)
  have hh : Binary32.rne.lt rd (d Binary32.rne (5, 1)) = false := by
    cases hc : Binary32.rne.lt rd (d Binary32.rne (5, 1))
    · rfl
    · have := Binary32.lt_trans h hc
      exact absurd this (by decide)
  rw [vRadius_of_not_lt_half _ _ _ h0 hh,
    vRadius_of_not_lt_half _ _ _ (by decide) (by decide)]

theorem vRadius_of_nan (rd fe : BitVec 32) (h : Binary32.isNaN rd = true) :
    vRadius Binary32.rne rd fe = vRadius Binary32.rne 0x3F800000 fe := by
  rw [vRadius_of_not_lt_half _ _ _ (Binary32.lt_of_isNaN_left h _)
      (Binary32.lt_of_isNaN_left h _),
    vRadius_of_not_lt_half _ _ _ (by decide) (by decide)]

/-- Claim `neg_literals_exact`: under `Binary32.rne`, `0 - c` for every negative literal `-c` of
the six matrices is the sign flip of the `f32` of `c`, which is `Binary32.neg` and how Rust reads
`-c` (the negation of the literal); so the subtraction `0 - c` and the negation `-c` give the
same matrices (`native_decide`). -/
theorem neg_literals_exact :
    ([sM, gM, eM, fM, cM, bM].flatten.filter (·.neg)).all (fun c =>
      Binary32.rne.sub 0 (Binary32.rne.ofDecimal c.m c.e) ==
        Binary32.rne.ofDecimal c.m c.e ^^^ 0x80000000) = true := by
  native_decide

/-- Claim `white_balance_zero`: under `Binary32.rne`, `white_balance(0)` has these entries (row
by row); it is not the identity (`native_decide`). -/
theorem white_balance_zero :
    ((List.range 3).map fun i => (List.range 3).map fun j => whiteBalance Binary32.rne 0 i j) =
      [[0x3f800514, 0x39c78f30, 0x3811b800], [0xb82742ac, 0x3f7ff7d4, 0xb8946580],
       [0x37988000, 0x38c6e400, 0x3f8011b2]] := by
  native_decide

end KoukanEvident.Grading

