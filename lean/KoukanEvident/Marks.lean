import Evidentc.Ir.RustLower
import Evidentc.Ir.WgslLower
import Evidentc.Ir.Exp
import KoukanEvident.Brush
import KoukanEvident.Color

/-!
# Four stroke marks of the painting-style shaders (koukan-art `marks.wgsl`)

The original WESL module (a hand copy is `crate/tests/marks_original.wgsl`) has four functions,
in stroke coordinates (`t` from `-1` at the entry to `1` at the exit, `v` across the stroke, `u`
along it):

* `cv_stroke_bend(v, t, bend, wide) = v - bend · t · t · 0.5 · wide`: the cross coordinate of a
  stroke that curves, a parabola in `t`;
* `cv_stroke_split(t, v, wide, speed, h2, h3)`: how much paint is left where a fast stroke breaks
  up into its bristles: the bristle tips end early (a value noise across the stroke), the tail
  lifts off from `cv_stroke_lift(speed)` on, and some bristles drop out there (`step` of a second
  noise);
* `cv_stroke_paint(a, t, speed, v, u, wide, h2, h3)`: the height of the paint layer: an amount that
  thins along the stroke (`pow(along, mix(1.2, 0.7, speed))`), a body and a ridge across it
  (`a` is the distance from the centre line, `0` to `1`), grooves of the bristles (`sin` of the
  cross coordinate, shaded by a value noise), and two heaps of paint at the entry and at the exit
  (`exp(-pow(w, 2.0))`);
* `cv_stroke_outline(u, v, half_w, end_len, soft, round_k, ragged, h)`: the coverage of a rounded
  rectangle (a signed distance, softened by `smoothstep`), whose half width wobbles along the
  stroke by the factor `1 + ragged · (2 · value_noise(...) - 1)`.

`cv_stroke_lift` is `KoukanEvident.Brush.liftR` and `value_noise` is `KoukanEvident.Color.noiseR`;
their programs are spliced in (`Brush.liftProgram.result`, `Color.noiseDecls`).

Everything is `f32` arithmetic on scalars, so `bend`, `split` and `outline` are each one `f32`
program of the shared IR (`Evidentc.Ir.F32Program`). The built-ins are written by their WGSL
definitions, one rounding per literal and operation, as in `KoukanEvident.Brush` (`mix`,
`smoothstep`, `clamp`, `max`) and:

* `min(a, b)` as `FExpr.min a b` (`b` if `b < a`, otherwise `a`);
* `abs(x)` as `x < 0 ? 0 - x : x`. For `x < 0`, `0 - x` is `-x` exactly; it differs from `abs`
  only on `-0` (it returns `-0`) and in the sign of a NaN;
* `step(e, 0.5)`, which is `1` if `e ≤ 0.5` and `0` otherwise (also on a NaN `e`), as
  `e < 0.50000006 ? 1 : 0`: `0.50000006` rounds to the `f32` after `0.5` (`step_edge_bits`), so
  `e < 0.50000006` is `e ≤ 0.5` for every `f32` `e`, NaN included;
* `length(q)` of a `vec2` as `sqrt(q.x · q.x + q.y · q.y)`, one reading of WGSL's
  `sqrt(dot(q, q))`;
* `x - (-s)` as `x + s` and `0 - (-s)` as `0 + s` (IEEE 754 defines `a - b` as `a + (-b)`);
  a literal that is an operand of arithmetic on literals alone is a declaration (`e055`, ...).

`cv_stroke_paint` calls `pow` with a non-integer exponent and `sin`, which the IR does not have
(GAPS.md 26, 30). It is split into the parts that the IR can express, and a caller composes them
with its own `pow` and `sin`:

```
let along = cv_stroke_paint_along(t);
let rise = pow(along, cv_stroke_paint_exponent(speed));
let wave = sin(cv_stroke_paint_phase(v, wide, h2));
cv_stroke_paint_compose(a, along, speed, u, wide, h3, rise, wave,
    cv_stroke_paint_start_heap(along), cv_stroke_paint_end_heap(along, speed))
```

The two heaps use evidentc's `exp` program (`Evidentc.Ir.Exp.program`, within `6 u` of `e^x` on
`|x| ≤ 87` by a theorem of evidentc's experiments, not the target's `exp`). `pow(w, 2.0)` is
`w · w`, as in `KoukanEvident.Brush`. The square `s` is clamped to `87` before the exponential, and
the heap is `0` from `s = 87` on (also for a NaN `s`): `exp` is only claimed on `|x| ≤ 87`, and
`e^-87 · 0.7` is below `2^-126`, so this changes only results below the smallest normal `f32`.

This module depends on Lean core and evidentc only (no mathlib).
-/

namespace KoukanEvident.Marks

open Evidentc Evidentc.Ir

/-- `0.50000006`, which rounds to the `f32` after `0.5` (`step_edge_bits`). -/
def stepEdge : Nat × Nat := (50000006, 8)

/-! ## The f32 reading (the model) -/

section Reading

variable {F : Type} (ops : Binary32Ops F)

def d (k : Nat × Nat) : F := ops.ofDecimal k.1 k.2

/-- `FExpr.min a b`: `b` if `b < a`, otherwise `a`. -/
def minR (a b : F) : F := if ops.lt b a then b else a

/-- `abs(x)` as `x < 0 ? 0 - x : x`. -/
def absR (x : F) : F := if ops.lt x (Brush.zero ops) then ops.sub (Brush.zero ops) x else x

/-- `smoothstep` from its numerator `x - lo` and denominator `hi - lo`. -/
def smoothR (n den : F) : F := Brush.cubicR ops (Brush.clamp01 ops (ops.div n den))

/-- `cv_stroke_bend(v, t, bend, wide)`. -/
def bendR (v t bend wide : F) : F :=
  ops.sub v (ops.mul (ops.mul (ops.mul (ops.mul bend t) t) (d ops (5, 1))) wide)

/-- `cv_stroke_split(t, v, wide, speed, h2, h3)`. -/
def splitR (t v wide speed h2 h3 : F) : F :=
  let sv := ops.div v (Brush.maxR ops wide (Brush.one ops))
  let bristle := Color.noiseR ops (ops.mul sv (d ops (14, 0))) (ops.mul h2 (d ops (7, 0)))
  let tip := ops.sub (Brush.one ops) (ops.mul (ops.mul (d ops (7, 1)) speed) bristle)
  let lift := Brush.liftR ops speed
  let tail := ops.mul (smoothR ops (ops.sub t lift) (ops.sub (Brush.one ops) lift)) speed
  let grain := Color.noiseR ops (ops.mul sv (d ops (9, 0))) (ops.mul h3 (d ops (5, 0)))
  let st := if ops.lt grain (d ops stepEdge) then Brush.one ops else Brush.zero ops
  let lo := ops.sub tip (d ops (5, 2))
  let fa := ops.sub (Brush.one ops) (smoothR ops (ops.sub t lo) (ops.sub tip lo))
  let fb := ops.sub (Brush.one ops) (ops.mul tail st)
  let fc := Brush.mixR ops (Brush.one ops)
    (smoothR ops (ops.sub bristle (d ops (25, 2))) (ops.sub (d ops (55, 2)) (d ops (25, 2)))) tail
  ops.mul (ops.mul fa fb) fc

/-- `cv_stroke_outline(u, v, half_w, end_len, soft, round_k, ragged, h)`. -/
def outlineR (u v halfW endLen soft roundK ragged h : F) : F :=
  let mh := Brush.maxR ops halfW (d ops (1, 3))
  let nz := Color.noiseR ops (ops.div u (ops.mul mh (d ops (14, 1)))) (ops.mul h (d ops (41, 0)))
  let hw := ops.mul mh (ops.add (Brush.one ops)
    (ops.mul ragged (ops.sub (ops.mul (d ops (2, 0)) nz) (Brush.one ops))))
  let r := minR ops (ops.mul hw roundK) (Brush.maxR ops endLen (Brush.zero ops))
  let qx := ops.sub (absR ops u) (ops.sub endLen r)
  let qy := ops.sub (absR ops v) (ops.sub hw r)
  let mx := Brush.maxR ops qx (Brush.zero ops)
  let my := Brush.maxR ops qy (Brush.zero ops)
  let len := ops.sqrt (ops.add (ops.mul mx mx) (ops.mul my my))
  let sd := ops.sub (ops.add len (minR ops (Brush.maxR ops qx qy) (Brush.zero ops))) r
  ops.sub (Brush.one ops) (smoothR ops (ops.add sd soft) (ops.add (Brush.zero ops) soft))

/-- `along = clamp((t + 1) · 0.5, 0, 1)` of `cv_stroke_paint`. -/
def alongR (t : F) : F := Brush.clamp01 ops (ops.mul (ops.add t (Brush.one ops)) (d ops (5, 1)))

/-- The exponent `mix(1.2, 0.7, speed)` of the amount. -/
def exponentR (speed : F) : F := Brush.mixR ops (d ops (12, 1)) (d ops (7, 1)) speed

/-- The argument `0 - min(s, 87)` of the exponential of a heap with the square `s`. -/
def heapArg (s : F) : F :=
  ops.sub (Brush.zero ops) (if ops.lt s (d ops (87, 0)) then s else d ops (87, 0))

/-- `exp(-s)` of a square `s`, `0` from `s = 87` on: evidentc's `exp` at `heapArg s` (`none`
where that program has none). -/
def heapExp (s : F) : Option F :=
  (Exp.value ops (heapArg ops s)).map fun e => if ops.lt s (d ops (87, 0)) then e else Brush.zero ops

/-- The square `((along - c) / s)²` of a heap, `pow(w, 2.0)` as `w · w`. -/
def heapSq (along : F) (c s : Nat × Nat) : F :=
  ops.mul (ops.div (ops.sub along (d ops c)) (d ops s)) (ops.div (ops.sub along (d ops c)) (d ops s))

/-- `start_heap = 0.7 · exp(-pow((along - 0.1) / 0.07, 2))`. -/
def startHeapR (along : F) : Option F :=
  (heapExp ops (heapSq ops along (1, 1) (7, 2))).map (ops.mul (d ops (7, 1)))

/-- `end_heap = 0.6 · (1 - speed) · exp(-pow((along - 0.9) / 0.05, 2))`. -/
def endHeapR (along speed : F) : Option F :=
  (heapExp ops (heapSq ops along (9, 1) (5, 2))).map
    (ops.mul (ops.mul (d ops (6, 1)) (ops.sub (Brush.one ops) speed)))

/-- The argument `v · (22 / max(wide, 1)) + h2 · 6` of the `sin` of the grooves. -/
def phaseR (v wide h2 : F) : F :=
  ops.add (ops.mul v (ops.div (d ops (22, 0)) (Brush.maxR ops wide (Brush.one ops))))
    (ops.mul h2 (d ops (6, 0)))

/-- The rest of `cv_stroke_paint`, given `along`, `rise = pow(along, exponent)`,
`wave = sin(phase)` and the two heaps. -/
def composeR (a along speed u wide h3 rise wave startHeap endHeap : F) : F :=
  let amount := Brush.mixR ops (Brush.one ops) (Brush.mixR ops (d ops (55, 2)) (d ops (2, 1)) speed) rise
  let ends := ops.mul (smoothR ops (ops.sub along (Brush.zero ops)) (ops.sub (d ops (1, 1)) (Brush.zero ops)))
    (ops.sub (Brush.one ops) (smoothR ops (ops.sub along (d ops (9, 1))) (ops.sub (Brush.one ops) (d ops (9, 1)))))
  let ridge := ops.mul (ops.mul (ops.mul amount (d ops (45, 2)))
      (smoothR ops (ops.sub a (d ops (35, 2))) (ops.sub (d ops (72, 2)) (d ops (35, 2)))))
    (ops.sub (Brush.one ops) (smoothR ops (ops.sub a (d ops (72, 2))) (ops.sub (Brush.one ops) (d ops (72, 2)))))
  let body := ops.mul amount
    (ops.sub (Brush.one ops) (smoothR ops (ops.sub a (d ops (55, 2))) (ops.sub (Brush.one ops) (d ops (55, 2)))))
  let grain := Color.noiseR ops
    (ops.mul (ops.div u (Brush.maxR ops wide (Brush.one ops))) (d ops (2, 0))) (ops.mul h3 (d ops (9, 0)))
  let groove := ops.mul (ops.mul (ops.mul (ops.add (d ops (4, 2))
      (ops.mul (d ops (14, 2)) (ops.sub (Brush.one ops) amount))) wave)
      (ops.add (d ops (5, 1)) (ops.mul (d ops (5, 1)) grain)))
    (ops.sub (Brush.one ops) a)
  ops.add (ops.mul (ops.add (ops.add body ridge) groove) ends)
    (ops.mul (ops.add startHeap endHeap) (ops.sub (Brush.one ops) (ops.mul a a)))

end Reading

/-! ## The IR programs -/

section Programs

def x (n : String) : FExpr := .var n
def l (k : Nat × Nat) : FExpr := .lit k.1 k.2
def lit0 : FExpr := .lit 0 0
def lit1 : FExpr := .lit 1 0

/-- The declarations `{q} = num / den`, `{u} = clamp({q}, 0, 1)`; `smoothE u` is the cubic. -/
def smoothDecls (q u : String) (num den : FExpr) : List (String × FExpr) :=
  [(q, .div num den), (u, FExpr.clamp (x q) lit0 lit1)]

def smoothE (u : String) : FExpr := Brush.cubicE u

/-- `abs(e)` as `e < 0 ? 0 - e : e`. -/
def absE (e : FExpr) : FExpr := .selectLt e lit0 (.sub lit0 e) e

def f32Params (ns : List String) : List (String × Ty) := ns.map fun n => (n, .f32)

def bendProgram : F32Program :=
  ⟨f32Params ["v", "t", "bend", "wide"], [], [],
   .sub (x "v") (.mul (.mul (.mul (.mul (x "bend") (x "t")) (x "t")) (l (5, 1))) (x "wide"))⟩

def splitProgram : F32Program :=
  ⟨f32Params ["t", "v", "wide", "speed", "h2", "h3"], [],
   [("mw", FExpr.max (x "wide") lit1),
    ("sv", .div (x "v") (x "mw")),
    ("b_px", .mul (x "sv") (.lit 14 0)),
    ("b_py", .mul (x "h2") (.lit 7 0))] ++
   Color.noiseDecls "b_" "b_px" "b_py" ++
   [("bristle", Color.noiseResult "b_"),
    ("tip", .sub lit1 (.mul (.mul (l (7, 1)) (x "speed")) (x "bristle"))),
    ("lift", Brush.liftProgram.result)] ++
   smoothDecls "q1" "u1" (.sub (x "t") (x "lift")) (.sub lit1 (x "lift")) ++
   [("tail", .mul (smoothE "u1") (x "speed")),
    ("g_px", .mul (x "sv") (.lit 9 0)),
    ("g_py", .mul (x "h3") (.lit 5 0))] ++
   Color.noiseDecls "g_" "g_px" "g_py" ++
   [("grain", Color.noiseResult "g_"),
    ("st", .selectLt (x "grain") (l stepEdge) lit1 lit0),
    ("lo", .sub (x "tip") (l (5, 2)))] ++
   smoothDecls "q2" "u2" (.sub (x "t") (x "lo")) (.sub (x "tip") (x "lo")) ++
   [("fa", .sub lit1 (smoothE "u2")),
    ("fb", .sub lit1 (.mul (x "tail") (x "st"))),
    ("e055", l (55, 2))] ++
   smoothDecls "q3" "u3" (.sub (x "bristle") (l (25, 2))) (.sub (x "e055") (l (25, 2))) ++
   [("fc", Brush.mixE lit1 (smoothE "u3") (x "tail"))],
   .mul (.mul (x "fa") (x "fb")) (x "fc")⟩

def outlineProgram : F32Program :=
  ⟨f32Params ["u", "v", "half_w", "end_len", "soft", "round_k", "ragged", "h"], [],
   [("mh", FExpr.max (x "half_w") (l (1, 3))),
    ("o_px", .div (x "u") (.mul (x "mh") (l (14, 1)))),
    ("o_py", .mul (x "h") (.lit 41 0))] ++
   Color.noiseDecls "o_" "o_px" "o_py" ++
   [("nz", Color.noiseResult "o_"),
    ("hw", .mul (x "mh") (.add lit1 (.mul (x "ragged") (.sub (.mul (.lit 2 0) (x "nz")) lit1)))),
    ("r", FExpr.min (.mul (x "hw") (x "round_k")) (FExpr.max (x "end_len") lit0)),
    ("qx", .sub (absE (x "u")) (.sub (x "end_len") (x "r"))),
    ("qy", .sub (absE (x "v")) (.sub (x "hw") (x "r"))),
    ("mx", FExpr.max (x "qx") lit0),
    ("my", FExpr.max (x "qy") lit0),
    ("len", .sqrt (.add (.mul (x "mx") (x "mx")) (.mul (x "my") (x "my")))),
    ("sd", .sub (.add (x "len") (FExpr.min (FExpr.max (x "qx") (x "qy")) lit0)) (x "r"))] ++
   smoothDecls "q" "us" (.add (x "sd") (x "soft")) (.add lit0 (x "soft")),
   .sub lit1 (smoothE "us")⟩

def alongProgram : F32Program :=
  ⟨f32Params ["t"], [], [], FExpr.clamp (.mul (.add (x "t") lit1) (l (5, 1))) lit0 lit1⟩

def exponentProgram : F32Program :=
  ⟨f32Params ["speed"], [], [], Brush.mixE (l (12, 1)) (l (7, 1)) (x "speed")⟩

/-- The declarations of `w = (along - c) / s`, its square `sq`, the clamped exponent `x` and
evidentc's `exp` of `x` (`t`, `k`, `r`, `p`). -/
def heapDecls (c s : Nat × Nat) : List (String × FExpr) :=
  [("w", .div (.sub (x "along") (l c)) (l s)),
   ("sq", .pow "w" 2),
   ("x", .sub lit0 (.selectLt (x "sq") (.lit 87 0) (x "sq") (.lit 87 0)))] ++
  Exp.program.decls

/-- The heap factor: the exponential, `0` from a square of `87` on. -/
def heapE : FExpr := .selectLt (x "sq") (.lit 87 0) Exp.program.result lit0

def startHeapProgram : F32Program :=
  ⟨f32Params ["along"], [], heapDecls (1, 1) (7, 2), .mul (l (7, 1)) heapE⟩

def endHeapProgram : F32Program :=
  ⟨f32Params ["along", "speed"], [], heapDecls (9, 1) (5, 2),
   .mul (.mul (l (6, 1)) (.sub lit1 (x "speed"))) heapE⟩

def phaseProgram : F32Program :=
  ⟨f32Params ["v", "wide", "h2"], [], [("gf", .div (.lit 22 0) (FExpr.max (x "wide") lit1))],
   .add (.mul (x "v") (x "gf")) (.mul (x "h2") (.lit 6 0))⟩

def composeProgram : F32Program :=
  ⟨f32Params ["a", "along", "speed", "u", "wide", "h3", "rise", "wave", "start_heap", "end_heap"], [],
   [("amount", Brush.mixE lit1 (Brush.mixE (l (55, 2)) (l (2, 1)) (x "speed")) (x "rise")),
    ("e01", l (1, 1))] ++
   smoothDecls "q1" "u1" (.sub (x "along") lit0) (.sub (x "e01") lit0) ++
   [("e09", l (9, 1))] ++
   smoothDecls "q2" "u2" (.sub (x "along") (x "e09")) (.sub lit1 (x "e09")) ++
   [("ends", .mul (smoothE "u1") (.sub lit1 (smoothE "u2"))),
    ("e072", l (72, 2))] ++
   smoothDecls "q3" "u3" (.sub (x "a") (l (35, 2))) (.sub (x "e072") (l (35, 2))) ++
   smoothDecls "q4" "u4" (.sub (x "a") (x "e072")) (.sub lit1 (x "e072")) ++
   [("ridge", .mul (.mul (.mul (x "amount") (l (45, 2))) (smoothE "u3")) (.sub lit1 (smoothE "u4"))),
    ("e055", l (55, 2))] ++
   smoothDecls "q5" "u5" (.sub (x "a") (x "e055")) (.sub lit1 (x "e055")) ++
   [("body", .mul (x "amount") (.sub lit1 (smoothE "u5"))),
    ("n_px", .mul (.div (x "u") (FExpr.max (x "wide") lit1)) (.lit 2 0)),
    ("n_py", .mul (x "h3") (.lit 9 0))] ++
   Color.noiseDecls "n_" "n_px" "n_py" ++
   [("grain", Color.noiseResult "n_"),
    ("groove", .mul (.mul (.mul (.add (l (4, 2)) (.mul (l (14, 2)) (.sub lit1 (x "amount")))) (x "wave"))
      (.add (l (5, 1)) (.mul (l (5, 1)) (x "grain")))) (.sub lit1 (x "a")))],
   .add (.mul (.add (.add (x "body") (x "ridge")) (x "groove")) (x "ends"))
     (.mul (.add (x "start_heap") (x "end_heap")) (.sub lit1 (.mul (x "a") (x "a"))))⟩

/-- Every program, with the name of its function. -/
def programs : List (String × F32Program) :=
  [("cv_stroke_bend", bendProgram), ("cv_stroke_split", splitProgram),
   ("cv_stroke_outline", outlineProgram), ("cv_stroke_paint_along", alongProgram),
   ("cv_stroke_paint_exponent", exponentProgram), ("cv_stroke_paint_start_heap", startHeapProgram),
   ("cv_stroke_paint_end_heap", endHeapProgram), ("cv_stroke_paint_phase", phaseProgram),
   ("cv_stroke_paint_compose", composeProgram)]

end Programs

theorem bend_checked : bendProgram.checked = true := by decide +kernel
theorem split_checked : splitProgram.checked = true := by decide +kernel
theorem outline_checked : outlineProgram.checked = true := by decide +kernel
theorem along_checked : alongProgram.checked = true := by decide +kernel
theorem exponent_checked : exponentProgram.checked = true := by decide +kernel
theorem startHeap_checked : startHeapProgram.checked = true := by decide +kernel
theorem endHeap_checked : endHeapProgram.checked = true := by decide +kernel
theorem phase_checked : phaseProgram.checked = true := by decide +kernel
theorem compose_checked : composeProgram.checked = true := by decide +kernel

/-- Every program passes evidentc's check (each evaluated by the kernel, `decide +kernel`). -/
theorem programs_checked : programs.all (fun p => p.2.checked) = true := by
  simp only [programs, List.all_cons, List.all_nil, bend_checked, split_checked, outline_checked,
    along_checked, exponent_checked, startHeap_checked, endHeap_checked, phase_checked,
    compose_checked, Bool.and_self]

theorem program_checked {n : String} {p : F32Program} (h : (n, p) ∈ programs) :
    p.checked = true := by
  have := programs_checked
  simp only [List.all_eq_true] at this
  exact this (n, p) h

/-! ## The programs return the readings, over every binary32 interface -/

section Eval

variable {F : Type} (ops : Binary32Ops F)

theorem bendProgram_evalWith (v t bend wide : F) :
    bendProgram.evalWith ops [.inr v, .inr t, .inr bend, .inr wide] =
      some (bendR ops v t bend wide) := rfl

set_option maxRecDepth 100000 in
theorem splitProgram_evalWith (t v wide speed h2 h3 : F) :
    splitProgram.evalWith ops [.inr t, .inr v, .inr wide, .inr speed, .inr h2, .inr h3] =
      some (splitR ops t v wide speed h2 h3) := rfl

set_option maxRecDepth 100000 in
theorem outlineProgram_evalWith (u v halfW endLen soft roundK ragged h : F) :
    outlineProgram.evalWith ops
        [.inr u, .inr v, .inr halfW, .inr endLen, .inr soft, .inr roundK, .inr ragged, .inr h] =
      some (outlineR ops u v halfW endLen soft roundK ragged h) := rfl

theorem alongProgram_evalWith (t : F) :
    alongProgram.evalWith ops [.inr t] = some (alongR ops t) := rfl

theorem exponentProgram_evalWith (speed : F) :
    exponentProgram.evalWith ops [.inr speed] = some (exponentR ops speed) := rfl

theorem phaseProgram_evalWith (v wide h2 : F) :
    phaseProgram.evalWith ops [.inr v, .inr wide, .inr h2] = some (phaseR ops v wide h2) := rfl

set_option maxRecDepth 100000 in
theorem composeProgram_evalWith (a along speed u wide h3 rise wave startHeap endHeap : F) :
    composeProgram.evalWith ops [.inr a, .inr along, .inr speed, .inr u, .inr wide, .inr h3,
        .inr rise, .inr wave, .inr startHeap, .inr endHeap] =
      some (composeR ops a along speed u wide h3 rise wave startHeap endHeap) := rfl

/-- The value of a heap program, as its evaluation leaves it (the exponential's conversion and bit
cast as `Option` binds, then the selection and the factor `c`), is `heapExp` scaled by `c`. -/
theorem heap_chain (s c : F) :
    ((((((ops.toU32 (Exp.tVal ops (heapArg ops s))).bind fun w => pure (w <<< 23)).bind
        ops.ofBits).bind fun sc =>
          pure (ops.mul (Exp.pVal ops (Exp.rVal ops (heapArg ops s)
            (Exp.kVal ops (Exp.tVal ops (heapArg ops s))))) sc)).bind fun vt =>
          pure (if ops.lt s (d ops (87, 0)) then vt else Brush.zero ops)).bind fun q =>
          pure (ops.mul c q)) =
      (heapExp ops s).map (ops.mul c) := by
  simp only [heapExp, Exp.value, Exp.sVal]
  cases ops.toU32 (Exp.tVal ops (heapArg ops s)) with
  | none => rfl
  | some w => cases h : ops.ofBits (w <<< 23) <;> simp [Option.bind, h]

theorem startHeapProgram_evalWith (along : F) :
    startHeapProgram.evalWith ops [.inr along] = startHeapR ops along :=
  heap_chain ops (heapSq ops along (1, 1) (7, 2)) (d ops (7, 1))

theorem endHeapProgram_evalWith (along speed : F) :
    endHeapProgram.evalWith ops [.inr along, .inr speed] = endHeapR ops along speed :=
  heap_chain ops (heapSq ops along (9, 1) (5, 2)) (ops.mul (d ops (6, 1)) (ops.sub (Brush.one ops) speed))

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

/-! ## Properties -/

/-- `abs` as written returns `0 - x` below `0` and `x` otherwise, over every interface; under
`Binary32.rne` it differs from `abs` only on `-0` (and in the sign of a NaN). -/
theorem absR_cases {F : Type} (ops : Binary32Ops F) (v : F) :
    (ops.lt v (Brush.zero ops) = true ∧ absR ops v = ops.sub (Brush.zero ops) v) ∨
    (ops.lt v (Brush.zero ops) = false ∧ absR ops v = v) := by
  unfold absR
  cases h : ops.lt v (Brush.zero ops) <;> simp

/-- Claim `step_edge_bits`: the literal `0.50000006` rounds to `0x3F000001`, the `f32` after
`0.5` (`0x3F000000`), under `Binary32.rne` (`decide +kernel`). So `e < 0.50000006` holds exactly when
`e ≤ 0.5` for every `f32` `e` (no `f32` lies between the two), and is false on a NaN. -/
theorem step_edge_bits :
    Binary32.rne.ofDecimal stepEdge.1 stepEdge.2 = 0x3F000001 ∧
    Binary32.rne.ofDecimal 5 1 = 0x3F000000 := by
  decide +kernel

end KoukanEvident.Marks
