import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower

/-!
# The colour and noise helpers of the painting-style shaders (koukan-art `color.wgsl`)

The original WESL module (a hand copy is `crate/tests/color_original.wgsl`) has five functions:

* `oklab(c)`: linear sRGB to OKLab (Björn Ottosson 2020): `lms = M₁ c`,
  `r = pow(max(lms, 0), 1/3)`, `lab = M₂ r`;
* `from_oklab(lab)`: the inverse, `r = M₂⁻¹ lab`, `lms = r · r · r`, `max(M₁⁻¹ lms, 0)`;
* `luma(c)`: the Rec. 709 luma `dot(c, (0.2126, 0.7152, 0.0722))`;
* `hash21(p)`: a hash of a 2-D point to `[0, 1]`, with `fract`;
* `value_noise(p)`: value noise, `mix` of the hashes of the four lattice points around `p`,
  with `floor`, `fract` and the cubic `f · f · (3 - 2 f)`.

All of it is `f32` arithmetic on vectors, so it fits the `f32` programs of the shared IR
(`Evidentc.Ir.F32Program`) after four rewrites, each described where it is used:

* Vectors (GAPS.md 25, 31): one program per output component (`oklab_l`, `oklab_a`, `oklab_b`,
  `from_oklab_r`, `from_oklab_g`, `from_oklab_b`); each program recomputes what the components
  share. `dot(x, y)` is written `(x₀ y₀ + x₁ y₁) + x₂ y₂`, left to right; WGSL does not fix
  the order or forbid fusion, so this is one reading of the original.
* Negative coefficients (GAPS.md 32): `x · (-k)` is written as a subtraction (`(a + x · (-k))`
  as `a - x · k`, and so on), not with the IR's negation. Under round to nearest even this gives
  the same value up to the sign of a zero result, because rounding is symmetric.
* `fract` (GAPS.md 29): `fract(x) = x - floor(x)` (`FExpr.fract`, WGSL's definition of
  `fract`), with the IR's `floor`.
* `pow(x, 1/3)` (GAPS.md 30): the IR has no `pow`, `cbrt`, `log` or bit cast from
  `f32` to `u32`. The cube root is `cbrtR`: an exact scaling of `x > 0` into `[1, 8)` by 7
  comparisons and multiplications by powers of two (`stages`), a cubic polynomial for
  `x^(-1/3)`, three Newton steps for the inverse cube root without division, `y = x z²`, and one
  correction of `y`; `0` for `x ≤ 0` and NaN. It approximates the real cube root
  (Ottosson's definition; within 0.9502 ULP by an exhaustive test, no proven bound), not the
  original's `pow(x, f32(1/3))` (`1/3` rounded to `f32` is `0.3333333432674408`), which is
  `x^(1/3) · x^(9.9e-9)`; the difference is measured.

`mix(a, b, t)` is written by WGSL's definition `a · (1 - t) + b · t`.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Color

open Evidentc Evidentc.Ir

/-! ## The cube root: stages of the exact scaling -/

/-- A stage of the scaling of `x > 0` into `[1, 8)`, with the threshold `2^t`. An up stage
multiplies `x` by `2^(3m)` when `x < 2^t` (and the scale by `2^-m`); a down stage multiplies `x`
by `2^-(3m)` when `x` is at least `2^t` (and the scale by `2^m`). Each stage folds the range of
`x` onto itself; each product is exact, since the factors are powers of two and the results are
normal numbers below `2^128` (`stages`). -/
structure Stage where
  up : Bool
  m : Nat
  t : Int

/-- `2^k` as a decimal `(n, e)`, `n / 10^e`, for `-149 ≤ k ≤ 66`: exactly `2^k / 1` or
`5^-k / 10^-k` when `n < 10^20` (`Binary32.literalOk`), so for `-28 ≤ k`; below that, `2^k 10^e`
rounded to an integer above `10^18`, which is within `10^-18` of `2^k` relative and so rounds
to the `f32` `2^k` (`stage_literals`). -/
def pow2Dec (k : Int) : Nat × Nat :=
  if 0 ≤ k then (2 ^ k.toNat, 0)
  else if k < -28 then
    let j := (-k).toNat
    let e := 30103 * j / 100000 + 19
    ((10 ^ e + 2 ^ (j - 1)) / 2 ^ j, e)
  else (5 ^ (-k).toNat, (-k).toNat)

/-- The seven stages; with `e` the exponent of `x` (`2^e ≤ x < 2^(e+1)`), the range of `e`
after each: down by `2^-117` from `2^-9` (`[-149, 127]` to `[-149, 10]`), up by `2^66` below
`2^-84` (`[-84, 10]`), up by `2^48` below `2^-36` (`[-36, 11]`), up by `2^24` below `2^-12`
(`[-12, 11]`), up by `2^12` below `1` (`[0, 11]`), down by `2^-6` from `2^6` (`[0, 5]`), down by
`2^-3` from `2^3` (`[0, 2]`). Every finite `x > 0` ends in `[1, 8)`, and every product is a
normal number (at least `2^-126`). No six stages of this kind reach `[1, 8)` from every
exponent: each at most halves the number of possible exponents, `277 > 3 · 2^6`. -/
def stages : List Stage :=
  [⟨false, 39, -9⟩, ⟨true, 22, -84⟩, ⟨true, 16, -36⟩, ⟨true, 8, -12⟩, ⟨true, 4, 0⟩,
   ⟨false, 2, 6⟩, ⟨false, 1, 3⟩]

/-- The coefficients of the cubic `x^(-1/3) ≈ c₀ - x (c₁ - x (c₂ - x c₃))` on `[1, 8)` (a
least-squares fit of the relative error, about 4%), as decimals `m / 10^9`. -/
def c0 : Nat × Nat := (1177948450, 9)
def c1 : Nat × Nat := (251669440, 9)
def c2 : Nat × Nat := (36038390, 9)
def c3 : Nat × Nat := (1912240, 9)
/-- `1/3` as a decimal; it rounds to the `f32` `0.33333334`. -/
def third : Nat × Nat := (3333333333, 10)

/-! ## The f32 reading (the model) -/

section Reading

variable {F : Type} (ops : Binary32Ops F)

/-- A decimal literal. -/
def d (k : Nat × Nat) : F := ops.ofDecimal k.1 k.2

def zero : F := ops.ofDecimal 0 0
def one : F := ops.ofDecimal 1 0

/-- `max(x, 0)`: `0` if `x < 0`, otherwise `x` (WGSL's `max` with `<` read as `ops.lt`). -/
def maxZero (x : F) : F := if ops.lt x (zero ops) then zero ops else x

/-- `fract(x) = x - floor(x)`. -/
def fractR (x : F) : F := ops.sub x (ops.floor x)

/-- `mix(a, b, t) = a · (1 - t) + b · t`. -/
def mixR (a b t : F) : F := ops.add (ops.mul a (ops.sub (one ops) t)) (ops.mul b t)

/-- One stage on `(x, s)`. -/
def stageR (st : Stage) (x s : F) : F × F :=
  if st.up then
    (if ops.lt x (d ops (pow2Dec st.t)) then ops.mul x (d ops (pow2Dec (3 * st.m))) else x,
     if ops.lt x (d ops (pow2Dec st.t)) then ops.mul s (d ops (pow2Dec (-st.m))) else s)
  else
    (if ops.lt x (d ops (pow2Dec st.t)) then x else ops.mul x (d ops (pow2Dec (-(3 * st.m)))),
     if ops.lt x (d ops (pow2Dec st.t)) then s else ops.mul s (d ops (pow2Dec st.m)))

/-- The stages in order, from `(x, s)`. -/
def stagesR : List Stage → F → F → F × F
  | [], x, s => (x, s)
  | st :: rest, x, s => stagesR rest (stageR ops st x s).1 (stageR ops st x s).2

/-- One Newton step for `z ≈ x^(-1/3)`: `z + z (1 - x z² z) / 3`. -/
def newtonR (x z : F) : F :=
  ops.add z (ops.mul (ops.mul z (ops.sub (one ops) (ops.mul (ops.mul x (ops.mul z z)) z)))
    (d ops third))

/-- The cube root of `x` in `[1, 8)`: the cubic, three Newton steps, `y = x z²` and the
correction `y - (y³ - x) z² / 3`. -/
def coreR (x : F) : F :=
  let z0 := ops.sub (d ops c0) (ops.mul x (ops.sub (d ops c1) (ops.mul x (ops.sub (d ops c2)
    (ops.mul x (d ops c3))))))
  let z1 := newtonR ops x z0
  let z2 := newtonR ops x z1
  let z3 := newtonR ops x z2
  let y := ops.mul (ops.mul x z3) z3
  ops.sub y (ops.mul (ops.mul (ops.sub (ops.mul (ops.mul y y) y) x) (ops.mul z3 z3)) (d ops third))

/-- The cube root: `0` unless `0 < x`; otherwise the scaled `x`'s cube root times the scale. -/
def cbrtR (x : F) : F :=
  if ops.lt (zero ops) x then
    ops.mul (coreR ops (stagesR ops stages x (one ops)).1) (stagesR ops stages x (one ops)).2
  else zero ops

/-- `(x · a + y · b) + z · c`. -/
def dotPPP (x y z : F) (a b c : Nat × Nat) : F :=
  ops.add (ops.add (ops.mul x (d ops a)) (ops.mul y (d ops b))) (ops.mul z (d ops c))

/-- `(x · a - y · b) + z · c`, which is `dot((x, y, z), (a, -b, c))`. -/
def dotPMP (x y z : F) (a b c : Nat × Nat) : F :=
  ops.add (ops.sub (ops.mul x (d ops a)) (ops.mul y (d ops b))) (ops.mul z (d ops c))

/-- `(x · a + y · b) - z · c`, which is `dot((x, y, z), (a, b, -c))`. -/
def dotPPM (x y z : F) (a b c : Nat × Nat) : F :=
  ops.sub (ops.add (ops.mul x (d ops a)) (ops.mul y (d ops b))) (ops.mul z (d ops c))

/-- `(y · b - x · a) - z · c`, which is `dot((x, y, z), (-a, b, -c))`. -/
def dotMPM (x y z : F) (a b c : Nat × Nat) : F :=
  ops.sub (ops.sub (ops.mul y (d ops b)) (ops.mul x (d ops a))) (ops.mul z (d ops c))

/-- `z · c - (x · a + y · b)`, which is `dot((x, y, z), (-a, -b, c))`. -/
def dotMMP (x y z : F) (a b c : Nat × Nat) : F :=
  ops.sub (ops.mul z (d ops c)) (ops.add (ops.mul x (d ops a)) (ops.mul y (d ops b)))

end Reading

/-! ## The constants of the original -/

/-- `M₁` of `oklab`, rows `l`, `m`, `s`. -/
def m1 : List ((Nat × Nat) × (Nat × Nat) × (Nat × Nat)) :=
  [((4122214708, 10), (5363325363, 10), (514459929, 10)),
   ((2119034982, 10), (6806995451, 10), (1073969566, 10)),
   ((883024619, 10), (2817188376, 10), (6299787005, 10))]

/-! ## The readings of the five functions -/

section Functions

variable {F : Type} (ops : Binary32Ops F)

/-- The `l`, `m`, `s` cube roots of `oklab`. -/
def oklabRoots (r g b : F) : F × F × F :=
  (cbrtR ops (maxZero ops (dotPPP ops r g b (4122214708, 10) (5363325363, 10) (514459929, 10))),
   cbrtR ops (maxZero ops (dotPPP ops r g b (2119034982, 10) (6806995451, 10) (1073969566, 10))),
   cbrtR ops (maxZero ops (dotPPP ops r g b (883024619, 10) (2817188376, 10) (6299787005, 10))))

def oklabL (r g b : F) : F :=
  dotPPM ops (oklabRoots ops r g b).1 (oklabRoots ops r g b).2.1 (oklabRoots ops r g b).2.2
    (2104542553, 10) (7936177850, 10) (40720468, 10)

def oklabA (r g b : F) : F :=
  dotPMP ops (oklabRoots ops r g b).1 (oklabRoots ops r g b).2.1 (oklabRoots ops r g b).2.2
    (19779984951, 10) (24285922050, 10) (4505937099, 10)

def oklabB (r g b : F) : F :=
  dotPPM ops (oklabRoots ops r g b).1 (oklabRoots ops r g b).2.1 (oklabRoots ops r g b).2.2
    (259040371, 10) (7827717662, 10) (8086757660, 10)

/-- The cubes `l³, m³, s³` of `from_oklab`. -/
def fromOklabCubes (l a b : F) : F × F × F :=
  let rl := ops.add (ops.add l (ops.mul a (d ops (3963377774, 10)))) (ops.mul b (d ops (2158037573, 10)))
  let rm := ops.sub (ops.sub l (ops.mul a (d ops (1055613458, 10)))) (ops.mul b (d ops (638541728, 10)))
  let rs := ops.sub (ops.sub l (ops.mul a (d ops (894841775, 10)))) (ops.mul b (d ops (12914855480, 10)))
  (ops.mul (ops.mul rl rl) rl, ops.mul (ops.mul rm rm) rm, ops.mul (ops.mul rs rs) rs)

def fromOklabR (l a b : F) : F :=
  maxZero ops (dotPMP ops (fromOklabCubes ops l a b).1 (fromOklabCubes ops l a b).2.1
    (fromOklabCubes ops l a b).2.2 (40767416621, 10) (33077115913, 10) (2309699292, 10))

def fromOklabG (l a b : F) : F :=
  maxZero ops (dotMPM ops (fromOklabCubes ops l a b).1 (fromOklabCubes ops l a b).2.1
    (fromOklabCubes ops l a b).2.2 (12684380046, 10) (26097574011, 10) (3413193965, 10))

def fromOklabB (l a b : F) : F :=
  maxZero ops (dotMMP ops (fromOklabCubes ops l a b).1 (fromOklabCubes ops l a b).2.1
    (fromOklabCubes ops l a b).2.2 (41960863, 10) (7034186147, 10) (17076147010, 10))

def lumaR (r g b : F) : F := dotPPP ops r g b (2126, 4) (7152, 4) (722, 4)

def hashR (px py : F) : F :=
  let qx := fractR ops (ops.mul px (d ops (1031, 4)))
  let qy := fractR ops (ops.mul py (d ops (1030, 4)))
  let dq := ops.add (ops.mul qx (ops.add qy (d ops (3333, 2)))) (ops.mul qy (ops.add qx (d ops (3333, 2))))
  let ax := ops.add qx dq
  let ay := ops.add qy dq
  fractR ops (ops.mul (ops.add ax ay) ax)

def noiseR (px py : F) : F :=
  let ix := ops.floor px
  let iy := ops.floor py
  let fx := ops.sub px ix
  let fy := ops.sub py iy
  let ux := ops.mul (ops.mul fx fx) (ops.sub (ops.ofDecimal 3 0) (ops.mul (ops.ofDecimal 2 0) fx))
  let uy := ops.mul (ops.mul fy fy) (ops.sub (ops.ofDecimal 3 0) (ops.mul (ops.ofDecimal 2 0) fy))
  let a := hashR ops ix iy
  let b := hashR ops (ops.add ix (one ops)) (ops.add iy (zero ops))
  let c := hashR ops (ops.add ix (zero ops)) (ops.add iy (one ops))
  let e := hashR ops (ops.add ix (one ops)) (ops.add iy (one ops))
  mixR ops (mixR ops a b ux) (mixR ops c e ux) uy

end Functions

/-! ## The IR programs -/

section Programs

def v (n : String) : FExpr := .var n
def l (k : Nat × Nat) : FExpr := .lit k.1 k.2
def lit0 : FExpr := .lit 0 0
def lit1 : FExpr := .lit 1 0

/-- `max(x, 0)` as a `selectLt`. -/
def maxZeroE (x : FExpr) : FExpr := .selectLt x lit0 lit0 x

/-- The declarations of one stage `i` (`x{i}`, `s{i}`, prefixed by `p`), reading `x`, `s`. -/
def stageDecls (p : String) (st : Stage) (x s : String) (i : Nat) : List (String × FExpr) :=
  let xi := s!"{p}x{i}"
  let si := s!"{p}s{i}"
  let c := l (pow2Dec st.t)
  if st.up then
    [(xi, .selectLt (v x) c (.mul (v x) (l (pow2Dec (3 * st.m)))) (v x)),
     (si, .selectLt (v x) c (.mul (v s) (l (pow2Dec (-st.m)))) (v s))]
  else
    [(xi, .selectLt (v x) c (v x) (.mul (v x) (l (pow2Dec (-(3 * st.m)))))),
     (si, .selectLt (v x) c (v s) (.mul (v s) (l (pow2Dec st.m))))]

/-- The declarations of the stages `i, i + 1, ...` from the variables `x`, `s`. -/
def stagesDecls (p : String) : List Stage → String → String → Nat → List (String × FExpr)
  | [], _, _, _ => []
  | st :: rest, x, s, i => stageDecls p st x s i ++ stagesDecls p rest s!"{p}x{i}" s!"{p}s{i}" (i + 1)

def newtonE (x z : String) : FExpr :=
  .add (v z) (.mul (.mul (v z) (.sub lit1 (.mul (.mul (v x) (.mul (v z) (v z))) (v z)))) (l third))

/-- The declarations of the cube root of the variable `x` into `{p}c`. -/
def cbrtDecls (p x : String) : List (String × FExpr) :=
  let xs := s!"{p}x{stages.length}"
  let ss := s!"{p}s{stages.length}"
  ((s!"{p}s0", lit1) :: stagesDecls p stages x s!"{p}s0" 1) ++
  [(s!"{p}z0", .sub (l c0) (.mul (v xs) (.sub (l c1) (.mul (v xs) (.sub (l c2) (.mul (v xs) (l c3))))))),
   (s!"{p}z1", newtonE xs s!"{p}z0"),
   (s!"{p}z2", newtonE xs s!"{p}z1"),
   (s!"{p}z3", newtonE xs s!"{p}z2"),
   (s!"{p}y", .mul (.mul (v xs) (v s!"{p}z3")) (v s!"{p}z3")),
   (s!"{p}w", .sub (v s!"{p}y") (.mul (.mul (.sub (.mul (.mul (v s!"{p}y") (v s!"{p}y")) (v s!"{p}y")) (v xs))
      (.mul (v s!"{p}z3") (v s!"{p}z3"))) (l third))),
   (s!"{p}c", .selectLt lit0 (v x) (.mul (v s!"{p}w") (v ss)) lit0)]

def dotPPPE (x y z : FExpr) (a b c : Nat × Nat) : FExpr :=
  .add (.add (.mul x (l a)) (.mul y (l b))) (.mul z (l c))
def dotPMPE (x y z : FExpr) (a b c : Nat × Nat) : FExpr :=
  .add (.sub (.mul x (l a)) (.mul y (l b))) (.mul z (l c))
def dotPPME (x y z : FExpr) (a b c : Nat × Nat) : FExpr :=
  .sub (.add (.mul x (l a)) (.mul y (l b))) (.mul z (l c))
def dotMPME (x y z : FExpr) (a b c : Nat × Nat) : FExpr :=
  .sub (.sub (.mul y (l b)) (.mul x (l a))) (.mul z (l c))
def dotMMPE (x y z : FExpr) (a b c : Nat × Nat) : FExpr :=
  .sub (.mul z (l c)) (.add (.mul x (l a)) (.mul y (l b)))

def rgbParams : List (String × Ty) := [("r", .f32), ("g", .f32), ("b", .f32)]

/-- The declarations of `oklab` up to the three cube roots `l_c`, `m_c`, `s_c`. -/
def oklabDecls : List (String × FExpr) :=
  [("lms_l", dotPPPE (v "r") (v "g") (v "b") (4122214708, 10) (5363325363, 10) (514459929, 10)),
   ("lms_m", dotPPPE (v "r") (v "g") (v "b") (2119034982, 10) (6806995451, 10) (1073969566, 10)),
   ("lms_s", dotPPPE (v "r") (v "g") (v "b") (883024619, 10) (2817188376, 10) (6299787005, 10)),
   ("pos_l", maxZeroE (v "lms_l")), ("pos_m", maxZeroE (v "lms_m")), ("pos_s", maxZeroE (v "lms_s"))] ++
  cbrtDecls "l_" "pos_l" ++ cbrtDecls "m_" "pos_m" ++ cbrtDecls "s_" "pos_s"

def oklabLProgram : F32Program :=
  ⟨rgbParams, [], oklabDecls,
   dotPPME (v "l_c") (v "m_c") (v "s_c") (2104542553, 10) (7936177850, 10) (40720468, 10)⟩
def oklabAProgram : F32Program :=
  ⟨rgbParams, [], oklabDecls,
   dotPMPE (v "l_c") (v "m_c") (v "s_c") (19779984951, 10) (24285922050, 10) (4505937099, 10)⟩
def oklabBProgram : F32Program :=
  ⟨rgbParams, [], oklabDecls,
   dotPPME (v "l_c") (v "m_c") (v "s_c") (259040371, 10) (7827717662, 10) (8086757660, 10)⟩

/-- The cube root on its own (`oklab_cbrt`), for its tests. -/
def cbrtProgram : F32Program := ⟨[("x", .f32)], [], cbrtDecls "" "x", v "c"⟩

def labParams : List (String × Ty) := [("l", .f32), ("a", .f32), ("b", .f32)]

/-- The declarations of `from_oklab` of the expressions `L`, `A`, `B` up to the cubes `cl`, `cm`,
`cs`. Other modules splice them to convert a declared colour. -/
def fromOklabDeclsOf (L A B : FExpr) : List (String × FExpr) :=
  [("rl", .add (.add L (.mul A (l (3963377774, 10)))) (.mul B (l (2158037573, 10)))),
   ("rm", .sub (.sub L (.mul A (l (1055613458, 10)))) (.mul B (l (638541728, 10)))),
   ("rs", .sub (.sub L (.mul A (l (894841775, 10)))) (.mul B (l (12914855480, 10)))),
   ("cl", .mul (.mul (v "rl") (v "rl")) (v "rl")),
   ("cm", .mul (.mul (v "rm") (v "rm")) (v "rm")),
   ("cs", .mul (.mul (v "rs") (v "rs")) (v "rs"))]

def fromOklabDecls : List (String × FExpr) := fromOklabDeclsOf (v "l") (v "a") (v "b")

/-- The linear `r` of `from_oklab` from the cubes, before `max(·, 0)`. -/
def fromOklabRLin : FExpr := dotPMPE (v "cl") (v "cm") (v "cs") (40767416621, 10) (33077115913, 10) (2309699292, 10)

def fromOklabRProgram : F32Program :=
  ⟨labParams, [], fromOklabDecls ++ [("lin", fromOklabRLin)], maxZeroE (v "lin")⟩
/-- The linear `g` of `from_oklab` from the cubes, before `max(·, 0)`. -/
def fromOklabGLin : FExpr := dotMPME (v "cl") (v "cm") (v "cs") (12684380046, 10) (26097574011, 10) (3413193965, 10)

def fromOklabGProgram : F32Program :=
  ⟨labParams, [], fromOklabDecls ++ [("lin", fromOklabGLin)], maxZeroE (v "lin")⟩
/-- The linear `b` of `from_oklab` from the cubes, before `max(·, 0)`. -/
def fromOklabBLin : FExpr := dotMMPE (v "cl") (v "cm") (v "cs") (41960863, 10) (7034186147, 10) (17076147010, 10)

def fromOklabBProgram : F32Program :=
  ⟨labParams, [], fromOklabDecls ++ [("lin", fromOklabBLin)], maxZeroE (v "lin")⟩

def lumaProgram : F32Program :=
  ⟨rgbParams, [], [], dotPPPE (v "r") (v "g") (v "b") (2126, 4) (7152, 4) (722, 4)⟩

/-- The declarations of `hash21(ex, ey)` into `{p}h`. -/
def hashDecls (p : String) (ex ey : FExpr) : List (String × FExpr) :=
  [(s!"{p}vx", .mul ex (l (1031, 4))),
   (s!"{p}qx", FExpr.fract (v s!"{p}vx")),
   (s!"{p}vy", .mul ey (l (1030, 4))),
   (s!"{p}qy", FExpr.fract (v s!"{p}vy")),
   (s!"{p}dq", .add (.mul (v s!"{p}qx") (.add (v s!"{p}qy") (l (3333, 2))))
      (.mul (v s!"{p}qy") (.add (v s!"{p}qx") (l (3333, 2))))),
   (s!"{p}ax", .add (v s!"{p}qx") (v s!"{p}dq")),
   (s!"{p}ay", .add (v s!"{p}qy") (v s!"{p}dq")),
   (s!"{p}w", .mul (.add (v s!"{p}ax") (v s!"{p}ay")) (v s!"{p}ax")),
   (s!"{p}h", FExpr.fract (v s!"{p}w"))]

def pParams : List (String × Ty) := [("px", .f32), ("py", .f32)]

def hashProgram : F32Program := ⟨pParams, [], hashDecls "" (v "px") (v "py"), v "h"⟩

def mixE (a b t : FExpr) : FExpr := .add (.mul a (.sub lit1 t)) (.mul b t)

def cubicE (f : String) : FExpr := .mul (.mul (v f) (v f)) (.sub (.lit 3 0) (.mul (.lit 2 0) (v f)))

/-- The declarations of `value_noise` of the variables `x`, `y`, each name prefixed by `p`, up to
the two mixes along `x` (`{p}m1`, `{p}m2`); the noise itself is `noiseResult p`. Other modules
splice them to compute the noise of a declared point. -/
def noiseDecls (p x y : String) : List (String × FExpr) :=
  [(s!"{p}ix", .floor (v x)), (s!"{p}iy", .floor (v y)),
   (s!"{p}fx", .sub (v x) (v s!"{p}ix")), (s!"{p}fy", .sub (v y) (v s!"{p}iy")),
   (s!"{p}ux", cubicE s!"{p}fx"), (s!"{p}uy", cubicE s!"{p}fy")] ++
  hashDecls s!"{p}a_" (v s!"{p}ix") (v s!"{p}iy") ++
  hashDecls s!"{p}b_" (.add (v s!"{p}ix") lit1) (.add (v s!"{p}iy") lit0) ++
  hashDecls s!"{p}c_" (.add (v s!"{p}ix") lit0) (.add (v s!"{p}iy") lit1) ++
  hashDecls s!"{p}d_" (.add (v s!"{p}ix") lit1) (.add (v s!"{p}iy") lit1) ++
  [(s!"{p}m1", mixE (v s!"{p}a_h") (v s!"{p}b_h") (v s!"{p}ux")),
   (s!"{p}m2", mixE (v s!"{p}c_h") (v s!"{p}d_h") (v s!"{p}ux"))]

/-- The noise after `noiseDecls p x y`: the mix along `y`. -/
def noiseResult (p : String) : FExpr := mixE (v s!"{p}m1") (v s!"{p}m2") (v s!"{p}uy")

def noiseProgram : F32Program := ⟨pParams, [], noiseDecls "" "px" "py", noiseResult ""⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("oklab_l", oklabLProgram), ("oklab_a", oklabAProgram), ("oklab_b", oklabBProgram),
   ("from_oklab_r", fromOklabRProgram), ("from_oklab_g", fromOklabGProgram),
   ("from_oklab_b", fromOklabBProgram), ("luma", lumaProgram), ("hash21", hashProgram),
   ("value_noise", noiseProgram), ("oklab_cbrt", cbrtProgram)]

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

theorem oklabLProgram_evalWith (r g b : F) :
    oklabLProgram.evalWith ops [.inr r, .inr g, .inr b] = some (oklabL ops r g b) := rfl
theorem oklabAProgram_evalWith (r g b : F) :
    oklabAProgram.evalWith ops [.inr r, .inr g, .inr b] = some (oklabA ops r g b) := rfl
theorem oklabBProgram_evalWith (r g b : F) :
    oklabBProgram.evalWith ops [.inr r, .inr g, .inr b] = some (oklabB ops r g b) := rfl
theorem fromOklabRProgram_evalWith (l a b : F) :
    fromOklabRProgram.evalWith ops [.inr l, .inr a, .inr b] = some (fromOklabR ops l a b) := rfl
theorem fromOklabGProgram_evalWith (l a b : F) :
    fromOklabGProgram.evalWith ops [.inr l, .inr a, .inr b] = some (fromOklabG ops l a b) := rfl
theorem fromOklabBProgram_evalWith (l a b : F) :
    fromOklabBProgram.evalWith ops [.inr l, .inr a, .inr b] = some (fromOklabB ops l a b) := rfl
theorem lumaProgram_evalWith (r g b : F) :
    lumaProgram.evalWith ops [.inr r, .inr g, .inr b] = some (lumaR ops r g b) := rfl
theorem hashProgram_evalWith (px py : F) :
    hashProgram.evalWith ops [.inr px, .inr py] = some (hashR ops px py) := rfl
theorem noiseProgram_evalWith (px py : F) :
    noiseProgram.evalWith ops [.inr px, .inr py] = some (noiseR ops px py) := rfl
theorem cbrtProgram_evalWith (x : F) :
    cbrtProgram.evalWith ops [.inr x] = some (cbrtR ops x) := rfl

end Eval

/-! ## Rust and WGSL -/

def rust (n : String) (p : F32Program) : Rust.F32FnDef := p.toRust n
def wgsl (n : String) (p : F32Program) : Wgsl.F32FnDef := p.toWgsl n

/-- The Rust AST of every program returns what the program returns, on every input and for every
binary32 interface (so, with the `_evalWith` theorems above, the reading). -/
theorem rust_evalF32 {F : Type} (ops : Binary32Ops F) {n : String} {p : F32Program}
    (h : (n, p) ∈ programs) (args : List (BitVec 32 ⊕ F)) :
    (rust n p).evalF32 ops args = p.evalWith ops args :=
  Ir.F32Program.toRust_evalF32 ops n p (program_checked h) args

theorem wgsl_evalF32 {F : Type} (ops : Binary32Ops F) {n : String} {p : F32Program}
    (h : (n, p) ∈ programs) (args : List (BitVec 32 ⊕ F)) :
    (wgsl n p).evalF32 ops args = p.evalWith ops args :=
  Ir.F32Program.toWgsl_evalF32 ops n p (program_checked h) args

/-- No `+`, `-`, `*` or `trunc` of the WGSL ASTs is a const-expression. -/
theorem wgsl_noConstArith {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    (wgsl n p).noConstArith = true :=
  Ir.F32Program.toWgsl_noConstArith n p (program_checked h)

/-! ## Properties under binary32 round to nearest even -/

/-- `max(v, 0)` is never below `0`, over every interface on which `0 < 0` is false. -/
theorem maxZero_not_lt {F : Type} (ops : Binary32Ops F) (h0 : ops.lt (zero ops) (zero ops) = false)
    (x : F) : ops.lt (maxZero ops x) (zero ops) = false := by
  unfold maxZero
  split
  · exact h0
  · next h => simpa using h

theorem rne_zero_not_lt : Binary32.lt (zero Binary32.rne) (zero Binary32.rne) = false := by decide

/-- Claim `from_oklab_not_negative`: under `Binary32.rne`, no component of `from_oklab` is below
`0` (it may be `-0` or a NaN), for every input. -/
theorem fromOklab_not_negative (l a b : BitVec 32) :
    Binary32.lt (fromOklabR Binary32.rne l a b) 0 = false ∧
    Binary32.lt (fromOklabG Binary32.rne l a b) 0 = false ∧
    Binary32.lt (fromOklabB Binary32.rne l a b) 0 = false :=
  ⟨maxZero_not_lt Binary32.rne rne_zero_not_lt _, maxZero_not_lt Binary32.rne rne_zero_not_lt _,
   maxZero_not_lt Binary32.rne rne_zero_not_lt _⟩

/-- The cube root is `0` wherever `0 < x` is false (`x ≤ 0` and NaN), over every interface. -/
theorem cbrt_of_not_pos {F : Type} (ops : Binary32Ops F) (x : F) (h : ops.lt (zero ops) x = false) :
    cbrtR ops x = zero ops := by
  simp [cbrtR, h]

/-- The `f32` bits of `2^e` for `-149 ≤ e ≤ 127` (subnormal below `-126`). -/
def pow2Bits (e : Int) : BitVec 32 :=
  if e < -126 then BitVec.ofNat 32 (2 ^ (e + 149).toNat) else BitVec.ofNat 32 ((e + 127).toNat * 2 ^ 23)

/-- The literals of the stages (`pow2Dec` of `t`, of `±3m` and of `∓m`) are the `f32` powers of
two they stand for under `Binary32.rne`, so every stage multiplies by a power of two
(`native_decide`). -/
theorem stage_literals :
    stages.all (fun st =>
      let lit (k : Int) := Binary32.rne.ofDecimal (pow2Dec k).1 (pow2Dec k).2 == pow2Bits k
      lit st.t && (if st.up then lit (3 * st.m) && lit (-st.m) else lit (-(3 * st.m)) && lit st.m)) = true := by
  native_decide

/-- Claim `cbrt_powers_of_eight`: under `Binary32.rne`, the cube root of `2^(3k)` is exactly
`2^k`, for every `f32` power of eight (`3k` from `-147` to `126`, subnormals included). This
checks every path of the scaling stages that a power of eight takes. By evaluation
(`native_decide`). -/
theorem cbrt_powers_of_eight :
    (List.range 92).all (fun i =>
      let k : Int := (i : Int) - 49
      cbrtR Binary32.rne (pow2Bits (3 * k)) == pow2Bits k) = true := by
  native_decide

/-- Claim `cbrt_cubes`: under `Binary32.rne`, the cube root of `n³` is exactly `n` for every
integer `0 ≤ n < 256` (`n³ < 2^24`, so `n³` is an `f32`). By evaluation (`native_decide`). -/
theorem cbrt_cubes :
    (List.range 256).all (fun n =>
      cbrtR Binary32.rne (Binary32.rne.ofDecimal (n ^ 3) 0) == Binary32.rne.ofDecimal n 0) = true := by
  native_decide

def one32 : BitVec 32 := 0x3F800000

/-- Claim `luma_white`: `luma(1, 1, 1)` is exactly `1.0` under `Binary32.rne` (`native_decide`). -/
theorem luma_white : lumaR Binary32.rne one32 one32 one32 = one32 := by native_decide

/-- Claim `oklab_white`: under `Binary32.rne`, `oklab(1, 1, 1)` is `(1.0, +0, 2^-24)`, and
`from_oklab` of that is `(1.0, 1.0 + 2^-23, 1.0 - 7 · 2^-24)` (`native_decide`). -/
theorem oklab_white :
    oklabL Binary32.rne one32 one32 one32 = one32 ∧
    oklabA Binary32.rne one32 one32 one32 = 0 ∧
    oklabB Binary32.rne one32 one32 one32 = 0x33800000 ∧
    fromOklabR Binary32.rne one32 0 0x33800000 = one32 ∧
    fromOklabG Binary32.rne one32 0 0x33800000 = 0x3F800001 ∧
    fromOklabB Binary32.rne one32 0 0x33800000 = 0x3F7FFFF9 := by
  native_decide

/-- Claim `black`: `oklab(0, 0, 0)`, `from_oklab(0, 0, 0)` and `luma(0, 0, 0)` are `+0` in every
component under `Binary32.rne` (`native_decide`). -/
theorem black :
    oklabL Binary32.rne 0 0 0 = 0 ∧ oklabA Binary32.rne 0 0 0 = 0 ∧ oklabB Binary32.rne 0 0 0 = 0 ∧
    fromOklabR Binary32.rne 0 0 0 = 0 ∧ fromOklabG Binary32.rne 0 0 0 = 0 ∧
    fromOklabB Binary32.rne 0 0 0 = 0 ∧ lumaR Binary32.rne 0 0 0 = 0 := by
  native_decide

/-- Claim `noise_at_lattice`: under `Binary32.rne`, `value_noise(i, j) = hash21(i, j)` for every
integer `i, j` in `[-16, 16]` (`native_decide`; 1089 points). -/
theorem noise_at_lattice :
    (List.range 33).all (fun i => (List.range 33).all fun j =>
      let x := Binary32.rne.sub (Binary32.rne.ofDecimal i 0) (Binary32.rne.ofDecimal 16 0)
      let y := Binary32.rne.sub (Binary32.rne.ofDecimal j 0) (Binary32.rne.ofDecimal 16 0)
      noiseR Binary32.rne x y == hashR Binary32.rne x y) = true := by
  native_decide

end KoukanEvident.Color
