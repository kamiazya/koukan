# Pre-registration: the full `pg_body` path `(k, s)` for A, C and CF at τ = 2^24

Follow-up to `docs/research/km-large-q.md` (branch `research/km-large-q`, head `7e5fb7c`). Written
before any of the measurements below was run. It is not edited after the measurements start; its
SHA-256 is recorded in `full-path-results.md` when the first measurement starts, and every departure
is listed there under "Deviations", dated.

Decision under study (binding, from the author): A stays the default; C and CF with the switch at
`q = 2^24` are candidates. Nothing in `crates/generated/src`, the manifests, the vectors, the Lean
models, `check.sh` or any default changes. The new code is research code in new test files of
`crates/generated/tests/` (ignored by default) and in `research/km-large-q/`.

## The path and the candidates

`pg_body(k, s)` (generated, `crates/generated/src/pigment.rs`):
`q = k / (s < 1e-4 ? 1e-4 : s)` in binary32 (`1e-4` is the binary32 literal `0x38d1b717`, called
`L` below), then the reflectance of `q`. Write `s' = (s < L ? L : s)` and `q_f32 = RN(k / s')`.

| Id | Reflectance of `q` |
|---|---|
| A | `(1 + q) - sqrt(q*q + 2*q)` (the generated `pg_body`; the current default) |
| C | `1 / ((1 + q) + sqrt(q*(q + 2)))` |
| CF | `q < 2^24 ? C : F`, `F = r / ((1 + r) + sqrt(1 + u))`, `r = 1/q`, `u = 2/q`; written once with `if` and once as a select (both arms evaluated, the result chosen by a mask in Rust and by WGSL `select` on the GPU) |

The candidate functions are those of `crates/generated/tests/common/km_large_q.rs` (`refl_a`,
`refl_c`, `refl_f`, `hybrid_if`, `hybrid_select`), unchanged.

## Reference

`E(k, s) = RN(R(k / s'))`: the real reflectance of the real quotient (with `s'` as above, which is
exact: the `max` selects an operand), rounded once to binary32, ties to even, gradual underflow.
For `q_real = 0` it is 1. It is computed in Rust as a binary64 approximation of the rationalised
form, rounded to binary32, and decided exactly whenever the approximation lies within a relative
`2^-44` of a binary32 midpoint: for a dyadic `m <= 1`, `R(k/s') >= m` iff `(1 - m)^2 s' >= 2 k m`
(from `(1 + q - m)^2 >= q^2 + 2q`, valid because `1 + q - m >= 0`), compared in integer arithmetic.
`E_q(q) = RN(R(q))` for a binary32 `q` is the same reference with `s' = 1`; `E_q(+inf) = +0`.

Applicability checks, run before the candidates are measured:

1. An independent oracle: Python `decimal` with the original form `1 + q - sqrt(q^2 + 2q)` at
   `110 + 2 ceil(log10(max(q, 1)))` digits on the exact rational `q`, rounded to the binary32 grid
   with `fractions.Fraction`, on 10^5 inputs drawn from the sweeps below (seed 21) and every input
   printed in a results table. Any disagreement stops the study.
2. The exact comparison on inputs with a known answer: `R(1/4) = 1/2` exactly (k = 1, s = 4), so
   `R = 0.5` compares equal, and below/above the neighbouring binary32 values.
3. Every exactly decided input is counted per set.

## Distances

ULP distance between two binary32 values: the difference of their positions in the ordered list of
binary32 values (as in the earlier study; a subnormal ULP is `2^-149`). A NaN has no distance and is
counted apart; a NaN result fails every accuracy hypothesis.

Per input and candidate: **end to end** `d_e = dist(y(k, s), E(k, s))`; **reflectance step**
`d_r = dist(y, E_q(q_f32))`; **q step** `d_q = dist(E_q(q_f32), E(k, s))` (the loss of the rounding
of `q` alone, independent of the candidate).

Propagation of the rounding of `q`: for finite normal `q_f32 > 0` with `q_f32 != q_real`, the
relative change `ρ_q = (q_f32 - q_real) / q_real` and `ρ_R = R(q_f32)/R(q_real) - 1`, evaluated in
binary64 without cancellation (`R(a)/R(b) - 1 = (b - a)(1 + (a + b + 2)/(S(a) + S(b)))/D(a)` with
`S(q) = sqrt(q(q + 2))`, `D(q) = 1 + q + S(q)`; `q_f32 s' - k` is exact in binary64). The argued
condition number is `κ(q) = |d ln R / d ln q| = sqrt(q/(q + 2)) < 1`.

## Input sets

Every set includes `k = -0` where `k` is swept. NaN inputs, `k < 0`, and `k = s = +inf` are not in
the domain (the physical `k`, `s` are non-negative and finite); they are listed in an edge table only.

* **L_k (exhaustive in k):** for each fixed `s` in {any `s < L` (represented by `1e-5`; that every
  `s < L`, including `-inf`, `-0`, `+0` and subnormals, gives `s' = L` is checked on every
  non-NaN binary32 `s` below `L`), `L`, `nextup(L)`, `1e-3`, `0.1`, `1`, `3`, `10`, `2^20`, `2^64`,
  `max`, `+inf`}: every binary32 `k` from `+0` to `+inf` in increasing order, and `-0`. `s = 1` is
  the exhaustive sweep in `q` alone (`q_f32 = k` exactly).
* **L_s (in s):** for each fixed `k` in {`+0`, `2^-149`, `1e-30`, `1e-3`, `0.5`, `1`,
  `9.350367546081543`, `10`, `1e20`, `3.4e34`, `max`, `+inf`}: every non-NaN binary32 `s` from `-inf`
  to `+inf` in increasing order, except that below `L - 2^16` ULPs only every 64th bit pattern (and
  `-inf`, `-0`, `+0`, the smallest subnormal) is taken, since `s'` does not depend on `s` there.
* **G (documented range):** `k` every `2^15`-th bit pattern from `+0` to `10` and `10` itself, times
  `s` every `2^12`-th bit pattern from `1e-5` to `10`, `10` itself and every bit pattern within
  `2^11` of `L`. The documented range is the tested range of the manifest's `reading_cpu`
  (`k` in `[0, 10]`, `s` from `1e-5` to `10`); the manifest documents no other domain.
* **R1 (random, physical):** 10^9 pairs, `k` uniform in `[0, 10]`, `s` log-uniform in `[1e-5, 10]`
  (SplitMix64, seed 11).
* **R2 (random, everything):** 10^9 pairs, `k` with a uniform bit pattern in `[+0, +inf]`, `s` a
  uniform non-NaN bit pattern (SplitMix64, seed 12).
* **E1, E2:** the earlier study's `pg_body` samples (`measure.py vectors FILE e`, seed 2).
* **GPU set:** generated in the test: G thinned (`k` every `2^18`-th, `s` every `2^15`-th bit
  pattern), every `k` within `2^12` ULPs of `2^24 s'` for `s` in {`1`, `3`, `L`, `10`}, every `k`
  within `2^12` ULPs of the overflow threshold of `k / L`, `2^20` pairs of R2's distribution (seed
  13), and the edge inputs.

## Hypotheses and refutation conditions

H1 (q alone, L_k at `s = 1`, every binary32 `q >= 0` and `+inf`): CF (both forms) has `d <= 3` ULP
(subnormal ULPs where the reference is subnormal), no NaN, no negative result, and `+0` only at
`q = +inf`. C equals the reference within 3 ULP below `2^64` and returns `+0` on all of `[2^64, max]`.
A has NaN at `+inf` and negative results. *Refuted* for CF by any finite `q >= 0` with `d > 3`, a NaN,
a negative result, or a zero.

H2 (full path, finite `q_f32`): over L_k, L_s, G, R1, R2, every input with a finite `q_f32` has
`d_e <= 4` for CF, and for C wherever `q_f32 < 2^64`; `d_r <= 3`. *Refuted* by one input above.

H3 (q step): for finite normal `q_f32`, `d_q <= 1`, and `|ρ_R| <= κ_max |ρ_q| (1 + 2^-20)` with
`κ_max = κ(max(q_f32, q_real))`; hence `|ρ_R| < |ρ_q| <= 2^-24`. *Refuted* by one input above. For
subnormal or zero `q_f32`, `d_q` is reported only (`R` rounds to 1 or its predecessor there).

H4 (overflow): `q_f32 = +inf` exactly when `k / s'` overflows (`k > max · s'` up to rounding) or
`k = +inf`; there C and CF return `+0`, A returns NaN, and CF's and C's absolute error is at most
`R(max) ≈ 1.47e-39` for finite `k` (while `d_e` can reach about `2^20` subnormal ULPs). *Refuted* by a
different return value, a NaN from C or CF, or a larger absolute error.

H5 (NaN-freedom): on every input of the domain (`k` in `{±0} ∪ (0, max] ∪ {+inf}`, `s` non-NaN, not
both infinite), C and CF (both forms, selected result) are never NaN. In the select form, the
unselected arm F is NaN exactly when `q_f32 <= 2^-128` (including `q_f32 = ±0`; `1/q` is `+inf`)
and the unselected arm C is never NaN. *Refuted* by a NaN in a selected result, or an arm NaN
outside the stated set.

H6 (monotonicity): CF (both forms) and C are non-increasing in `q` over every pair of consecutive
binary32 `q` from `+0` to `+inf` (C only up to the overflow, where it is constant 0), with particular
report of every pair within `2^20` ULPs of `2^24`; along L_k the result is non-increasing in `k`, and
along L_s non-decreasing in `s`. (Argued: `RN` of the quotient is monotone in each argument, so the
path inherits monotonicity in `q`.) *Refuted* by one violating pair. A's violations are counted.

H7 (CPU vs GPU, lavapipe only, the GPU set): `q_f32`, C and CF (`if` and `select`) equal Rust bit for
bit; A differs (the earlier study found lavapipe factoring `q*q + 2*q`). *Refuted* by any difference
in `q`, C or CF. Not extended to any other driver or GPU.

H8 (cost): reported, not hypothesised as a pass/fail: static operation counts per form including the
`q` step; a Rust release timing of the full path (A = generated `pg_body`, C, CF `if`, CF select) on
2^22 pairs per set (R1's distribution; R2's; pairs with `q_f32 >= 2^24`; R1 sorted by `q`), 11
runs interleaved, median and min–max, the whole measurement run twice. A time difference smaller
than the larger run-to-run spread of the two forms is reported as not distinguished.

H9 (compatibility with A, E1 and E2): C and CF give the same bits on E1 (its `q < 2^24`). The
number of outputs that differ from A, the distribution of `dist(candidate, A)` in ULP and the
absolute difference, and per changed output whether the candidate is closer to `E`, equal, or
farther. Prediction: no changed output is farther from `E` than A's where A's `d_e > 4`.

## Negative controls (must detect)

* A planted 1-ULP error: the reference itself used as a candidate, with the input at one fixed
  position of L_k (`s = 3`) moved one ULP; the counts must show exactly one input at distance 1 and
  all others at 0.
* A planted reversal: the same reference-as-candidate with the results of two consecutive inputs of
  L_k (`s = 3`, one fixed position where the reference strictly decreases) swapped; the monotonicity
  count must be exactly 1.
* The known counterexample: `pg_body(9.350367546081543, 2.733606015681289e-5) = -0.0078125`, and A
  equals the generated `pg_body` on every input of every set.
* On the GPU: one WGSL form with a planted change (C with `+ 2.0` replaced by `+ 2.0001`) must differ
  from Rust.

## Limits declared in advance

No error bound is proven; every statement above is a measurement on the stated inputs, or an
argument. The GPU result covers lavapipe on this machine only. Timings cover this virtual CPU only.
