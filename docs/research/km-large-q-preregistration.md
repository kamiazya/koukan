# Pre-registration: the stable reflectance at large and extreme inputs, and range-switched realisations

This file fixes the candidates, domains, oracle and acceptance criteria of the study for issue #28
before any of the new candidates is measured. It is not edited after the measurements start; a
deviation is reported as a deviation in the results document,
`docs/research/km-large-q.md`.

Baseline: `main` at `69622a0`. Nothing in `crates/generated`, the manifests, the vectors, the Lean
models or any default changes. Every candidate is research code beside the existing functions.

Earlier study: #21 measured A, B, C, D and a hybrid E exhaustively over `q` in `[0, 2^17]` (the
domain N below) and over every finite `q > 2^17`, with an exact oracle. This study reuses that
oracle after the applicability check below. The candidate code of A, C and D is unchanged, so the
numbers of #21 for them are a reference: they are reproduced on fixed slices (negative controls,
below), and a mismatch stops the study.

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
| P | `0.5 / (1 + q)` | an asymptotic form, only for large `q`; `R(q) = 1/(2(1+q)) + O(q^-3)` |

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
| V4 | every finite `q` in `[2^125, max]` (`R(q)` subnormal; the overflow boundary of the denominator's sum near `2^127`) | exhaustive |
| X | `+inf`, `-inf`, NaN (5 payloads), negative values (the #21 sample: `10^6` in `(-2, 0)` and `10^6` in `[-2^17, -2]`, seed 1) | listed |

Where intermediates leave the binary32 range, the boundary between "fine" and "overflowed" is
located exactly by bisection over binary32 values and reported for each candidate (the smallest `q`
at which each intermediate is infinite, and the smallest at which the result is wrong).

### From the original inputs

Separately from feeding `q` directly:

* `pg_body(k, s)` with `q = k / max(s, 1e-4)`, binary32. Samples (seed 2, printed):
  * E1 (physical): `k` uniform in `[0, 10]`, `s` log-uniform in `[1e-5, 10]`, `10^6` pairs (as in #21);
  * E2 (extreme): `k` log-uniform over the positive normal binary32 range, `s` log-uniform over
    `[2^-149, max]`, `10^6` pairs, plus `k = max` with `s` in `{2^-149, 1e-4, 1, max}`.
* For E2 the loss in the `q` step is reported apart from the reflectance step: the inputs where
  `q` is infinite although `k / max(s, 1e-4)` is finite over the reals, and where it is zero
  although the real quotient is positive. For those inputs the oracle is still `RN(R(q_real))`,
  computed from the exact rational quotient, so the loss is visible.
* `pg_km`'s path is not repeated: its `k` stays in about `[1.26e-5, 99.0025]` (#21), inside N.

## Oracle

As in #21: `RN(R(q))`, the binary32 value nearest the real `R(q)`, ties to even, including
subnormal results. It is decided from a binary64 approximation of the rationalised form, and exactly
with `fractions.Fraction` whenever the approximation lies within a relative `2^-44` of a binary32
midpoint. The exact test: for a rational `m <= 1 + q`, `R(q) >= m` iff `(1 + q - m)^2 >= q^2 + 2q`.

Applicability check, done before any candidate is measured:

1. The binary64 approximation is finite and nonzero on every finite binary32 `q >= 0` (`q^2 <= 2^256`,
   far inside binary64). Its relative error bound of #21 (`< 2^-50`) assumes no binary64 underflow,
   which holds because the smallest `R(q)` is about `2^-129`.
2. A subnormal binary32 result has a coarser grid, so the midpoint test there uses the absolute
   distance to the subnormal midpoints; `2^-44` relative to `R(q)` is finer than that grid, so the
   test stays conservative. This is checked on every input of V4 and on `10^4` random inputs
   by comparing against the decimal cross-check below.
3. Independent cross-check: on `10^4` random inputs of each of N, T and V1–V4, and on every
   input printed in a table, `R(q)` is evaluated with `decimal` from the ORIGINAL form, with
   `100 + 2 log10(max(q, 1))` digits, rounded to binary32 with subnormals, and must agree.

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
| K2 | no negative result | every domain |
| K3 | no zero result (`RN(R(q))` is positive for every finite `q >= 0`) | every domain |
| K4 | monotone: no violation between consecutive inputs, including across a threshold | each of N, T, V1–V4, and over their union |
| K5 | no NaN or infinite result | Z, T, N, V1–V4 |
| K6 | `+0` and `-0` give 1; `+inf` gives `+0`; NaN gives NaN; every negative input gives NaN (guarded forms) | Z, X |

A candidate is "valid on a domain" when K1 (or K1s), K2, K3, K4 and K5 hold there. The result is
the table of valid domains per candidate; no candidate is declared the winner by this file.

## Thresholds

The thresholds of the range-switched candidates are not set from the measurements of their own
evaluation data.

* Candidate thresholds: `τ` in `{2^10, 2^16, 2^20, 2^24, 2^32, 2^48, 2^60}`. These are fixed here.
* Exploration set: the binary32 values whose bit pattern has a least significant bit of 0, in N, V1,
  V2, V3 and V4.
* Selection rule, applied to the exploration set only: the smallest `τ` such that the candidate meets
  K1 to K5 on every domain of the exploration set. If no `τ` qualifies, the one with the fewest
  violated domains, and then the smallest maximum ULP distance, is selected and reported as
  failing.
* Evaluation: the selected `τ` is then evaluated on every input, including the odd bit patterns, and
  across the threshold (the 2^16 consecutive inputs on each side). Both the exploration and the
  evaluation results are reported.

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

## Cost

* Static: the number of each operation (`+`, `*`, `/`, `sqrt`, comparisons and selections) per
  candidate.
* CPU time: a Rust release loop over `2^24` inputs evenly spaced in bit patterns over N, and the same
  over V1 to V4, with the median of 7 runs, measured interleaved across candidates. It is a
  measurement on this machine only.
* GPU time on lavapipe is not used as a performance result (a software rasteriser), and is recorded
  only if measured.

## Negative controls

* NC must fail K1 on N.
* A must reproduce `pg_body(9.350367546081543, 2.733606015681289e-05) = -0.0078125`.
* Reproduction of #21 on fixed slices: the maximum ULP distance of A, C and D on the band `[1, 16)` (#21:
  1,367, 3, 3), and the number of zero results of C on `[2^64, 2^126)` (#21: all 520,093,696). A
  mismatch stops the study until it is explained.
* Planted oracle error: one input of N given a wrong oracle value, one ULP off, must show up as a
  disagreement in the decimal cross-check.
* One deliberately wrong candidate result per domain (the result `nextafter` toward zero at one input
  that is otherwise correct) must raise the ULP maximum by one, and must show as a monotonicity
  violation where it breaks the order.

## Out of scope

A change of a default, of a generated file, a manifest claim or a vector; a GPU other than lavapipe; a
proven error bound (a separate study); koukan-art's own inputs (not available).
