# Gaps found while porting a xoshiro128++ / SplitMix64 generator to evidentc

Each item is written so that it can be filed as an issue on its own. The items were found
at evidentc revision `e2985cd300890e2b8b2af74e71a0d29d5f0ad3f9`; the project now builds on
`fee578cefa04ec2d875954e787448a3b29d0167f` (takakazu main, Lean v4.36.0; mathlib v4.36.0 for
the packages `lean/energy` and `lean/km-real`). From `3dfc178` to `6c33f2d` no Lean source of this project changed,
and of the generated files only the evidentc commit in the manifests changed; in that range the
binary32 model moved into the library evident (the former evident-std) and keeps its `Evidentc`
names as aliases. From `6c33f2d` to `fee578c`, too, no Lean source of this project changed, and of
the generated files only that commit. In that range the definitions, semantics and checks of the IR
are the same, and no item below was found to have changed (items 10 and 11 are not about the IR and
were not checked again); the checked lowerings (`toRust?`, `toWgsl?`) now also refuse
a function name that is not a `Target.validName` (#817), which this project's names are. The
library gained static counts of a `u32` program before lowering (`Evidentc.Backend.Count`, #806),
the choice of a realization by its quality (#836 to #839), a check of generation requests (#854,
#858), and requirements that name the assumptions, the subject and the input range they accept
(#792, #795, #799); this project uses none of them. The pin `3aeb137` was on Lean v4.19.0. From
`7b452cb` to `3aeb137` only a proof inside evidentc changed (a lemma now taken from Lean core). Since
the pin `010a406`, the library has `FExpr.maxNum` and `FExpr.minNum` with the semantics of Rust's `f32::max` and
`f32::min` (#479, refs #453; items 37 and 44), `FExpr.selectLe` and `FExpr.step` (#473; #456
closed; item 40), the renaming of an `f32` program's declarations, so that `exp` can be spliced under
a prefix (#472; #457 closed; item 41), the exponent field of an `f32` value as a `u32` value
(`FExpr.exponentField`, #476; part of item 30), names compared through their `Nat` codes in the
checks of the IR (#468, #477; #460 closed; item 43), and the assumed operations of the `f32` IR
(#488). This project uses none of them yet. The interface `Binary32Ops` gained the field
`exponentField`, so `KoukanEvident.F32.opsWith` now supplies it (`Binary32.exponentField`, which
rounds nothing); the only other Lean change was the pin, then a literal in `Main.lean` (the manifests
now take it from `lean/lake-manifest.json`). `check.sh lean gen` builds the proofs at this pin and
fails if any generated file differs from the committed one, whose only change is the pin it
records. The pin `010a406` brought `floor` in the `f32` IR, with `fract` as `x - floor(x)` (#409,
item 29), an interval for `u32` subtraction in the index analysis of indexed programs (#466, item
34), and negation in the `f32` IR, with negative constants written as negated literals (#459, item
32); this project uses `floor` and negation, not yet the interval, and `opsWith` supplies
`Binary32.neg` and `Binary32.floor`. The generated files, `cost.json` and `wgsl-cost.json` were
unchanged by that move except for the pin they record, and the printed axioms were the same as at
`f6d73727`. At `6c33f2d` the library also has scalar parameters of indexed programs (#598, item 21), the
per-cell storage lowering (#655, item 20), `f32` programs with several results (#654, item 31), `mix`
and `smoothstep` by their formulas (#653, item 35) and an `exp` with a value on every `f32` input
(#656, item 39), which were experiments at earlier pins; this project uses none of them yet. `ln`,
`sin` and `cos` (#411, #415) are still experiments under takakazu's `experiments/`, not in the library
(item 26). The pin `f6d73727` brought wrapping `u32`
subtraction in the core IR (#350), a NaN result of each target stated as any NaN and `f32` results
compared with bit equality up to NaN (#366, #370, #379, #412; closes #358, item 22), and declared
success and failure outcomes (`Evidentc.Outcomes`, #380). The generated files and
`cost.json` were unchanged by that move except for the pin they record. The pins before that were
`cebfafab` (with #346, which moved `f32`
comparison and `selectLt` into the core IR) and earlier ones (#128; #89 added wrapping `+`,
`*` and `rotl` to `Evidentc.Ir` with proven Rust and WGSL lowerings, #90 added `f32`, #113
indexed `f32` programs over several arrays, #126 `u64` values as proven pairs of `u32` words,
#128 sharing of subexpressions across the declarations at the end of a body).
After the earlier pin `2dfc7cbe`, takakazu also made the checks of every IR
program stricter (#116: names must be identifiers that are not keywords; #120: no repeated
declaration, and Rust integer literals are printed with the suffix `u32`; #121: every name read
or assigned must be in scope), which this project's programs pass unchanged; the only change
they made to the generated files is the `u32` suffix. takakazu #123 (closes #80) records a static
operation count of every generated function; this project records it for its functions on words
in `crate/cost.json` (`Evidentc.Cost`), with the per-word functions that the multi-word functions
replaced as the baseline. Items 12 to 18 come
from the sky formula and are in the second part; item 19 from proving the generator's `f32`
functions exact; items 20 to 23 from the water surface grid, in the third part (item 45 from its subnormal floor, also there); items 24 to 28
from the painting-medium shaders of koukan-art (the ink absorption of the ink-wash medium), in the
fourth part; items 29 to 33 from the colour and noise helpers of the same shaders (OKLab, luma,
hash and value noise), in the fifth part; item 34 from moving the pin to `f6d7372`; items 35 to 37
from the brush stroke and the colour grading, in the sixth part; items 38 to 41 from the stroke marks, in
the seventh part; item 42 from the tone steps of a woodblock print, in the eighth part; item 43 from the pond reflection, in the ninth part; item 44 from the pigment mixing, in the tenth part. "Available at
the pin" means that the pinned evidentc has the feature and, unless the item says otherwise, this project does
not use it yet. "Workaround" describes what a
generator outside evidentc had to do instead; none of the workarounds is proven at the level
of the evidentc lowerings unless stated. "Status" gives the takakazu issue or pull request
that tracks or resolved the item; whether an issue is open or closed is as of 2026-12-22.

| Item | Status |
|---|---|
| 1. No wrapping `+` and `*` in the IR | resolved by takakazu #89 |
| 2. No `u32` `+` and `*` in the Rust and WGSL ASTs | resolved by takakazu #89 |
| 3. No 64-bit integers | resolved by takakazu #126 (closes #71): pairs of `u32` words, not an IR type; used here |
| 4. No rotation | resolved by takakazu #89 |
| 5. One `u32` result per program | resolved by takakazu #100 (`ArrayProgram`); used here for the seeding, `mix64` and `xorshift64`, not for the state update |
| 6. `let mut` for every declaration | resolved by takakazu #118 (closes #76); used here |
| 7. Dead assignments in per-word programs | resolved here by multi-result programs (takakazu #100) for the seeding, `mix64` and `xorshift64`; takakazu #118 rejects unread values but does not remove them, so `unit_of` still trims by hand |
| 8. `f32` conversion, subtraction, bit casts | conversion and subtraction resolved by takakazu #90 (used here); bit casts open |
| 9. Branches, comparisons, loops, remainder | comparison, select, `%` and constant-bound loops available at the pin (takakazu #106, #109); comparison and select used by the seeding (the carry of `Evidentc.Ir.U64`), loops by the water step |
| 10. GPU harness for one-word kernels only | available at the pin (takakazu #100 closed #78); this project keeps its own harness |
| 11. Static test evidence in manifests | available at the pin (takakazu #122, closes #79); not used here |
| 12. No `f32` local variables | available at the pin (takakazu #99); not used by the sky formula, used by the later `f32` programs. Shared subexpressions: takakazu #124 and #128 applied to the multi-result `u32` programs (each 16-bit partial product now computed once); #125 (`f32`) not applied; #83 open |
| 13. No integer power with a fixed rounding; build-dependent originals | power available at the pin (takakazu #108); not used by the sky formula, used for squares (`FExpr.pow w 2`) by the brush stroke and the stroke marks |
| 14. No error bound against the real numbers | resolved by takakazu #73, #97 in `experiments/binary32-real` (not in the library; needs mathlib); not used here; composition across programs: open, takakazu #86 |
| 15. The binary32 model cannot be evaluated by the kernel | available at the pin (takakazu #103, `decide +kernel`); `band_error_bound` still uses `native_decide` |
| 16. No model of the WGSL accuracy allowances | resolved by takakazu #73, #97 in `experiments/binary32-real` (`AllowedOps`); WGSL's allowances assumed, not proven; not used here |
| 17. No transcendental functions, comparisons or `f64` | partly available at the pin: comparison and what is defined from it (item 24; takakazu #77 closed), `exp` (item 26); missing: `abs`, real `pow` (item 30), `sin` and `cos` in the library (item 26), `asin`, `f64` |
| 18. The exact reading needs mathlib | new |
| 19. No core-only lemma that a scaled integer is exactly representable | new (related: takakazu #93) |
| 20. Indexed programs lower to one serial loop over function-scope arrays | available at the pin (`Evidentc.Ir.Storage`, takakazu #655; #356 closed), under a per-cell check; not used here |
| 21. No scalar parameters in indexed programs | available at the pin (`Evidentc.Ir.ParamProgram`, takakazu #598, and a uniform binding in `Evidentc.Ir.Storage`, #655; #357 closed); a `u32` parameter needs a clamp to be used in an index; not used here |
| 22. Rust's NaN bits are not a function of the operands | resolved by takakazu #366, #370, #379, #412 (closes #358): NaN results are stated as any NaN; this project's water test already compares that way |
| 23. The exact reading of an indexed program is stated by hand | new (related: item 18) |
| 24. No `f32` comparison, `select`, `min`, `max`, `clamp` or `abs` | partly resolved by takakazu #346 (#339 is open): `selectLt`, `max`, `min` and `clamp` used here; `step` (item 40) and `smoothstep` (item 35) available at the pin, not used here; `abs` missing |
| 25. No vector types | new (related: takakazu #172) |
| 26. No `log`, `sin`, `cos`, `atan2`, real `pow`, `floor` or `fract` | `exp` available at the pin (`Evidentc.Ir.Exp`, used here; takakazu #94 closed); `floor` and `fract` available at the pin and used here (takakazu #409, item 29); `ln`, `sin`, `cos`: experiments at the pin (#411, #415), not in the library, although takakazu #340 is closed; `atan2` and real `pow` missing |
| 27. Shader inputs other than scalar parameters | new |
| 28. A library program cannot be called, only spliced | new (related: takakazu #86) |
| 29. No `floor` or `fract` | resolved by takakazu #409 (refs #340): `FExpr.floor` and `FExpr.fract` used here |
| 30. No cube root, real `pow` or bit cast from `f32` to `u32` | open: takakazu #440 (#340 asks for `log`, `sin`, `cos`, `floor`, `fract`, not these; the bit cast is the open half of item 8); the exponent field alone is available at the pin (`FExpr.exponentField`, #476), not used here; worked around with exact scaling and Newton steps |
| 31. An `f32` program returns one value | available at the pin (`Evidentc.Ir.F32ArrayProgram`, takakazu #654; #441 is still open), as an array, not a `vec3`; not used here (related: item 25) |
| 32. No negation or negative `f32` literals | resolved by takakazu #459 (refs #442): `FExpr.neg` used here (grading literals, sumi, stroke marks); the colour helpers keep subtractions for negative coefficients |
| 33. WGSL compilers may reassociate | open: takakazu #443 (related: item 16) |
| 34. `u32` subtraction has no interval in an index | resolved by takakazu #466 (refs #445): `Expr.bound` has a case for `a - b`; not used here, the water step keeps its wrapping sums |
| 35. No `mix` or `smoothstep` with a fixed formula | available at the pin (`Evidentc.Ir.MixSmoothstep`, takakazu #653; #451 is still open); not used here: both are written by their WGSL definitions |
| 36. Arithmetic on literals alone needs a declaration | closed: takakazu #452, by documenting the idiom of a declaration per literal operand (#474), which is the workaround used here |
| 37. No IEEE 754 `maxNum` / `minNum` (Rust's `f32::max`, `f32::min`) | available at the pin (`FExpr.maxNum` and `FExpr.minNum`, takakazu #479; #453 is still open); not used here; worked around where one operand is a literal |
| 38. A missing built-in keeps a whole function out of the IR | partly available at the pin (`Evidentc.Assumed`, takakazu #488; #454 is still open): calls of one argument, so `sin` but not `pow`; not used here (related: items 26, 28, 30); worked around by generating the parts around `pow` and `sin` |
| 39. `Exp.program` has no value a little below `-87` | available at the pin (`Evidentc.Ir.ExpTotal`, takakazu #656; #455 closed); not used here: worked around with a clamp and a selection (the stroke-mark heaps and the sumi ink) |
| 40. No `≤` comparison, so no `step` that holds on NaN | resolved by takakazu #473 (#456 closed; related: item 24): `FExpr.selectLe` and `FExpr.step` available at the pin, not used here; worked around with the literal after `0.5` |
| 41. `Exp.program` cannot be spliced twice into one program | resolved by takakazu #472 (#457 closed; related: item 28): declarations can be renamed and `exp` spliced under a prefix, at the pin, not used here; worked around with one program per exponential |
| 42. `smoothstep` with edges that are not literals has no precondition | new (related: item 35); the formula is used and its value where WGSL has none is recorded; the same lack for parameter ranges in `vignette_radius` and the pond is worked around with guards (koukan #33) |
| 43. The kernel check of `F32Program.checked` grows to about 10 GB for a spliced program | closed: takakazu #460 by #468 and #477 (names compared through their codes; related: items 28, 31); the module is still built alone; at the pin `6c33f2d` it peaked at 2.80 GiB in one run |
| 44. `max` of two variables has no form that keeps the original's value on a NaN | partly available at the pin (`FExpr.maxNum`, takakazu #479; #453 is still open; related: items 24, 37); not used here; WGSL's definition is used and what it gives on a NaN is proved and measured |
| 45. No flush-to-zero arithmetic and no statement about underflow | new (koukan #30; related: item 23); worked around with a separate flush of the subnormal heights, proven under `Binary32.rne` only |

## 1. The straight-line IR has no wrapping addition or multiplication

Status: resolved by takakazu #89. The output word, the seeding words, `mix64` and `mix32`
(through pairs of words) are now `Evidentc.Ir` programs, lowered by the proven lowerings;
the local IR described below was removed. The text below describes the revision
`e2985cd3`.

`Evidentc.Ir.Expr` has `^`, `<<` and `>>` only. Every expression it can write is an affine
function over GF(2) of its arguments, so wrapping `+` and `*` on `u32` cannot be encoded in
it at all, not even at a cost. This rules out common integer kernels: the `++` and `**`
scramblers of the xoshiro family, SplitMix and other multiply-xorshift finalizers, hash
mixers, linear congruential generators.

Workaround: a local copy of the IR with `add` and `mul` (`BitVec 32` semantics), with the
same shape as `Evidentc.Ir` and the same check that every shift amount is below 32 and
reads a variable, plus the rule that every `+` and `*` has an operand that reads a variable
(so no arithmetic is a WGSL const-expression, whose overflow is a shader-creation error).

Request: add wrapping `+` and `*` (and probably `&`, `|`, `-`) to `Evidentc.Ir` with their
lowerings and lowering theorems.

## 2. The Rust and WGSL ASTs have no `u32` addition or multiplication

Status: resolved by takakazu #89 (`wrapping_add` and `wrapping_mul` in the Rust AST, `+` and
`*` in the WGSL AST, with `Evidentc.Ir.Program.toWgsl_noConstArith` for the
const-expression rule). The text below describes the revision `e2985cd3`.

`Evidentc.Rust.BinOp` and `Evidentc.Wgsl.BinOp` have `mul` only for `f32`, and no `add`.
Rust needs `wrapping_add` / `wrapping_mul` (plain `+` and `*` panic on overflow in debug
builds); WGSL `+` and `*` on `u32` wrap at run time but are an error when both operands are
const-expressions and the result overflows.

Workaround: the local IR above prints text directly (no target AST, no target semantics,
no lowering theorem). The equivalence of the printed code with the IR is only tested.

## 3. No 64-bit integers, and no proven lowering of them to 32-bit words

Status: resolved by takakazu #126 (closes #71). evidentc decided that `u64` is a modelling
pattern over the `u32` IR, not a type of the IR: a program keeps each 64-bit value in two
`u32` variables `n_hi`, `n_lo` and computes with the pair expressions of `Evidentc.Ir.U64`
(`+` with a carry by an unsigned comparison and `select`, `*` from 16-bit partial products,
`^`, shifts by every constant below 64, halves), each proven to compute the `BitVec 64`
operation (`Pair.eval_add`, `Pair.eval_mul`, ...) without `bv_decide`. The existing lowering
theorems then cover the Rust and WGSL functions unchanged, and both targets compute through the
same `u32` operations (the generated Rust does not use its native `u64`).

This project now writes the seeding, `mix64`, `unit_of` and `xorshift64` programs with these
expressions (`KoukanEvident/Pair.lean`, `Kernel.lean`), and its own pair arithmetic is gone.
The generated functions changed in text (a declaration per half of each intermediate value,
`if`/`select` for the carry, four 16-bit partial products per `mulHi` where the old text
reused three temporaries) and return the same words: the model vectors are byte-identical
and the CPU and lavapipe comparisons with the original pass. The proofs got stronger: no
theorem on the seeding path depends on `Lean.ofReduceBool` any more (the zero-fallback lemmas
in `Model.lean` were also moved from `bv_decide` to `omega`), and the symbolic evaluation
that needed 8,000,000 heartbeats is gone. Afterwards the seeding, `mix64` and `xorshift64`
became multi-result programs with the rewrite of takakazu #124 applied (items 5, 7 and 12).
A product declared in the body computed two of its four partial products twice, since the
rewrite of #124 shared subexpressions of the results only; with takakazu #128 each partial
product is computed once (item 12).

The text below describes the revision `2dfc7cbe`.

WGSL has no 64-bit integer type, and the IR has only 32-bit words. Algorithms specified on
`u64` (SplitMix64 seeding, xorshift64) need an encoding as pairs of words. Each generator
that needs it has to write and prove this itself.

Workaround (proven): pairs `(lo, hi)` with 64-bit `+` (carry from 16-bit halves, because the
IR has no comparison), xor-shifts by constants, and multiplication by any 64-bit value
(32 x 32 -> 64 from 16-bit partial products), each proven equal to the 64-bit operation for
every input. Proof note: the multiplication goes through `omega` on natural numbers with
the partial products as atoms, and the lemmas are stated for an arbitrary multiplier: an
earlier version stated with the concrete multiplier made the kernel fail with "deep recursion"
while checking it. `bv_decide` was not tried for the multiplication.

Request: a shared, proven multi-word layer (u64 as pairs of u32) with lowerings, so that a
model can be written on `BitVec 64` and still run on WGSL.

## 4. No rotation

Status: resolved by takakazu #89 (`Evidentc.Ir.Expr.rotl` by 1 to 31, lowered to
`rotate_left` in Rust and to two shifts and a xor in WGSL). The output word and the state
update now use it, and their proofs no longer need `bv_decide`. The text below describes the
revision `e2985cd3`.

There is no rotate operation. A rotation by a constant can be written
`(x << k) ^ (x >> (32 - k))`, which is correct but must be proven per use (here with
`bv_decide`, so the proof depends on `Lean.ofReduceBool`), repeats the operand, and prints
less readable code than `x.rotate_left(k)`.

Request: a `rotl`/`rotr` by a constant, lowered to `rotate_left` in Rust and to shifts in
WGSL, with a lowering theorem.

## 5. One `u32` result per program; no multi-word state, arrays or in-place update

Status: resolved by takakazu #100 (`Evidentc.Ir.ArrayProgram`, with proven Rust and WGSL
lowerings to functions that return `[u32; N]` and `array<u32, N>`, and an in-place lowering).
The seeding, `mix64` and `xorshift64` now each are one `ArrayProgram` that returns all their
words (`KoukanEvident/Array.lean`), so each SplitMix64 output is computed once per call; the
static cost of the seeding fell from 70 to 36 `u32` products (`crate/cost.json`). The fixed
text that calls them takes the array apart. The xoshiro128++ state update is still four
per-word programs (its words share no work: each is one to three operations) and is not
lowered in place; that would be a further use of the same feature. The text below describes
the revision `e2985cd3`.

A program returns one `u32`. A generator whose state has several words (four for
xoshiro128) needs one program per output word, and the code that calls them and stores the
new state (`&mut self` in Rust, `ptr<function, vec4<u32>>` in WGSL) is unproven fixed text.
Computations shared by several words are duplicated (here each SplitMix64 output is computed
twice, once per word).

Request: programs with several results (or a fixed-size array / struct result), and a
proven lowering of a state-update function to an in-place update.

## 6. The Rust lowering prints every declaration as `let mut`

Status: resolved by takakazu #118 (closes #76): a declaration that no later statement
assigns is printed as `let`, in Rust and WGSL, with a proof that this printing has the same
meaning. The seeding, `mix64` and `xorshift64` programs now declare each intermediate value
once (as `let`) and no longer reuse temporaries or repeat subterms. The text below describes
the revision `2dfc7cbe`; there the seeding and `mix64` programs reused three temporaries
(`t`, `u`, `p`), each assigned again after its declaration, so that no `let mut` was left
unassigned, and the symbolic evaluation of these programs in their proofs needed more than
the default heartbeats.

`Ir.Stmt.decl` always becomes `let mut`. A temporary that is never reassigned then gets
the `unused_mut` warning, and code compiled with `-D warnings` fails. Generators must avoid
named temporaries and repeat subexpressions instead, which can grow the printed code
exponentially in the nesting depth (here a 64-bit xorshift step written per word).

Request: print `let` when no later statement assigns the variable (and the same for WGSL,
`let` versus `var`).

## 7. Dead assignments in per-word programs

Status: resolved for this project's multi-word functions by multi-result programs
(`Evidentc.Ir.ArrayProgram`, takakazu #100): the seeding, `mix64` and `xorshift64` return all
their words from one program, so no word leaves out what another reads, and nothing is trimmed
by hand there. takakazu #118 (closes #76) made the checks reject a declaration or an assignment
whose value nothing reads, so such a program is refused before rustc sees it; they do not
remove it (a removal pass would need a proof that covers failing evaluations). The one
per-word program left that reads part of a 64-bit value, the numerator of `unit_of` (one word,
the upper 16 bits of `mix64`), still declares `d_hi` alone by hand. The per-word programs that
the multi-result ones replaced stay in `Kernel.lean`, proven, as the baseline of the cost.

Splitting a multi-word computation into one program per word leaves assignments that the
selected word does not read; rustc warns (`unused_assignments`). The generator has to trim
them by hand for each program.

Request: either multi-result programs (item 5) or a dead-store elimination pass with a
semantics-preservation theorem.

## 8. The `f32` subsets cannot express integer-to-float conversion, subtraction or bit casts

Status: conversion from `u32` to `f32`, `+` and `-`, and exactness theorems
(`Evidentc.Binary32.mulWith_eq_of_exact` and its siblings) are in `Evidentc.Ir` since
takakazu #90 (#72 is closed). The random number generator's `f32` functions are now
`Evidentc.Ir.F32Program`s lowered by the proven lowerings (`KoukanEvident/F32.lean`), and the
local printer `KoukanEvident/Ext.lean` is gone. Every operation of them is proven exact with
`ofU32Exact`, `ofDecimalExact`, `mulExact` and `subExact`, and the ASTs are proven to give the
same bits under every rounding that keeps representable values. Bit casts (the bit pattern
of a result) are still missing; the generator does not need them (the tests bit-cast in
their own code). Three smaller points came up in the move:

* `Ir.FExpr.checked` rejects an `f32` operation on two literals (it would be a WGSL
  const-expression), so the reference's `1.0 / 16777216.0` is written as the exact decimal
  `0.000000059604644775390625`. That is fine; it is noted because the generated text then
  differs from the hand-written original.
* WGSL's `x / y` is only accurate to 2.5 ULP, so `divWith_eq_of_exact` does not reach a GPU:
  an exact quotient need not come out exact. `unit_of`'s `/ 65536.0` is generated as
  `* 2^-16`, whose exactness every "rounded up or down" multiplication keeps.
* `subExact` leaves out a zero sum of operands with different signs, so `signed` at
  `u >> 8 = 2^23` (`1.0 - 1.0`) is not covered by `subWith_eq_of_exact`. The model's
  `addWith` does not consult the rounding function for a zero sum, so the result is `+0`
  under every rounding function and the rounding independence still holds in the model; it
  does not hold for IEEE 754 roundTowardNegative (`-0`), which the model does not express.

The text below describes the revision `1ddf9b0d`.

`Binary32Ops` has decimal literals, `*` and `/`; the `f32` function subset takes one `f32`
parameter. Converting the top bits of a `u32` to `f32` in [0, 1) (`(u >> 8) as f32 * 2^-24`)
or to [-1, 1) (`* 2 - 1`) cannot be expressed, nor can the bit pattern of a result.

Workaround: a printer-only `f32` expression (conversion from a `u32` expression, `*`, `/`,
`-`, decimal literals) with no semantics. The values are exact (the integer is below 2^24;
the scalings are by powers of two), so any correctly rounded binary32 implementation gives
the same bits, but this is an argument, not a theorem; it was tested exhaustively over all
2^24 inputs on one CPU and on one Vulkan driver.

Request: conversion from `u32` to `f32`, subtraction, and a way to state and prove that an
operation is exact (so that the result does not depend on the rounding mode or on the
accuracy allowances of WGSL).

## 9. No branches, comparisons, loops, remainder, or result types other than `u32`/`f32`

Status: partly resolved (takakazu #77 is closed): comparison and `select` on `u32`, `/` and `%` by a
non-zero value and loops with a constant bound are available at the pin (takakazu #106, #109), and
used here except `/` and `%` (comparison and `select` by the seeding, loops by the water step).
Still not expressible: a loop that stops on a condition, and `bool`, `f64` and `usize` values. The
text below describes the state before them.

Not expressible, so not generated:

* a fallback taken on a condition (`if state == 0 { ... }`). Here the condition was proven
  unreachable, so the branch could be dropped; in general it cannot;
* rejection sampling for a uniform integer below a bound (a loop with a comparison and `%`);
* a `bool` result (the top bit of a word as a coin flip);
* `f64` results built from two `u32` outputs (needs 64-bit integers and `f64`);
* `usize` parameters and `const fn`.

Request: at least `select`/comparison on `u32`, `%` by a non-zero value, and bounded loops.

## 10. The GPU conformance harness covers only one-word-in, one-word-out kernels

Status: available at the pin: takakazu #100 (which closed #78) lets the conformance harness
run kernels with several output words per item. This project still uses its own harness
(`crate/tests/gpu.rs`), which also runs the sky and water modules.

The existing GPU comparison runs `fn(u32, ...) -> u32` kernels. A sequence generator needs a
kernel that seeds, calls the generator many times, and writes several words (including
`f32` bit patterns) per item. Here a separate harness was written.

Request: a harness that accepts kernels with several output words per item and compares
them with a Rust function returning a slice.

## 11. Test evidence in manifests is static text

Status: available at the pin: takakazu #122 (closes #79) checks the tested claims against what
the checks observe. This project does not use it yet; its tested claims are still written in
the generator (`KoukanEvident/Gen/*.lean`) by hand.

The claims of a manifest are written in the generator, so the environment of a test run
(compiler, driver, counts) is copied into the generator by hand after running the checks,
and can go stale.

Request: let the check script fill in or verify the tested claims from the run (for example
a manifest section generated from the test output).

# Gaps found while porting a sky formula (the Rayleigh scattering coefficient)

Items 12 to 18 were found at evidentc revision `0297eded4f1553988509a868f1bafc4a81d567e2`
(takakazu #90, which added `f32` programs to `Evidentc.Ir` over a binary32 model with
round-to-nearest-even and proven Rust and WGSL lowerings), while generating
`β(λ) = K / λ⁴` of a clear-sky model per wavelength band and per wavelength.

## 12. No `f32` local variables

Status: takakazu #91 (related: #83). `f32` declarations are available at the pin (takakazu #99)
and used by the later `f32` programs, not by the sky formula. The wider request of #83, proven rewrites that remove repeated work, is
partly done (takakazu #124: constant folding and shared subexpressions in the `u32` IR; #128:
sharing across the declarations at the end of a body, and a rewriter that reduces in the
kernel; #125: `f32` rewrites that keep every bit); #83 is still open.

This project applies #124 and #128 (`Evidentc.Ir.ArrayProgram.rewrite`, with `rewrite_eval`
and `rewrite_checked`) to its multi-result `u32` programs (the seeding, `mix64`, `xorshift64`;
see item 5), and records what it applied in the manifest (`rewrites`). It does not apply #125
to the `f32` programs of the sky formula. What the `u32` rewrite removes, here:

* Up to evidentc `7b392b7e` (#124 only) it shared subexpressions of the results only, and did
  not look inside a bound expression again. The products declared in the body (`b = a * mix1`
  of SplitMix64) and the upper half of the product written in the results (`d = c * mix2`,
  bound as a whole) each computed two of their four 16-bit partial products twice
  (`lo16(x_lo) * hi16(m)` and `hi16(x_lo) * lo16(m)`, each used twice in `mulHi`): 9 `u32`
  products per 64-bit product where 7 are distinct, so 36 in the seeding and 18 in `mix64`.
  Splicing a separately rewritten product into the body was not possible with proofs that only
  use the rewrite's theorems, since the rewrite did not reduce in the kernel (`List.mergeSort`).
* Since takakazu #128 (pinned at `0c435e79`) the rewrite also shares subexpressions across the
  declarations after the last assignment or loop of the body, and inside the expressions it
  binds. In these programs the whole body is such declarations, so the programs did not have
  to be restructured: with the new pin, each 64-bit product by a constant computes each of its
  four 16-bit partial products once (7 `u32` multiplications: the four partial products, the
  two cross products into the upper word, and the lower word). Static cost per call
  (`crate/cost.json`, Rust and WGSL alike): the seeding goes from mul 36, add 36, shr 60,
  shl 26 to mul 28, add 34, shr 44, shl 18 (xor 18, lt 2, select 2 unchanged), `mix64` from
  mul 18, shr 30, shl 13 to mul 14, shr 22, shl 9 (add 14, xor 9 unchanged); `xorshift64` is
  unchanged. Every multiplication in the emitted seeding and `mix64` appears once. The words
  are unchanged (byte-identical vectors, the CPU comparison with the original and lavapipe).
* What remains: the kernel can now reduce the rewrite, but not on these programs in
  practice. `decide +kernel` on `xorshift64WordsSource.rewrite.1.checked` succeeds in seconds;
  on the `mix64` program it ran out of memory (an 8 GB limit on virtual memory). The same
  reduction is triggered by naming the rewritten program: a definition
  `seedWordsProgram := seedWordsSource.rewrite.1` (also as `abbrev`) makes the kernel, when
  it checks that the constant equals its body in a statement such as
  `seedWordsProgram.checked = true` proven by `rewrite_checked`, reduce the projection
  `(rewrite _).1` by evaluating the rewrite, and it ran out of memory. This project writes
  `seedWordsSource.rewrite.1` in every statement instead, and takes the checks from
  `rewrite_checked`. At the pin, naming it works: `rewrite` returns a constant applied to the
  program, and the kernel accepts such a definition with its check proven by `rewrite_checked`
  (checked at `fee578c`, not kept in this repository). The per-word program that is not rewritten (`unit_of_numerator`, 17
  `u32` multiplications for the low word of one SplitMix64 output) still computes some
  partial products twice; this project does not apply `Program.rewrite` to it.

Request (extends #83): a way to name the rewritten program that the kernel does not evaluate
(for example a theorem `p.rewrite.1 = q` produced by the rewrite with a certificate, or an
evaluation strategy of the kernel that stays cheap on programs of a few hundred operations), so
that `decide +kernel` can check a larger generated program, or a spliced one.

`F32Program` has `u32` statements only; the `f32` result is one expression tree over the
parameters. A subexpression used several times is written, printed and evaluated once per
use: `x = λ / 1000` appears four times in `((x * x) * (x * x))`, so the generated code
does four divisions instead of one, and the printed line repeats `x` four times. On a GPU,
where an operation may round up or down, two copies of the same expression are not
guaranteed to give the same value, so an error analysis must treat them as independent.

Request: `f32` declarations (`let` in both targets) with their lowering theorems.

## 13. No integer power with a fixed rounding, and the hand-written originals do not have one

Status: power available at the pin (takakazu #108; #92 closed): `FExpr.pow x n` for `2 ≤ n ≤ 16`,
printed as explicit products. The sky formula does not use it; the brush stroke and the stroke marks
use `FExpr.pow w 2`.

The IR has no `powi`. `x⁴` must be written as `(x * x) * (x * x)`, which fixes the
rounding (three products). The original it replaces calls Rust's `f32::powi(4)`, whose
precision Rust documents as non-deterministic. In practice the original's bits depend on
the optimization level: without optimizations `powi` squares twice in `f32`; with them,
LLVM folds `powi` of a constant to one rounding of `x⁴` computed in `f64`. Here this gave
a 1-ULP difference on 5 of 10 inputs between the debug and release builds of the same
original (measured; the test asserts only bit equality in debug and at most 1 ULP in release). A model cannot match "the original" bit for bit when the original has no fixed
value; it can match one build, and bound both.

Request: an integer power by a constant in the IR, lowered to explicit products (so the
rounding is fixed and the same in Rust and WGSL), and a way to record that a reference
implementation has build-dependent bits (a claim per build profile).

## 14. No error bound against the real numbers

Status: resolved by takakazu #73 and #97, in the package `experiments/binary32-real`, which
depends on mathlib and is not part of the library: the standard-model lemmas (`Binary32Real.*_rel`
in the normal range, `*_err` over the full range) and a composition rule over expression trees
(`Binary32Real.Expr.allowed_rel`). Not used here, so the bound below is still argued by hand.
Composing the bounds of separate programs: open, takakazu #86.

There is no theorem relating `Binary32.rne` to real numbers (the standard model: each
correctly rounded operation is `x (1 + δ)` with `|δ| ≤ 2^-24` when nothing underflows or
overflows). So a relative error bound for a rational `f32` program over an input range is
an argument, not a theorem. Here only a finite domain (ten inputs) has a proven bound, by
evaluation (item 15); the bound over all `f32` inputs of a range is argued by hand and
tested exhaustively on one CPU.

Request: the standard-model lemmas for `Binary32.rne` (and for a rounding that only keeps
representable values and is faithful), and a composition rule for expression trees
(takakazu #86).

## 15. The binary32 model cannot be evaluated by the kernel

Status: available at the pin (takakazu #103; #93 closed): `decide +kernel` evaluates the rounding.
The statements of `band_error_bound` and `band_error_bound_tight` are accepted by `decide +kernel`
(checked at `fee578c`, not kept in this repository), without the compiler axiom; the theorems here
still use `native_decide`. The text below describes the state before #103.

`decide +kernel` on one `Binary32.rne` evaluation of a five-operation expression overflowed
the stack; the rounding function uses `Nat.log2`, which is defined by well-founded
recursion. A statement over a finite domain (here: the relative error of ten results) then
needs `native_decide`, which trusts the Lean compiler (`Lean.ofReduceBool`).

Request: a kernel-reducible rounding (for example a structurally recursive or
`Nat.rec`-based `log2`, or a proven `Decidable` instance by a certificate), so finite facts
about binary32 results can be checked by `decide`.

## 16. No model of the WGSL accuracy allowances

Status: resolved by takakazu #73 and #97: `experiments/binary32-real` has a relational semantics
with an allowance per operation (`Binary32Real.AllowedOps`) and `Expr.allowed_rel` keeps an
expression's result in an interval computed from them; derive-rayleigh instantiates WGSL's
allowances (`wgslAllowed`) under the assumed claim `wgsl_error_model`. Not used here, so the
CPU-GPU tolerance below is still an argument tested on one driver.

`Binary32Ops` gives each operation one function. WGSL allows `+` and `*` to round up or
down, `/` to be within 2.5 ULP, and literals to go through `AbstractFloat`, so a GPU result
is one of a set of values, not a function of the inputs fixed in advance. The lowering
theorems hold for every instance, but there is no relational semantics to state "every
conforming WGSL result is within N ULP of the Rust result". The CPU-GPU tolerance is an
argument here, tested on one driver.

Request: a relational binary32 semantics with per-operation error allowances (correctly
rounded, faithful, k ULP), and the theorem that an expression's result stays in an interval
computed from them.

## 17. No transcendental functions, comparisons or `f64` for the rest of the sky

Status: partly available at the pin (takakazu #77 and #94 are closed): comparison, `max`, `min` and
`clamp` (item 24), `sqrt`, and `exp` as an `f32` program (item 26), all used by other kernels here,
not by the sky. Still missing: `abs` (written as a selection), a real `pow` (item 30), `sin` and
`cos` in the library (item 26), `asin`, and `f64`.

The other sky formulas need what the IR lacks: the density of air and haze falls off as
`exp(-h / H)`, with `max(h, 0)`; the ozone layer is a tent `max(1 - |h - c| / w, 0)`; the
aerosol coefficient is `(λ / 550)^-α` with a non-integer `α` (`powf`); the solar elevation
is computed in `f64` with `sin`, `cos` and `asin`. WGSL's accuracies for these functions are
looser than for arithmetic (and `exp`, `pow` have absolute or ULP bounds that depend on the
argument), so they also need item 16.

Request: `min`, `max`, `abs`, `select` on `f32`; `exp`, `sqrt` and `pow` with their target
accuracies as stated assumptions; `f64` for the CPU target only.

## 18. The exact (real-number) reading needs mathlib

Status: takakazu #95.

A theorem that the generated code, read without rounding, is the formula (derive-rayleigh's
`sky_ast_exact`) instantiates `Binary32Ops` with `ℝ`, so a project that stays on Lean core
cannot state it. Here the real number `K / λ⁴` is rational and the error statement is
written by cross-multiplication in `Nat` instead, which works for a finite domain only.

Request: an exact `Binary32Ops` instance over a rational type from Lean core or Batteries,
so the exact reading can be proven without mathlib.

## 19. No core-only lemma that a scaled integer is exactly representable

Status: new (related: takakazu #93).

To prove that `(u >> 8) as f32 * 2^-24` is exact for all `2^24` values of `u >> 8`, one
needs, for every integer `m < 2^24` and exponent `e` in range, that `m · 2^e` units of
`2^-149` is a finite binary32 value and that `Binary32.roundMag` returns its bits
(`exactRat (m * 2^e) 1`, and the same with a common factor in `p` and `q`). The kernel
could not evaluate the rounding when this was found (it can at the pin, item 15), and checking `2^24` cases with `native_decide` would
trust the compiler. evidentc has no lemma for it; the standard-model lemmas of takakazu #96
(`roundMag_spec`, `ofRat_exact` in derive-rayleigh) need mathlib. This project proves it in
Lean core in about 100 lines (`KoukanEvident.F32.roundMag_mul`, `exactRat_mul`,
`roundMag_int`, from the `Nat.log2` lemmas of core).

Request: lemmas in evidentc (core only) such as `exactRat_mul : exactRat (v * q) q =
exactRat v 1` and `exactRat_int : m < 2^24 → e ≤ 230 → exactRat (m * 2^e) 1 = true` with the
bits' `units`, so that exactness facts over a whole integer domain are proven without
evaluating the rounding.

# Gaps found while porting the water surface grid

These come from porting one step of koukan-nature's water surface grid (`GridWater::tick`,
an explicit 2-D wave step over three `f32` arrays) with `Evidentc.Ir.F32IndexedProgram`
(takakazu #113). The port itself needed nothing that the pinned evidentc lacks: the step,
including its border handling, is generated and proven to compute the original's expression
operation for operation, and it equals the original bit for bit on every tested result that
is not NaN.

## 20. Indexed programs lower to one serial loop over function-scope arrays

Status: available at the pin (takakazu #655; #356 closed). Not used here: the generated `water.wesl`
is still the loop form. `Evidentc.Ir.Storage.toKernel?` lowers a checked indexed program to a WGSL
compute entry point over storage buffers, one cell per invocation, and `toKernel?_dispatch` proves
that running it once for every id of the grid, in any order, leaves the arrays of the loop program.
It refuses a program unless the body is one to three nested loops around loads and stores, every
store has one and the same index, a stored array is loaded only at that index, and the index
increases strictly over the grid. Checked at `fee578c` (not kept in this repository): it accepts
`KoukanEvident.Water.program 128` as it is, and refuses the same program with a second store at the
next cell. The theorem runs whole invocations one after the other; that the concurrent invocations
of a GPU give the same result is an assumption stated in the module. The printed entry point has not
been validated with naga or run on a GPU here.

`F32IndexedProgram.toWgsl?` prints a function whose parameters are
`ptr<function, array<f32, N>>` and whose body loops over every cell. A caller must copy the
arrays into function-scope variables, and one invocation computes the whole grid. The
original's GPU path (koukan-nature's `water.wgsl`) runs one invocation per cell over
storage buffers (`var<storage, read_write>`), the usual form of a stencil on a GPU. Here the
generated WGSL for 128 × 128 cells (three 64 KiB function-scope arrays per invocation)
validates with naga and agrees with the CPU on Mesa lavapipe, but one test of 10 grids takes
about five minutes there, and the code is not a form a renderer would use.

Request: a lowering of the loop body to a compute entry point over storage-buffer bindings,
with the loop counters taken from the invocation id (one cell per invocation), and the
theorem that running it over all ids gives the arrays of the loop program, given that no two
invocations write the same cell and none reads a cell that another writes.

## 21. No scalar parameters in indexed programs

Status: available at the pin (takakazu #598, #655; #357 closed). Not used here: the ported step has
no run-time coefficient, and `tick_fine` is not ported. `Evidentc.Ir.ParamProgram` adds `f32` and
`u32` scalar parameters to an `F32IndexedProgram`, bound once per run and printed as function
parameters, with the lowering theorems `ParamProgram.toRust?_runWith` and `toWgsl?_runWith`;
`Evidentc.Ir.Storage.UProgram` reads them from a uniform binding of the per-cell entry point of item
20 (`toUKernel?_dispatch`). `Evidentc.Ir.U32ParamProgram` is the same for `u32` indexed programs.
Checked at `fee578c` (not kept in this repository): the update of `tick_fine`, with 4 and with 8
neighbours and its five coefficients as `f32` parameters, passes both checks for `n = 128`. What
remains: a `u32` parameter has no interval, so an index that reads one is refused unless it is
clamped (`select .lt a (.lit m) a f`), and the index of the stored cell of the per-cell form cannot
read one at all; the grid side stays a constant; the coefficients themselves (`ln`) are computed by
the caller; that `ParamProgram` and `UProgram` mean the same is stated in the library, not proven.

An `F32IndexedProgram` has arrays only, all of the same length, and literals. The general
form of the original step (`GridWater::tick_fine`, which the current device tiers run through
the GPU) reads coefficients that are computed at run time from the time step (`c2`,
`centre`, `back`, `scale`, `local`, the last three through `ln`). They can only be written as
literals, which fixes one configuration per generated function, or as arrays of `n²` copies.

Request: `f32` (and `u32`) scalar parameters of indexed programs, read like loaded values,
lowered to function parameters in Rust and WGSL (or to a uniform binding with item 20).

## 22. Rust's NaN bits are not a function of the operands

Status: resolved by takakazu #366, #370, #379 and #412 (closes #358). `Evidentc.Binary32` (section
NaN results), `Evidentc.Rust` and `Evidentc.Wgsl` now state that a target's NaN result is any NaN,
with sign and payload unspecified, so the assumption that a target computes `Binary32.rne` holds
only up to the bits of NaN results, and define the comparison of `f32` results as bit equality up
to NaN (the equality itself is a Rust helper in takakazu's `scripts/`, not part of the library).
This project's water test already compares that way: it asserts that every mismatch is NaN in
both results and prints how many there are.

The lowering theorems hold for every `Binary32Ops`, an interface in which each operation is a
function of its operands, and the claims assume that rustc computes one such interface. For
NaN results it does not: on rustc 1.97.1 (x86_64, release profile), the hand-written
`(around * 0.5 - before[k]) * keep[k]` and the generated `(... - (old)) * (factor)`, the same
operations in the same order in the source, return the payloads of different operands when
both factors of the last product are NaN (LLVM may swap the operands of a commutative
operation, and the hardware returns the first NaN operand); in the debug profile both return
the same. Rust documents NaN bit patterns as non-deterministic. So "bit for bit" between two
Rust functions, or between Rust and the IR's `Binary32.rne`, can hold only up to the bits of
NaN results: over 58982400 compared cells, 4006366 NaN results differed in their bits (printed
by the test, not asserted) and no other result differed (asserted).

Request: state the Rust (and WGSL) semantics assumption with NaN results as a set (any NaN),
and an equality of `f32` results that identifies all NaNs, so that a claim of bitwise
agreement says what it covers.

## 23. The exact reading of an indexed program is stated by hand

Status: new (related: item 18, takakazu #95).

The stability of the step is proven for the exact real-number step, in a separate package
with mathlib (`energy/WaterEnergy.lean`, over `ℤ × ℤ` and `finsum`), with its own definition
`a = d (S b / 2 - c)`. That this is what the `f32` program computes when every operation is
exact (the program's `cellValue` read over `ℝ`, with the row-major cells embedded in
`ℤ × ℤ`) is described, not proven: the program's semantics over a `Binary32Ops` instance over
`ℝ` would need mathlib in this project (item 18), and evidentc has no map from the arrays of
an indexed program to fields on `ℤ × ℤ`.

Request: an exact instance (item 18), and a lemma that turns a statement about an indexed
program over row-major arrays into one about fields on `ℤ × ℤ` with zero outside the updated
cells.

## 45. No flush-to-zero arithmetic and no statement about underflow

Status: new (koukan #30; related: item 23).

The damped water step does not reach zero in binary32: for a subnormal `x = k · 2^-149` with
`k ≤ 16`, `x * 0.97` rounds back to `x`, and the heights stay at subnormal values (koukan PR 44
measured such a state from a central spike up to 10^6 steps), on which a step is about 50 to 70
times slower on the tested CPU. The stability theorems are over the reals and say nothing about
this. The port keeps `water_tick` and adds `water_flush`, which the caller runs every N steps: it
keeps every value with a nonzero exponent field and turns every zero or subnormal value into the
zero of its sign (`KoukanEvident.Water.flushValue_of_normal`, `flushValue_of_small`, under
`Binary32.rne`). That the field then reaches zero is tested on one start, not proven.

The WGSL assumption allows a GPU to flush subnormal operands and results, but evidentc has no
`Binary32Ops` instance that does, so nothing can be stated about what such a GPU computes here. A
CPU emulation of flush-to-zero arithmetic (koukan PR 44, not a GPU) keeps about 4,950 normal heights
up to 9.0e-38 instead of reaching zero; `water_flush` keeps normal values and does not remove them,
so the CPU with the flush and a flushing GPU differ on long runs.

Request: a flush-to-zero (inputs and results) `Binary32Ops` instance, with the facts that a
comparison and a choice need, so that a port can state what a flushing target computes; and a way
to state, for an indexed program iterated by the caller, that the state is zero after finitely many
steps.

# Gaps found while porting a painting-medium step (koukan-art)

These come from surveying koukan-art's painting-medium shaders (pointillism, watercolor,
watercolor_sim, wet, ukiyoe, sumi, pencil, pastel, scratch, shin_hanga, manga, impression,
impression_splat) for a self-contained function that the shared IR can express, and from
porting the one found: the ink absorption of the ink-wash medium,
`paper * wash * exp(-v * log(PAPER / INK))` per channel (Beer–Lambert), with
`Evidentc.Ir.Exp.program` for `exp`. No whole medium shader can be expressed; the items below
are what each of them needs.

## 24. No `f32` comparison, `select`, `min`, `max`, `clamp` or `abs`

Status: partly resolved by takakazu #346 (takakazu #339 is open): `FExpr.selectLt a b t f` (`t` if
`a < b`, IEEE 754 compareQuietLess), and `FExpr.min`, `FExpr.max`, `FExpr.clamp` defined from it and
printed as the comparison and the choice in both targets, never as a built-in. Since an indexed
program stores `FExpr` values, they are also available in `F32IndexedProgram`. `step` (item 40) and
`smoothstep` (item 35) are available at the pin and not used here; `abs` is still missing.
`selectLt` is used by the colour helpers (the cube root's scaling, item 30), and `min`, `max` and
`clamp` by the kernels ported after them. Before #346, takakazu #77 (closed) had added comparison
and `select` for `u32` expressions only.

Every medium shader uses `smoothstep` (which clamps), `clamp`, `max`, `step` or `select` on
`f32` values, typically dozens of times per shader: soft band edges (`posterize` of the
woodblock-print medium: `floor(x)` plus `smoothstep(0.85, 1.0, x - floor(x))`), keeping
colours non-negative (`max(c, vec3(0.0))`), choosing a branch by a mask. Without them, even
the smallest per-pixel helper functions cannot be written. Writing `max(t, 0)` as
`(t + sqrt(t * t)) / 2` would change the rounding and is not an option for a faithful port.

Request: `f32` comparison and `select` in `FExpr`, with `min`, `max`, `clamp`, `abs` and
`smoothstep` (as its defining formula with one rounding per operation) defined from them;
WGSL leaves the precision of `smoothstep` to its formula, so a fixed formula is what both
targets can share.

## 25. No vector types

Status: new (related: takakazu #172, complex and structured types have no realization over
scalar semantics).

The shaders compute on `vec2<f32>`, `vec3<f32>` and `vec4<f32>` (colours, positions), with
componentwise arithmetic, scalar-times-vector, `dot`, `length`, `normalize` and `mix`. The port
here writes one `f32` program per colour channel (three functions that differ only in a
literal) and a caller has to call all three. `dot` and `length` also leave open whether a
target fuses the multiply-adds.

Request: fixed-size vectors of `f32` as a modelling layer that lowers to scalar operations
(per component, with a fixed order of the sums in `dot` and `length`), or to WGSL vector types
with a stated assumption about fusion.

## 26. No `log`, `sin`, `cos`, `atan2`, real `pow`, `floor` or `fract`

Status: `exp` is available at the pin as an `f32` program with a proven error bound
(`Evidentc.Ir.Exp.program`, `Binary32Real.exp_f32_error`; takakazu #94 is closed). `ln` (#411) and
`sin` and `cos` (#415) are `f32` programs with proven relative error bounds in takakazu's experiment
`experiments/f32-transcendentals` at the pin, not in the library (takakazu #340 is closed). `floor`
and `fract` are in the library at the pin (takakazu #409; item 29). The rest is new.

The noise of every medium (`hash21`, `value_noise`) uses `floor` and `fract`; the IR has
`trunc` only, which differs from `floor` for negative arguments. Directions use `sin`, `cos` and
`atan2`; tone curves use `pow` with a non-integer exponent and `log` (the geometric mean of the
scene's luminance in pastel, scratch, manga and shin_hanga: `exp(mean(log(y)))`). The ink step
ported here needs `log` only of constants, so the workaround was a decimal literal of Rust's
`f32::ln` of the constant quotient, checked by a test; the original computes it in the shader,
where WGSL allows 3 ULP.

Request: `floor` (or `select` with `trunc`, item 24) and `fract`; `log` as an `f32` program
like `Exp.program`, with an error bound; constant folding of `log` and `exp` of literals at
generation time, with a proven rounding.

## 27. Shader inputs other than scalar parameters

Status: new, except that scalar uniform parameters of a compute entry point are available at the pin
(item 21), not used here.

A medium shader is a fragment entry point. It reads textures (`textureLoad`,
`textureSampleLevel`: the rendered scene, depth, object marks, its own state in watercolor_sim),
uniforms (`grade`), per-painter parameters from functions of another module
(`cv_shin_hanga_hand()`), and module-scope `var<private>` state set by an earlier call
(`WC_MODE`, `CV_FOCUS_AT`); it returns structs, branches with `switch` and `if`, and
impression_splat accumulates with `atomicAdd`. None of these is in the IR, so a port can only
take the arithmetic between these reads, as a function of the values read.

Request (one issue each, in increasing size): structs of `f32` as results; uniform parameters
(as in item 21); texture reads as an abstract input function whose values are parameters of the
semantics; atomics are probably out of scope.

## 28. A library program cannot be called, only spliced

Status: new (related: takakazu #86, properties of `f32` code do not compose). The renaming that the
text below does by hand is available at the pin (item 41), not used here.

To compute `exp(-v * K)` with `Evidentc.Ir.Exp.program`, the port declares `x` itself and then
appends the declarations of `Exp.program` (`t`, `k`, `r`, `p`) and multiplies by its result
expression. This depends on the internal names of the library program (a caller parameter
named `k` or `p` would clash; `F32Program.checked` would reject it, but the caller has to rename
by hand), and the proof that the spliced program returns `Exp.value` of `x` had to be redone
(`KoukanEvident.Sumi.program_evalWith`, by unfolding and case analysis on the conversion and the
bit cast). The error bound of `exp` (`Binary32Real.exp_f32_error`) does not carry over to the
caller either: the bound of the ink step against the real Beer–Lambert law is an argument in the
manifest, not a theorem (item 14, takakazu #86).

Request: calls of `f32` programs in `FExpr` (inlined with fresh names by the lowering), with a
theorem that the call has the callee's value, and error bounds that compose through a call.

# Gaps found while porting the colour and noise helpers (koukan-art)

These come from porting all five functions of koukan-art's `color.wgsl` (`oklab`, `from_oklab`,
`luma`, `hash21`, `value_noise`) to `Evidentc.Ir.F32Program`s (`KoukanEvident.Color`). Every
function could be generated; four items below needed a workaround, and one is a measured
difference between the WGSL semantics of the proofs and a driver.

## 29. No `floor` or `fract`

Status: resolved by takakazu #409 (refs #340, which asks for `floor` and `fract` with exact
semantics; item 26), and used here.

`hash21` and `value_noise` use `floor` and `fract` of arbitrary `f32` values, including negative
ones; so do the stroke marks that splice the noise, and `print_steps`. Before #409 the IR had
`trunc` and `selectLt` only, and the port wrote `floor(x)` as
`(x < trunc(x)) ? trunc(x) - 1 : trunc(x)`, exact by an argument that was never proven.

Request: `FExpr.floor` and `FExpr.fract`, lowered to the targets' `floor` and to `x - floor(x)`,
with a theorem that `Binary32.rne`'s reading is the IEEE 754 roundToIntegralTowardNegative.

At the pin: `FExpr.floor` is an operation of the `f32` IR (`Binary32Ops.floor`; in `Binary32.rne`,
`Binary32.floor`, stated as roundToIntegralTowardNegative and rounding nothing), printed as
`e.floor()` in Rust and `floor(e)` in WGSL; `FExpr.fract a` is the subtraction `a - floor(a)`,
never WGSL's `fract` or Rust's `f32::fract`. The models now use them (`ops.floor` in the readings,
`FExpr.floor` and `FExpr.fract` in the programs), so the generated code calls the targets' `floor`.
No generated result changed on the CPU: Rust's `f32::floor` equals the former construction on all
2^32 bit patterns (rustc 1.97.1, x86_64, release; NaNs included, bit for bit), and the old and new
generated `hash21`, `value_noise`, `print_steps` and stroke marks agree bit for bit on the inputs
of their tests. The static counts of `hash21`, `value_noise`, `print_steps` and the stroke marks
that splice the noise dropped (`wgsl-cost.json`, README). The GPU result now rests on the driver's
`floor` instead of its `trunc` and comparison; on lavapipe the generated WESL still equals the
generated Rust where the tests assert it.

## 30. No cube root, real `pow` or bit cast from `f32` to `u32`

Status: open, takakazu #440 (#340 asks for `log`, `sin`, `cos`, `floor` and `fract`, not for these;
the bit cast is the open half of item 8).

`oklab` computes `pow(max(lms, 0), 1.0 / 3.0)`. The IR has neither `pow` with a non-integer
exponent nor `cbrt`, and no `log` to build them. The usual cube root starts from the exponent
bits of `x`, but `FExpr.ofBits` goes only from `u32` to `f32`; nothing reads all the bits of an `f32`
(`FExpr.exponentField`, available at the pin and not used here, reads the exponent field).

Workaround (`KoukanEvident.Color.cbrtR`, 22 declarations per cube root): scale `x > 0` into
`[1, 8)` by 7 comparisons and multiplications by powers of two (down by `2^-117` from `2^-9`, up
by `2^66` below `2^-84`, by `2^48` below `2^-36`, by `2^24` below `2^-12`, by `2^12` below `1`,
down by `2^-6` from `2^6`, by `2^-3` from `2^3`; each stage folds the range of exponents, and
seven is the fewest such stages for the 277 exponents of a finite `f32 > 0`), keeping the exact
scale `2^-m` beside it; a cubic for
`x^(-1/3)`; three Newton steps for the inverse cube root (no division, since WGSL's `/` is only
accurate to 2.5 ULP); `y = x z²`; one correction of `y`; the scale. `0` for `x <= 0` and NaN.
Every scaling is exact, so the error is that of `[1, 8)`. Proven (`native_decide`): exact on all
`f32` powers of eight and on `n³` for `n < 256`, and the literals of the stages are the powers of
two they stand for (three of them, `2^-117`, `2^-84` and `2^-36`, are decimals that round to
it: an `FExpr.lit` numerator is below `10^20`). It is an approximation, not an exact cube
root: on every finite `x > 0` (Rust) the test asserts 0.951 ULP and measures 0.9502 ULP from the
real cube root; it prints, without asserting, that the result is the nearest `f32` for 88.4% of
`x`. On lavapipe the test asserts that it is within 1 ULP of the Rust result and measures 85 of
8355844 inputs that differ. The price: on the CPU, three cube roots take 47 ns against 15 ns for
three `powf` (about 3 times; a measurement); `cbrt(+inf)` is NaN.

This also changes the function: the original's `pow(x, 1.0 / 3.0)` raises to the `f32`
`0.33333334`, not to `1/3`. Measured, not asserted: read with Rust's `powf`, it is within
16.6 ULP of the real cube root and nearest for 4.8% of `x`, and the two cube roots are at most
17 ULP apart; on lavapipe it is up to 45 ULP away on normal `x` and up to 2.0e8 ULP on subnormal
`x`. The generated `oklab` follows Ottosson's definition with the cube root above, and differs
from the original's CPU reading by up to 3.9e-7 on the sRGB cube (asserted).

The cube root does not make `oklab` more accurate on the CPU: on the sRGB grid its largest error
against the real numbers is 4.720e-7 (a) and 1.550e-7 (L), against 4.125e-7 and 1.506e-7 for
the original's reading with `powf` (equal for b), and the three `oklab` functions are about 4.4
times slower (item 31). On lavapipe it is more accurate than the original there: 4.47e-7 against
6.41e-7 on the sRGB grid `k / 127`. All four are measurements.

Request: a cube root as an `f32` library program with a proven error bound, as `Exp.program`
is for `exp`; a bit cast from `f32` to `u32` in `FWord` (so a range reduction is one shift
instead of 7 stages); and `pow` with a stated accuracy as an assumed target operation.

## 31. An `f32` program returns one value

Status: available at the pin (takakazu #654; #441 is still open; related: item 25). Not used here:
every component is still a function of its own, so the costs below stand.
`Evidentc.Ir.F32ArrayProgram` is an `F32Program` with a list of results, lowered to a function that
returns `[f32; N]` in Rust and `array<f32, N>` in WGSL (`toRust?_eval`, `toWgsl?_eval`); it cannot
return a `vec3<f32>`. Checked at `fee578c` (not kept in this repository):
`KoukanEvident.Color.oklabDecls` with the results of the three `oklab` programs passes its check and
lowers to one function with three cube roots, whose value is the list of the three existing readings
(by `rfl`). Its speed is not measured.

`oklab` returns three components that share three cube roots; `from_oklab` three that share
three cubes. With one `f32` result per program, the port has one function per component, and
each recomputes the shared part: a pixel of `oklab` computes nine cube roots instead of three.
Measured on the CPU (Rust 1.97.1, release): the three `oklab` functions take 140 ns per colour,
three cube roots alone 47 ns, the original's reading 32 ns, and the original's reading with the
generated cube root (three cube roots, one function) 51 ns: about 2.8 of the factor 4.4 is this
recomputation. On the GPU the shader compiler inlines the three calls into one entry point and
the ratio is 1.3 (lavapipe, one run), so the cost is mostly on the CPU, where rustc does not merge
the three functions.

Request: `f32` programs with several results (as `ArrayProgram` for `u32`), lowered to an array
or a struct in Rust and to `vec3<f32>` or `array<f32, N>` in WGSL, with the lowering theorems.

## 32. No negation or negative `f32` literals

Status: resolved by takakazu #459 (refs #442); used here except for the colour helpers' negative
coefficients (below).

`FExpr.lit` takes a natural number, and before #459 there was no negation. Seven coefficients of
the original colour helpers are negative (`dot(r, vec3(0.2104542553, 0.7936177850,
-0.0040720468))` and the rows of `from_oklab`). The port writes each such dot product with
subtractions (`(x a + y b) - z c`, `z c - (x a + y b)`, ...). Under round to nearest even this has
the same value, because rounding is symmetric, up to the sign of a zero result; that is an
argument, not a theorem, and it does not hold for the directed roundings WGSL also allows. Tested:
`from_oklab` equals the original's reading bit for bit on 2^24 points, and so does `oklab` on the
sRGB grid once the reading's cube root line is replaced by the generated cube root
(`oklab_rewrite_on_srgb_grid`), which leaves only the subtractions different.

Request: `FExpr.neg` (an exact sign change, printed as unary `-`) and negative literals, with
their lowering theorems.

At the pin: `FExpr.neg` is an operation of the `f32` IR (`Binary32Ops.neg`; in `Binary32.rne`,
`Binary32.neg`, the sign bit flipped, of a zero and a NaN too), printed as unary `-` in both
targets; a negative constant is `.neg (.lit m e)`. `FExpr.add_neg_mul_eval` proves `a + -(x * k)`
equal to `a - x * k` in `Binary32.rne`; nothing proves `a + x * (-k)` equal to `a - x * k`, so the
colour helpers keep their subtractions. Used here: the 15 negative literals of the grading
matrices and the clamp bound `-1` are negated literals (`n = -c` instead of `p = c` and
`n = 0 - p`); the ink step's `0 - v` is `-v`; the stroke marks' `abs(x)` is `x < 0 ? -x : x` and the
heap argument `-min(s, 87)`. A negation differs from `0 - x` at `x = +0` (`-0` against `+0`) and
in the sign of a NaN. No generated result changed where measured: the grading literals have equal
values (`KoukanEvident.Grading.neg_literals_exact`); `abs` negates only below `0`; the exponential
of the ink and the heaps is exactly `1` at `+0` and `-0` (`KoukanEvident.Sumi.transmit_zero`); the
old and new generated code agree bit for bit on every `f32` `v` of the ink and `along` of the
heaps, NaNs included (rustc 1.97.1, x86_64). naga folds a negated literal, so the grading counts
dropped by the removed subtractions; the ink's subtraction became a negation.

## 33. WGSL compilers may reassociate

Status: open, takakazu #443 (related: item 16).

The WGSL lowering theorems describe the WGSL AST evaluated as written. On Mesa lavapipe
(25.2.8, LLVM 20.1.2), the generated `from_oklab` differs from the generated Rust on 34 to 40%
of the tested Lab points, by up to 9.5e-7 (`color_on_gpu`; it asserts 9.6e-7).

The cause below is an observation from a one-off experiment that is not in this repository
(no test or bench reproduces it): on the same 2097152 points, the sums `l + a k` and the cubes
alone agreed bit for bit, but the partial sum
`((rl rl) rl) 4.0767416621 - ((rm rm) rm) 3.3077115913` differed on 61% of the points, and every
GPU result equalled the CPU's `(rl (rl k₁)) rl - (rm (rm k₂)) rm`, i.e. the products with a
literal were reassociated; the same sum computed with `fma` matched on fewer points, so it did
not look like fusion.
takakazu's GPU conformance notes cite WGSL § 15.7.5 as allowing such rewrites and attribute a
similar one to Mesa's NIR optimizer and to naga writing no `NoContraction`; neither is checked
here. `hash21`, `value_noise` and `luma`, which have no chain of products with a literal, agree bit
for bit; `oklab` and the cube root differ on a few results.

Request: a relational semantics of WGSL that admits reassociation (item 16), so that a claim
about the GPU states what it covers; or a lowering that fixes the order (for example through a
barrier the WGSL compilers respect), with the conditions under which it does.

# Gaps found when moving the pin to `f6d7372`

## 34. `u32` subtraction has no interval in an index

Status: resolved by takakazu #466 (refs #445; related: item 20). Not used here yet; see "At the
pin" below.

takakazu #350 added wrapping `u32` subtraction (`Ir.Expr.sub`) to the core IR, with proven Rust
(`wrapping_sub`) and WGSL (`-`) lowerings. The water step reads the neighbours `k - 1` and `k - n`,
and writes them as the wrapping sums `k + (2^32 - 1)` and `k + (2^32 - n)`, which print as
`wrapping_add(4294967295u32)` and `+ 4294967295u`. With `.sub` they would print as
`wrapping_sub(1u32)` and `- 1u`. But `Ir.Expr.bound`, the interval from which
`F32IndexedProgram.checked` proves every index below the length, has no case for `.sub`, so an
index written with it has no interval and the program is refused. Checked at `f6d7372`: the west
index `cellIndex 128 - 1` has no bound, a one-load program that reads it fails the check, and the
same program with the wrapping sum passes. This project keeps the wrapping sums.

Request: a case of `Expr.bound` for `a - b`, with `a` in `[la, ha)` and `b` in `[lb, hb)`: when no
difference wraps (`hb - 1 ≤ la`), the difference is in `[la - (hb - 1), ha - lb)`; with its case of
`Expr.bound_sound`.

At the pin: `Expr.bound` has exactly that case, with its case of `Expr.bound_sound`. Checked
at `fee578c` (not kept in this repository): with `j` and `i` counters of 126, the west
index `cellIndex 128 - 1` has the interval `[128, 16254)`, the north index `cellIndex 128 - 128`
has `[1, 16127)`, and the water program with both indices written with `.sub` passes
`F32IndexedProgram.checked` for `n = 128`. The water step is not rewritten in this move; doing so
would print the two indices as `wrapping_sub(1u32)`, `wrapping_sub(128u32)` and `- 1u`, `- 128u`,
change the generated Rust and WESL of the water step (not its values, by the identity
`(k + (2^32 - d)) % 2^32 = k - d` for `k ≥ d` that `KoukanEvident.Water` already uses), and need the
index lemmas of `KoukanEvident.Water` restated for subtraction.

# Gaps found while porting the brush stroke and the colour grading (koukan-art)

These come from porting both functions of koukan-art's `brush.wgsl` (`cv_stroke_lift`,
`cv_stroke_width`) and the matrices and vignette parameters of its `grading.rs` (`grading_in`,
`grading_out`, `white_balance`, `vignette_parameters`; derived from Google Filament) to
`Evidentc.Ir.F32Program`s (`KoukanEvident.Brush`, `KoukanEvident.Grading`). Everything except
`vignette_at` could be generated. Four earlier items came back, each tracked by a takakazu issue
(their state is in the items):

* real `pow` (item 30, takakazu #440): `cv_stroke_width` computes `pow(w, 2.0)`, generated as
  `w * w`. This is a modelling choice and not an exact rewrite: `w * w` is the correctly rounded
  square, while WGSL bounds `pow` only through `exp2(y * log2(x))`. Correction: this item stated
  that `w * w` is tested equal to Rust's `powf(w, 2.0)` on every `f32` `w` in `[0, 1]`. That is
  false. The compiler had replaced the call by `w * w`, so the test compared `w * w` with itself.
  With the call kept (glibc 2.39), 386,499 of these `w` differ, each by 1 ULP, and the generated
  `cv_stroke_width` differs from the original's reading with `powf` on 484 of 10,732,088 inputs, by
  at most 4 ULP (measured, not a bound). The largest error of the two against the real formula on
  these inputs is the same (README, Measurements). `vignette_at` raises to non-integer powers and is
  not ported;
* one result per program (item 31, takakazu #441): `white_balance` is nine programs, each
  computing the whole matrix product for its entry. Measured on the CPU (rustc 1.97.1, release):
  the nine entries take 274 ns per temperature against 41 ns for the original's `Mat3`
  (README, Speed);
* negative literals (item 32, takakazu #442): the six matrices have 15 negative entries. Each is
  now one declaration `n = -c`, the IR's negation of the literal, as Rust reads it; the earlier
  `0 - c` has the same value for every `c` used (`KoukanEvident.Grading.neg_literals_exact`,
  `native_decide`), so no result changed;
* reassociation (item 33, takakazu #443): on lavapipe, the generated `grading_in` and
  `white_balance` differ from the generated Rust by up to 1.606e-6, `vignette_aspect` by one
  ULP of 16384 after a cancellation; the brush stroke and `grading_out` agree bit for bit, and so do
  `vignette_mid_point` and `vignette_radius` on 2^20 random inputs on the grid 2^-15, not tested
  on every `f32` (`vignette_radius` differs on a finer grid; README, Measurements). Whether lavapipe fuses or
  reassociates here is not isolated.

## 35. No `mix` or `smoothstep` with a fixed formula

Status: available at the pin (takakazu #653; #451 is still open). Not used here: the port keeps the
formulas below. `Evidentc.Ir.MixSmoothstep.mix` and `smoothstep` are these formulas as functions on
`FExpr`, printed as the formula like any expression, and give NaN when an operand is NaN (`mix_nan`,
`smoothstep_nan`). Two limits, checked at `fee578c` (not kept in this repository): `smoothstep`
with two literal edges is refused, as `hi - lo` is arithmetic on literals (item 36), so one edge
must be a declaration; and `u` is written out at each of its three uses. The formula of
`print_steps` with the library's `smoothstep` gives the bits of the generated program on 1331 inputs
(a test at `fee578c`, not a proof); the printed text differs.

`cv_stroke_width` calls `mix` four times and `smoothstep` twice. The port writes both by their
WGSL definitions, `mix(a, b, t) = a (1 - t) + b t` and `smoothstep(lo, hi, x) = u u (3 - 2 u)`
with `u = clamp((x - lo) / (hi - lo), 0, 1)`, one rounding per operation, and `t - (-1)` as
`t + 1` (item 32). Written that way, the generated WESL equals the generated Rust bit for bit on
lavapipe on 5,286,305 inputs. The hand copy of the original, which calls the built-ins, does not:
on lavapipe its `cv_stroke_lift` (a single `mix`) differs from the formula on 316,991 of the same
inputs, by up to 6 ULP, and `smoothstep` of a NaN `t` gives a number where the formula gives
NaN. So the built-ins are not the formula on this driver; WGSL gives them no accuracy of their own
beyond the formula. Every medium shader uses both, many times.

Request: `FExpr.mix` and `FExpr.smoothstep` defined by these formulas (as `min`, `max` and
`clamp` are defined from `selectLt`), printed as the formula in both targets, never as the
built-in; with a note that a port that wants the target's built-in gets a different function.

## 36. Arithmetic on literals alone needs a declaration

Status: closed (takakazu #452) by documenting the declaration as the intended idiom (#474, at
`FExpr.checked`), which is what this project does; such an operation is still refused.

`F32Program.checked` rejects `+`, `-`, `*` and `/` whose operands are all literals, because in
WGSL such an expression is a const-expression that the compiler may evaluate with another
precision. The original has several: `(-0.6) - (-1.0)` inside `smoothstep(-1.0, -0.6, t)`, and
in `grading_out` (no parameters at all) every product of the two constant matrices. The port
declares one operand (`let e06: f32 = 0.6;` then `1. - e06`); a WGSL `let` is not a
const-expression, so the operation happens at run time with one rounding. It costs one
declaration per such operation (each `grading_out_ij` declares every entry it reads) and the proofs
are unchanged, but a reader has to know why the declaration is there.

Request: let the lowering bind such literals itself (a fresh `let` per literal operand) or print
the operation so that it is not a const-expression, with the theorem that the value is the
one-rounding value; or document the declaration as the intended idiom.

## 37. No IEEE 754 `maxNum` / `minNum` (Rust's `f32::max`, `f32::min`)

Status: available at the pin (takakazu #479; #453 is still open): `FExpr.maxNum` and `FExpr.minNum`.
Not used here.

`grading.rs` calls `k.max(0.0)`, `k.min(0.0)`, `y.max(1e-5)`, `roundness.min(0.5)` and
`roundness.max(0.5)`. Rust's `f32::max` and `f32::min` return the other operand when one is NaN
(IEEE 754-2008 `maxNum` / `minNum`); `FExpr.max a b` is `a < b ? b : a`, which returns `a` on a
NaN. Where one operand is a literal, writing the comparison with the variable on the side that
loses on a NaN gives Rust's value (`(0 < k) ? k : 0`), which is what the port does; for two
variables there is no such order. WGSL's `max` and `min` leave NaN unspecified, so no single
operation is right for both targets. Tested: the vignette parameters equal the original on NaN
inputs, and `grading_in` of each of the 257 NaN temperatures of `crate/tests/grading.rs` equals
`grading_in(+0)` bit for bit (asserted; `KoukanEvident.Grading.gradingIn_unordered` proves it for
four NaN patterns).

Request: `FExpr.maxNum` and `FExpr.minNum` with Rust's semantics, lowered to `f32::max` and
`f32::min` in Rust and to comparisons and `select` in WGSL, with the lowering theorems.

# Gaps found while porting the stroke marks (koukan-art)

These come from porting four stroke-mark functions of koukan-art's `marks.wgsl` (`cv_stroke_bend`,
`cv_stroke_split`, `cv_stroke_paint`, `cv_stroke_outline`) to `Evidentc.Ir.F32Program`s
(`KoukanEvident.Marks`). Three are generated whole. `cv_stroke_paint` is generated as six parts
that a caller composes with its own `pow` and `sin`. Earlier items came back: `abs`, `step` and
`length` were missing (item 24; `step` is now available, item 40) and were written by their definitions (`abs(x)` as
`x < 0 ? -x : x`, which differs from `abs` only on `-0`, where the generated `cv_stroke_outline`
still equals the original bit for bit on the tested inputs); the vectors (item 25) were written as
pairs of scalars; and literal operands of `smoothstep` needed declarations (item 36). The value
noise of the colour helpers, spliced three times into one function, had to be rewritten as a
function of a name prefix (`KoukanEvident.Color.noiseDecls`; the generated colour code is
unchanged).

## 38. A missing built-in keeps a whole function out of the IR

Status: partly available at the pin (takakazu #488; #454 is still open; related: items 26, 28 and
30). Not used here. `Evidentc.Assumed.AProgram` is an `F32Program` whose declarations may also be
calls of a named target function, printed as such in Rust and WGSL, with lowering theorems for every
set of results the call may have (`AProgram.toRust_results_iff`, `toWgsl_results_iff`). Its check
admits calls of one argument only: checked at `fee578c` (not kept in this repository), a program
that calls `sin` passes and one that calls `pow` is refused, so `cv_stroke_paint` still cannot be
one program.

`cv_stroke_paint` calls `pow(along, mix(1.2, 0.7, speed))` (a non-integer exponent) and `sin` once
each, beside about sixty operations the IR expresses. No program can contain those two calls, so
the port generates the parts around them (`cv_stroke_paint_along`, `_exponent`, `_phase`,
`_start_heap`, `_end_heap`, `_compose`) and every caller composes them with the target's `pow` and
`sin`, in Rust and in WGSL alike. Tested: the composition with Rust's `powf` and `sin` equals the
reading of the original with the model's choices bit for bit on 15,764,801 inputs; on lavapipe each
generated part equals the generated Rust bit for bit on 2^20 random inputs. The composition itself
is outside every proof.

Request: an `FExpr` node for a call of a named target built-in, printed as the built-in in both
targets and evaluated through a function supplied with the interface, so that the lowering
theorems hold for every value the built-in might have and the manifest can list it as an
assumption.

## 39. `Exp.program` has no value a little below `-87`

Status: available at the pin (takakazu #656; #455 closed). Not used here: the port keeps the
workaround below. `Evidentc.Ir.ExpTotal.program` has a value on every `f32` bit pattern
(`ExpTotal.total`): `+inf` from about `88.72` up, `+0` below about `-103.97`, a NaN returned
unchanged, with its Rust and WGSL lowerings. Checked at `fee578c` (not kept in this repository):
its declarations, renamed (item 41), splice into a program for `exp(-s)` that passes
`F32Program.checked` and has a value at `s = 87`, `100`, `165`, `+inf` and NaN. Using it would
change the results where the port selects `0`: for `s` from 87 to about 103.97 (a small positive value
instead of `0`) and for a NaN (NaN instead of `0`). Its error bounds against the real
exponential are not in the library.

`exp(-pow((along - 0.1) / 0.07, 2.0))` takes `exp` of `-s` for a square `s` that reaches about 165
on `[0, 1]`. `Evidentc.Ir.Exp.program` is claimed on `|x| ≤ 87` only, and a little below `-87` its
conversion or bit cast stops having a value (evaluated at `fee578c` on every `f32` from `-87` to
`-88`: none below about `-87.683`; below `-88` only samples, none with a value), so it cannot be
spliced in directly. The port clamps the argument (`x = -min(s, 87)`) and selects `0` from
`s = 87` on, also for a NaN `s`; this changes only results below `2^-126`. The reading stays
`Option`-valued (`KoukanEvident.Marks.heapExp`), because no theorem of the library says that
`Exp.value` has a value on `[-87, 0]` (`Binary32Real.exp_f32_error` says it on `|x| ≤ 87`, but it is
in takakazu's `experiments/binary32-real` and needs mathlib).

The sumi ink (`KoukanEvident.Sumi`) spliced `Exp.program` with the argument `(-v) · K_c`
unclamped, which is in `[-3.25, 0]` on the original's `v ∈ [0, 1]` but not elsewhere, and "no value
in the model" did not become "a defined value in the code" (koukan #38): the generated code still returned
a number, with the wrong sign or a NaN. The bit construction `u32(t) << 23` of `2^k` overflowed
into the sign bit from `(-v) · K_c` about `88.4` up (`v` from about `-27.2` down for red: `+inf`,
then `-0`, then negative values), and for `(-v) · K_c` from about `-1.2e13` down (`v` from
`3.7554050e12` up for red) the reduction `x - k · ln 2` stopped reducing, the polynomial
overflowed and the result was `±inf · 0` (`-0`, then a NaN). The port now clamps it as the heaps
do, at both ends: `x = (-v) · K_c` inside `(-87, 87)`, `87` from `87` on, `-87` otherwise, and the
result is `+0` unless `-87 < (-v) · K_c` (also for a NaN `v`). On `v ∈ [0, 1]` no bit changes
(`ink_of_within`). Two values differ from what the formula without the clamp would give where it
has one: where `(-v) · K_c` is exactly `-87` (`v = 0x41d6593f`, `0x41dc6c1b`, `0x41f1d6c0` for
r, g, b) the result is `+0` instead of `exp_ir(-87) · paper · wash` (about `1.6e-38` times
`paper · wash`), and a NaN `v` gives `+0` where the original's `exp` gives a NaN. Above, `T` stays at `exp_ir(87)`, finite, so a zero `paper · wash` gives `+0`
and not the NaN of `0 · inf` that `ExpTotal`'s `+inf` would give. The result is not a NaN and has
its sign bit clear for every `v` (`ink_not_negative`), given that `exp_ir` is finite and positive
on the clamped arguments, which is tested on every `f32` `v` and not proven, for the reason above.

Request: a variant of `Exp.program` that is total on all `f32` (`+0` or the subnormal below the
normal range, `+inf` above, NaN for NaN), or the theorem that `Exp.value` is `some` on
`|x| ≤ 87` under `Binary32.rne`.

## 40. No `≤` comparison, so no `step` that holds on NaN

Status: available at the pin (takakazu #473; #456 closed; related: item 24): `FExpr.selectLe` and
`FExpr.step`. Not used here.

WGSL's `step(edge, x)` is `1` if `edge ≤ x`, so `0` on a NaN. With `selectLt` only,
`x < edge ? 0 : 1` gives `1` on a NaN, and in `cv_stroke_split` that difference reaches the result
(a NaN `h3` with a finite `v`). Because `x = 0.5` is a literal, the port compares with the `f32`
after it: `edge < 0.50000006 ? 1 : 0`, which is `edge ≤ 0.5` on every `f32`, NaN included
(`KoukanEvident.Marks.step_edge_bits` for the literal; an exhaustive test over all `2^32` patterns).
For two variables there is no such rewrite.

Request: `FExpr.selectLe` (IEEE 754 compareQuietLessEqual), printed as `<=` in both targets, and
`FExpr.step` defined from it, as `min`, `max` and `clamp` are from `selectLt`.

## 41. `Exp.program` cannot be spliced twice into one program

Status: available at the pin (takakazu #472; #457 closed; related: item 28):
`Evidentc.Ir.prefixDecls` renames the declarations under a prefix, and a program with two such
copies passes `F32Program.checked` (checked at `fee578c`, not kept in this repository). Not used here.

`Exp.program`'s declarations are always named `t`, `k`, `r`, `p` and read `x`. `cv_stroke_paint`
has two exponentials, and a second copy of the declarations would repeat the names, which
`F32Program.checked` refuses; there is no renaming. The port has one program per exponential
(`cv_stroke_paint_start_heap`, `cv_stroke_paint_end_heap`) and leaves the sum to
`cv_stroke_paint_compose`'s caller.

Request: a renaming of declarations with a prefix, with the theorem that the values are unchanged,
and `Exp.program` as a function of a prefix and an argument expression.

# Gaps found while porting the tone steps of a woodblock print (koukan-art)

This comes from porting the tone-step function of koukan-art's `shin_hanga.wgsl`
(`print_steps`, `KoukanEvident.PrintSteps`). Earlier items came back and were worked around as
before: `floor` and `fract` (item 29, now with the IR's `floor`), and `smoothstep` and `clamp`
(item 35, reusing `KoukanEvident.Brush.clamp01` and `cubicR`). The generated Rust equals a reading
of the original with Rust's `f32::floor` bit for bit on every `f32` bit pattern of `l` at one
setting.

## 42. `smoothstep` with edges that are not literals has no precondition

Status: new (related: item 35; the library's `smoothstep` is the formula and records no precondition
either).

The original calls `smoothstep(0.5 - soft, 0.5 + soft, f)` with `soft` a parameter. WGSL makes
`smoothstep(low, high, x)` an indeterminate value when `low >= high` (a shader- or
pipeline-creation error only when both are const- or override-expressions), so for `soft <= 0` the
original has no defined result. The port writes the formula, which is defined everywhere: at
`soft = 0` it divides by zero and gives `0`, `1` or, where `fract(s) = 1/2`, NaN
(`KoukanEvident.PrintSteps.nan_at_half`). On lavapipe the original differs from its CPU reading on 16
inputs of the GPU test at `soft = 0`, each with a NaN on one side; in the cases inspected the
built-in gave a number where the formula gives NaN. Neither the IR nor the manifest can state the precondition
`low < high` of the built-in, so a port of `smoothstep` with variable edges silently defines what
the original leaves open.

Request: an `FExpr.smoothstep` (item 35) that records the precondition `low < high` as part of
its meaning (a claim the manifest lists, or a program-level assumption on the parameters), so
that a port can say on which inputs it equals the built-in and on which it only follows the
formula.

The same lack came back for two parameters with no range written down (koukan #33): the
`roundness` of `vignette_radius` (a NaN for every `roundness < 0`; upstream Filament clamps it to
[0, 1]) and `pond.y` of the pond reflection (a NaN at `±0` and tiny positive values; a field of a
parameter struct the library does not set). With no way to state the range as a precondition of
the program, the port adds guards that change no bit inside the range: the roundness of the radius
is taken as `+0` below `0`, and `pond.y` is floored to `0.001` where `0 ≤ pond.y < 0.001` or it is
a NaN (`KoukanEvident.Grading.vRadius_of_nonneg`, `KoukanEvident.EnvelopePond.pond_kept_of_le_half`).
The values outside the range are the port's choice, not the original's.

# Gaps found while porting the pond reflection (koukan-art)

This comes from porting the arithmetic of the reflection branch of the pond function in koukan-art's
`impression.wgsl` (`envelope_pond_r`, `_g`, `_b`, `KoukanEvident.EnvelopePond`). Earlier items came
back and were worked around as before: one program per component of the returned `vec3` (item 31),
each recomputing the three cube roots of `oklab` (item 30) and the value noise; `oklab`,
`from_oklab` and `value_noise` spliced as declarations of the colour helpers' programs, not called
(item 28; `KoukanEvident.Color.fromOklabDeclsOf` was added so that `from_oklab` can be spliced
onto declared values, which leaves the generated colour helpers unchanged); `smoothstep` and
`mix` by their WGSL definitions (item 35), with `0.75 - 0.45` reading one literal from a
declaration (item 36); `-0.07` as the IR's negation (item 32). The texture reads of the original
(`textureDimensions`, `bundle_at` and the decisions on its result) have no counterpart in the IR
(item 27) and stay with the caller; the generated functions return the reflected colour only.

## 43. The kernel check of `F32Program.checked` grows to about 10 GB for a spliced program

Status: closed: takakazu #460, by #468 and #477, which compare names through their codes (related:
items 28 and 31). The measurements below are from Lean v4.19.0, before those changes. At the earlier pin
`6c33f2d` (Lean v4.36.0) the whole module, checked with `lake env lean` on a 4-core x86_64 Linux
machine with 16 GB of memory, took 54 s with a peak of 2.80 GiB of resident memory (one run by
hand). The programs also shrank since (22 declarations per cube root instead of 37, 147 per program in
all), so the two measurements are not of the same programs; how much of the fall is due to that, to
those changes and to the newer Lean is not separated. It was not measured
again at `fee578c`. The manifest's `checked_cost` and the comment in `check.sh` still give only the
old measurement. `KoukanEvident.Grading` and `KoukanEvident.Marks` were not measured, so `check.sh` still builds the module alone. Neither #468 nor #477 checks declarations shared by several programs once (the
second request below).

When this was measured, each of the three programs spliced three cube roots (37 declarations each),
the value noise (44 declarations) and the rest of the formula, about 200 declarations in all. Deciding
`programs_checked` with `decide +kernel` took a peak of 10.0 GB of resident memory
(Lean v4.19.0, x86_64 Linux, one run by hand with `lake env lean` on the module up to that
theorem); checking the three programs in three theorems instead took 218 s and 9.9 GB, so
splitting does not help. The whole module built in about 110 s with a peak of 10.2 GB. Built in
parallel with `KoukanEvident.Marks` (about 7 GB) it was killed for lack of memory on a 16 GiB
machine, so `check.sh` builds it on its own, after `KoukanEvident.Grading`. The three programs
share all but their last three declarations, and the cost grows with each program that splices
the colour helpers, so the port is kept to the one function.

Request: a check of `F32Program.checked` that the kernel can decide for programs of a few hundred
declarations within a few GB, and a way to check declarations shared by several programs once.

# Gaps found while porting the pigment mixing (koukan-art)

This comes from porting three Kubelka–Munk functions of koukan-art's `pigment.wgsl` (`pg_ks`,
`pg_km`, `pg_body`; `KoukanEvident.Pigment`). Earlier items came back and were worked around as
before: the original works on `vec3<f32>` and an `F32Program` returns one value (items 25 and 31), so
`pg_ks` and `pg_body`, whose channels are independent, are one scalar function each, called once
per channel, and `pg_km`, whose channels all depend on the six input channels through the scale
`w`, is one function per output channel, each recomputing `w`; `mix` is written by its WGSL
definition (item 35). `pg_film`, the layer of a given thickness over a background, is not ported:
it calls `tanh` (`let coth = 1.0 / tanh(max(b * s * x, vec3(1e-4)));`), which the IR does not have
and which no issue listed here asks for (item 26 lists `log`, `sin`, `cos`, real `pow`; takakazu
#340 asks for `log`, `sin`, `cos`, `floor`, `fract`). `pg_lay` and the other functions of the file
are not ported either.

Item 33 came back, and here the rewrite is reproduced by a test, not only by a one-off experiment:
on lavapipe (25.2.8, LLVM 20.1.2) the generated `pg_km_r`, `_g`, `_b` and `pg_body` differ from the
generated Rust on 8.7% (`pg_body`) to 12.4% (`pg_km_r`) of the tested in-range results
(`pigment_on_gpu`), and every differing result, on the in-range and on the edge inputs, equals the
CPU reading of the original with `q * q + 2.0 * q` written `q * (q + 2.0)`; with that one change no
tested result of the four functions differs. The hand copy of the original equals the generated
WESL on the in-range inputs, which is consistent with the driver rewriting both alike. The
subtraction `1 + q - sqrt(q q + 2 q)` then cancels: the difference reaches 3.05e-5 for `pg_km` and
7.81e-3 for `pg_body` (where `q` is near `10^5`), and a result near 0 can change sign. The test
therefore asserts a distance of at most 2.1 (`pg_km`) and 2.0 (`pg_body`) ULP of `1 + q` (times
`w` for `pg_km`), the measured maxima, instead of a ULP distance of the result. `pg_body_stable`
and `pg_km_stable_*` (README, "Stable reflectance") avoid the subtraction; the existing functions
stay unchanged.

## 44. `max` of two variables has no form that keeps the original's value on a NaN

Status: first half of the request available at the pin (`FExpr.maxNum`, takakazu #479; #453 is still
open; related: items 24 and 37), not used here; the second half is open.

`pg_km` scales by `w = max(1, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b)))`, a `max` of
six variables. Item 37 kept Rust's `f32::max` where one operand is a literal by putting the
variable on the side that loses on a NaN; with two variables there is no such order. The port
writes WGSL's definition, `FExpr.max a b = (a < b) ? b : a`, in the original's order, which
returns `a` when either operand is a NaN. So the scale depends on where a NaN is:
`KoukanEvident.Pigment.scale_of_unordered_first` proves that a NaN in `a.r` makes `w = 1` whatever
the other channels are, and `scale_of_unordered_last` that a NaN in `b.b` is skipped (both on
every interface, without `Lean.ofReduceBool`); IEEE 754 `maxNum` would skip it in every place. The
CPU reading of the original, written with the same definition, equals the generated code on the
423,296 edge inputs of `crate/tests/pigment.rs`. The original's built-ins on lavapipe do not: the
hand copy differs from the generated WESL on about a third of the `pg_km` edge results, and in the
cases inspected its `max` and `clamp` return the operand that is not a NaN (observed, not asserted:
`pg_ks(NaN)` gives `99.0025`, which is `pg_ks(0.005)`; `pg_body` with `k = 0` and `s` a NaN gives
`1`; `pg_km` with six NaN channels and `t = 0` gives `0.0049973`), where the generated code gives a
NaN. WGSL leaves a NaN operand of `max` and `clamp` unspecified (item 37), so neither is wrong; the
port's value on a NaN is a choice the IR makes for it.

Request: as item 37, `FExpr.maxNum` (and `minNum`) with IEEE 754 `maxNum` semantics and the
lowering theorems; and a way for a program to state which operations it leaves unspecified on a
NaN, so that a claim of bit equality with a target can exclude them explicitly.
