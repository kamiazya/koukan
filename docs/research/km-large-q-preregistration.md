# Pre-registration: the stable reflectance at large and extreme inputs, and range-switched realisations

This file fixes the candidates, domains, oracle and acceptance criteria of the study for the issue "Stable reflectance for very large q: compare the C, D and F forms and range-switched realisations" (#28)
before any of the new candidates is measured. It is not edited after the measurements start; a
deviation is reported as a deviation in the results document,
`docs/research/km-large-q.md`. Revision 2 (before any measurement) applies the corrections of an
independent review of revision 1.

Baseline: `main` at `69622a0`. Nothing in `crates/generated`, the manifests, the vectors, the Lean
models or any default changes. Every candidate is research code beside the existing functions.

Earlier study: the research Draft "Numerically stable Kubelka–Munk reflectance" (#21) measured
A, B, C, D and a hybrid E exhaustively over `q` in `[0, 2^17]` and over every finite `q > 2^17`,
with an exact oracle. This study reuses that oracle after the applicability check below, and
extends it to rational `q` for the path from `k` and `s`. A, C and D are measured again on every
domain, because the domains, the measures and the range-switched candidates are new, and running
them in the same harness is cheaper than joining two harnesses; #21's numbers are reproduced on
fixed slices (negative controls), and a mismatch stops the study.

## The function

For `q >= 0`, `R(q) = 1 + q - sqrt(q^2 + 2q)`, the reflectance of an infinitely thick
Kubelka–Munk layer. Over the reals, `R(q) = 1 / ((1 + q) + sqrt(q (q + 2)))`, and for `q > 0`
also `R(q) = (1/q) / (1 + 1/q + sqrt(1 + 2/q))` (divide the numerator and the denominator by
`q`). `R` is strictly decreasing on `[0, ∞)` with `R(0) = 1` and `R(q) ~ 1 / (2 q)` as `q → ∞`
(proven over the reals in `lean/km-real`, except the asymptotic statement, which is an argument).

`pg_body(k, s)` computes `q = k / max(s, 1e-4)`; each channel of `pg_km` computes `q = k` from
`pg_ks` and `mix`, and multiplies the reflectance by `w`.

## Arithmetic

Binary32 throughout: one round-to-nearest-even rounding per operation, correctly rounded `sqrt`,
gradual underflow (no flush to zero), no FMA contraction, no reassociation, evaluation in the
order written. The reference implementation is numpy `float32` ufuncs (single thread), cross-checked
against Rust `f32` on x86_64 on the vectors described below.

## Candidates

`r = 1/q`, `u = 2/q`. Every candidate is listed without a guard; the guarded form adds
`q < 0 ? sqrt(q) : ...` in front, as the stable functions do.

| Id | Expression | Note |
|---|---|---|
| A | `(1 + q) - sqrt(q*q + 2*q)` | the current default |
| C | `1 / ((1 + q) + sqrt(q*(q + 2)))` | the stable functions |
| D | `1 / ((1 + q) + sqrt(q)*sqrt(q + 2))` | |
| F | `r / ((1 + r) + sqrt(1 + u))` with `r = 1/q`, `u = 2/q` | as proposed, for `q > 0` |
| F2 | `r / ((1 + r) + sqrt(1 + 2*r))` with `r = 1/q` | F with one division fewer |
| P | `0.5 / (1 + q)` | an asymptotic form, for large `q` only; `R(q) = 1/(2(1+q)) + O(q^-3)` (an argument, not proven) |

Range-switched candidates, with a threshold `τ` (chosen as described under "Thresholds"):

| Id | Expression |
|---|---|
| CF | `q < τ ? C : F` |
| CF2 | `q < τ ? C : F2` |
| CD | `q < τ ? C : D` |
| CP | `q < τ ? C : P` |

Negative control candidate NC: C with the `+` before `sqrt` replaced by `-`.

No other candidate is added after a measurement. A candidate proposed later is a new study with its
own pre-registration.

Every candidate is measured on every domain, and a failure is reported as a failure. Known in
advance from the formulas, and stated here so that they are not read as findings: F and F2 are NaN
at `q = ±0` (`1/0` is infinite) and lose `r = 1/q` to infinity for subnormal `q` and near
`2^-128`; P is far from `R(q)` for small `q`, so it is only meaningful inside the range-switched
candidates.

## Domains

The domains are disjoint unless stated, and each is reported on its own. N, T and the V domains are
measured exhaustively, every binary32 value in them; the samples are named as samples.

| Id | Inputs | Coverage |
|---|---|---|
| Z | `+0`, `-0` | both |
| T | every subnormal `q > 0`, and every normal `q` in `[2^-126, 2^-100)` | exhaustive |
| N | every `q` in `[2^-100, 2^17]` (with T and Z: #21's domain N) | exhaustive |
| V1 | every `q` in `(2^17, 2^62)` | exhaustive |
| V2 | every `q` in `[2^62, 2^66)` (the overflow boundary of `q*(q + 2)`, near `2^64`) | exhaustive |
| V3 | every `q` in `[2^66, 2^125)` (`R(q)` normal) | exhaustive |
| V4 | every finite `q` in `[2^125, max]` (`RN(R(q))` subnormal except at `q = 2^125` itself; the overflow boundary of the denominator's sum near `2^127`) | exhaustive |
| X | `+inf`, `-inf`, NaN (5 payloads), negative values (the #21 sample: `10^6` in `(-2, 0)` and `10^6` in `[-2^17, -2]`, seed 1) | listed |

Where intermediates leave the binary32 range, the boundary between "fine" and "overflowed" is
located exactly by bisection over binary32 values and reported for each candidate (the smallest `q`
at which each intermediate is infinite, and the smallest at which the result is wrong).

Loss of information that is not an overflow is recorded too, per candidate and domain: the first `q`
from which `1 + q == q` and `q + 2 == q` (absorption), and the range where `r = 1/q` (F, F2) is
subnormal and so carries fewer than 24 significant bits.

### From the original inputs

Separately from feeding `q` directly:

* `pg_body(k, s)` with `q = k / max(s, 1e-4)`, binary32, where `1e-4` is the binary32 constant
  `0x38d1b717` that the generated code uses. The generated code writes the floor as a selection
  (`s < 1e-4 ? 1e-4 : s`), which differs from `max` only for a NaN `s`; E1 and E2 have finite `s`. Samples (seed 2, printed):
  * E1 (physical): `k` uniform in `[0, 10]`, `s` log-uniform in `[1e-5, 10]`, `10^6` pairs (as in #21);
  * E2 (extreme): `k` log-uniform over the positive normal binary32 range, `s` log-uniform over
    `[2^-149, max]`, `10^6` pairs, plus `k = max` with `s` in `{2^-149, 1e-4, 1, max}`.
* For E2 the loss in the `q` step is reported apart from the reflectance step: the inputs where
  `q` is infinite although `k / max(s, 1e-4)` is finite over the reals, and where it is zero
  although the real quotient is positive. For those inputs the oracle is still `RN(R(q_real))`,
  computed from the exact rational quotient `k / max(s, 1e-4)` (which can exceed the binary32
  range, up to about `2^141`), so the loss is visible. The oracle is extended to rational `q` for
  this (see the applicability check).
* `pg_km`'s path is not repeated: its `k` stays in about `[1.26e-5, 99.0025]` (#21), inside N.

## Oracle

As in #21: `RN(R(q))`, the binary32 value nearest the real `R(q)`, ties to even, including
subnormal results. It is decided from a binary64 approximation of the rationalised form, and exactly
with `fractions.Fraction` whenever the approximation lies within a relative `2^-44` of a binary32
midpoint. The exact test: for a rational `m <= 1 + q`, `R(q) >= m` iff `(1 + q - m)^2 >= q^2 + 2q`.

Applicability check, done before any candidate is measured:

1. The binary64 approximation is finite and nonzero on every finite binary32 `q >= 0`
   (`q^2 <= 2^256`, far inside binary64), and on every rational `q` of E2 (below `2^142`, so
   `q^2 < 2^284`). Its relative error bound of #21 (`< 2^-50`) assumes no binary64 underflow, which
   holds because the smallest `R(q)` is about `2^-129` for binary32 `q` and about `2^-143` for E2.
   For E2, rounding the rational `q` to binary64 first adds a relative error of at most `2^-53` to
   `R(q)`, because the relative condition number of `R` is `q / sqrt(q^2 + 2q) <= 1`; the total stays
   below `2^-49`, inside the tolerance `2^-44`.
2. The midpoint test uses the relative tolerance `2^-44 R(q)`, as in #21's code. Since the binary64
   approximation is within `2^-50 R(q)` of `R(q)`, every input whose real value and approximation
   lie on different sides of a binary32 midpoint is caught by the test and decided exactly, whatever
   the spacing of the binary32 grid there, subnormal results included. The exact decision is
   extended from binary32 `q` to rational `q` (the same comparison `(1 + q - m)^2 >= q^2 + 2q`,
   with `q` a `Fraction`).
3. Independent cross-check: on `10^4` random inputs of each of N, T, V1–V4 and E2, on every input
   printed in a table, and on every input where a negative control plants an error, `R(q)` is
   evaluated with `decimal` from the ORIGINAL form with `100 + 2 log10(max(q, 1))` digits, converted
   to a `Fraction`, and rounded directly to the binary32 grid (subnormals on the `2^-149` grid, ties
   to even), never through binary64, and must agree. Inputs where `R(q)` is exactly a binary32
   value or a midpoint (for example `R(1/4) = 1/2`) are decided by the exact comparison and counted.

## Measures

* ULP distance `|ord(y) - ord(RN(R(q)))|`. `ord` maps binary32 values to integers monotonically, with
  `ord(+0) = ord(-0) = 0` and neighbouring values one apart, subnormals included (so in V4 one ULP is
  the subnormal spacing `2^-149`).
* Absolute error `|y - R(q)|` and relative error `|y - R(q)| / R(q)`, from the binary64
  approximation.
* Distribution: the 50th, 99th and 99.99th percentile and the maximum, plus a histogram of the
  ULP distances 0, 1, 2, 3, 4 and above 4.
* Counts: negative results; zero results; NaN; infinite results; monotonicity violations (two
  consecutive binary32 `q1 < q2` in the domain with `y(q2) > y(q1)`; across a threshold, counted
  separately).
* Overflow and underflow of intermediates: the first `q` where each intermediate is infinite or zero.

## Acceptance criteria

The criteria are per candidate and per domain. Nothing is pooled across domains.

| Id | Criterion | Domains |
|---|---|---|
| K1 | maximum ULP distance `<= 4` | N (the existing criterion), T, V1, V2, V3 |
| K1s | maximum ULP distance `<= 4` subnormal ULPs | V4 |
| K2 | no negative result | Z, T, N, V1–V4 |
| K3 | no zero result (`RN(R(q))` is positive for every finite `q >= 0`) | Z, T, N, V1–V4 |
| K4 | monotone: no violation between consecutive inputs, including across a threshold | each of N, T, V1–V4, and over their union |
| K5 | no NaN or infinite result | Z, T, N, V1–V4 |
| K6 | `+0` and `-0` give 1; `+inf` gives `+0`; NaN gives NaN; every negative input gives NaN (guarded forms) | Z, X |

A candidate is "valid on a domain" when every criterion listed for that domain holds there: K1 (or
K1s), K2, K3, K4 and K5 on T, N and V1–V4; K2, K3, K5 and K6 on Z (both values must give exactly 1);
K6 on X. The result is the table of valid domains per candidate; no candidate is declared the winner
by this file.

## Thresholds

The thresholds of the range-switched candidates are fixed here, not fitted.

* Candidate thresholds: `τ` in `{2^10, 2^16, 2^20, 2^24, 2^32, 2^48, 2^60}`.
* Every `τ` is evaluated on every input of every domain. This is cheap: a range-switched candidate's
  result is the result of one of its two base candidates, so the full table over all `τ` is assembled
  from the base candidates' results plus the inputs across each threshold.
* Selection rule, fixed here: the smallest `τ` for which the candidate is valid on every domain T, N
  and V1–V4, and also has no monotonicity violation over their union (K4 over the union, which
  includes the pairs across the domain boundaries and across `τ`). Smallest, because above `τ` the second form costs more operations (F and F2 one or two
  divisions and an extra `sqrt` argument) or is less accurate near its threshold (P), so the first
  form, C, should cover as much as it can. If no `τ` qualifies, the one with the fewest invalid
  domains, then the smallest maximum ULP distance, is reported, marked as failing.
* An exploration and evaluation split over neighbouring binary32 values would not be independent for
  a deterministic, smooth function and is not used. The independent checks of the selected `τ` are
  the paths and targets that did not take part in the selection: the `pg_body` samples E1 and E2, the
  Rust `f32` run and the lavapipe run.

## CPU and GPU

* CPU: Rust `f32` (rustc 1.97.1, release, x86_64) runs on the vectors below, and every result must
  equal numpy's bit for bit. A difference is reported, not resolved by changing either side.
* Vectors: every 4096th binary32 of each domain, every input within 2^12 ULPs of each located
  overflow boundary and of each threshold, and the inputs of X.
* GPU: Mesa lavapipe only, WGSL. Each candidate is run on the same vectors. Each range-switched
  candidate is run in two forms: `select(...)` (both branches evaluated) and `if` / `else`. Reported
  per candidate and form: the differences from the Rust result, and the domains where they occur.
  Lavapipe's handling of subnormal inputs and results (flush to zero or not) is measured on T and V4
  and reported. Nothing is generalised to other drivers: WGSL allows an implementation to assume
  that no value is a NaN or an infinity, and to flush subnormals.
* Effect of evaluating the branch not taken: in the `select` form, both branches are evaluated
  for every input. For each input it is recorded whether the unselected branch produced an infinity
  or a NaN. That is harmless in IEEE arithmetic, but under the no-NaN/infinity assumption the
  compiler may use it.
* Flush to zero, emulated on the CPU: every candidate is also run with subnormal inputs and
  subnormal intermediate and final results replaced by zero of the same sign (numpy, after each
  operation), on T, V4 and the E2 sample, and compared with the gradual-underflow results. This shows
  what an FTZ target would do; it does not show that any target does it.
* Branch and select on the CPU: each range-switched candidate is also written in Rust with `if` and
  with an arithmetic select (both branches computed, then chosen), and timed on inputs in order and on
  the same inputs shuffled (seed 3), to separate the cost of branch misprediction.
* Pinned versions, recorded with the results: Python, numpy, rustc, wgpu, Mesa, LLVM, the lavapipe
  adapter string, and the CPU model.

## How the requirement is expressed

The results document records, for each valid realisation, what a compiler (here: the generator)
would need to be told to choose it: the mathematical function and its domain, the input range
expected, the error allowed per range, the properties required (positivity, monotonicity, values at
`0` and `+inf`, NaN on negatives), and what may not be assumed of the target (gradual underflow,
NaN and infinity). It is a written analysis, not an implementation.

## Cost

* Static: the number of each operation (`+`, `*`, `/`, `sqrt`, comparisons and selections) per
  candidate.
* CPU time: a Rust release loop over `2^24` inputs evenly spaced in bit patterns over N, and the same
  over V1 to V4, with the median of 7 runs, measured interleaved across candidates. It is a
  measurement on this machine only.
* GPU time on lavapipe is not used as a performance result (a software rasteriser), and is recorded
  only if measured.

## Negative controls

* NC must fail K1 on N. It fails grossly, so it only checks that the harness reports failures at all.
* A must reproduce `pg_body(9.350367546081543, 2.733606015681289e-05) = -0.0078125`.
* Reproduction of #21 on fixed slices: the maximum ULP distance of A, C and D on the band `[1, 16)`
  (#21: 1,367, 3, 3), and the number of zero results of C on `[2^64, 2^126)` (#21: all 520,093,696).
  A mismatch stops the study until it is explained.
* Planted oracle error: one input of N is given a wrong oracle value, one ULP off. That input is
  included in the decimal cross-check, and must show as a disagreement.
* Planted candidate error, per domain, on a copy of the domain's oracle array `RN(R(q))` (distance 0
  everywhere and monotone by construction), not on a candidate, so that the control exists in every
  domain, including those where a candidate returns 0 throughout. At one input the value is moved one
  ULP toward zero, and that input's distance must be reported as 1. At another input it is moved one
  ULP away from the oracle, and the reported maximum must be exactly 1. At one input that is not the
  first of its domain and whose value is below its predecessor's, the value is set to the next binary32
  value above its predecessor's, and the monotonicity count must be exactly 1. Each control is run on
  a fresh copy.

## Out of scope

A change of a default, of a generated file, a manifest claim or a vector; a GPU other than lavapipe; a
proven error bound (a separate study); koukan-art's own inputs (not available).
