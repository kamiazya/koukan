# Pre-registration: numerically stable Kubelka–Munk reflectance

This file fixes the definitions, domains and acceptance criteria of the experiment in
`docs/research/km-stability.md` before any measurement of the candidates is taken. It is not
edited after the measurements; a deviation is reported in the results document as a deviation.

Baseline: `main` at `8578ba7`. Nothing in `crates/generated/src`, the manifests, the vectors or any
default changes. The candidates are added beside the existing functions as research code.

## The function

For a ratio `q >= 0` of absorption to scattering, the reflectance of an infinitely thick layer is

```
R(q) = 1 + q - sqrt(q^2 + 2q)            (real numbers)
```

It is used by `pg_body(k, s)` with `q = k / max(s, 1e-4)` and by each channel of `pg_km` with
`q = k = mix(pg_ks(a / w), pg_ks(b / w), t)` and the result multiplied by `w`.

## Candidates

Binary32 throughout, one round-to-nearest-even rounding per operation, correctly rounded `sqrt`,
no FMA contraction and no reassociation (Rust `f32` on x86_64; numpy `float32` in the scripts). The
order of evaluation is the one written.

| Id | Expression |
|---|---|
| A | `(1 + q) - sqrt(q*q + 2*q)` (the current generated code; baseline) |
| B | `1 / ((1 + q) + sqrt(q*q + 2*q))` |
| C | `1 / ((1 + q) + sqrt(q*(q + 2)))` |
| D | `1 / ((1 + q) + sqrt(q)*sqrt(q + 2))` (wide-range comparison) |
| E | `A` if `q < 1/64`, otherwise `B` (optional hybrid, `tau = 1/64` = `0x3c800000`) |

B and C are the primary candidates. The stable functions add one guard in front of B, C and D:
`if q < 0 { sqrt(q) } else { ... }` (in Rust `sqrt` of a negative number is NaN). The guard is
false for `+0`, `-0` and NaN, so it does not change any result on the domains N and S below.

Required semantics of the stable functions (tested, not part of the error metric):
`q = +inf` gives `+0`; every `q < 0` (including `-inf`) gives NaN; NaN gives NaN; `+0` and `-0`
give `1`.

## Oracle

For a binary32 input `q` (an exact dyadic rational), the oracle is `RN(R(q))`, the binary32
value nearest to the real `R(q)`, ties to even. It is decided exactly:

* for every rational `m <= 1 + q`, `R(q) >= m` if and only if `(1 + q - m)^2 >= q^2 + 2q`
  (both sides of `1 + q - m >= sqrt(q^2 + 2q)` are nonnegative), and `R(q) = m` exactly when
  equality holds;
* an approximation is computed in binary64 from the rationalised form
  `1 / ((1 + q) + sqrt(q*q + 2*q))` (relative error below `2^-50` on every binary32 `q >= 0`,
  by the usual first-order count of six roundings of a sum of positive terms) and rounded to
  binary32; whenever it lies within a relative `2^-44` of a binary32 midpoint, the rounding is
  decided by the exact comparison above with Python `fractions.Fraction`.

Independent cross-check: on at least 10,000 random `q` from the domain N and on every `q` printed
in a table, `R(q)` is also evaluated in `decimal` from the ORIGINAL (unrationalised) form with
`100 + 2 log10(max(q, 1))` digits, and must round to the same binary32 value.

For `pg_km` the oracle of one channel is `RN(R(k) * w)` for the binary32 `k` and `w` the shared
code computes; `R(k) * w >= m` is decided as `R(k) >= m / w`. For `pg_body` it is `RN(R(q))` for
the binary32 `q = k / max(s, 1e-4)` the shared code computes. The candidates differ only in the
reflectance step, so this isolates that step.

## Error measures

* **ULP error** (primary): `|ord(y) - ord(RN(R(q)))|`, where `ord` maps binary32 values to
  integers monotonically with `ord(+0) = ord(-0) = 0` and consecutive finite binary32 values one
  apart (subnormals included). A NaN or infinite result is not given an ULP error; it is counted
  separately.
* Absolute error `|y - R(q)|` and relative error `|y - R(q)| / R(q)`, from the binary64
  approximation of `R(q)` (enough for three significant digits).
* Colour: `sRGB(x)` is the IEC 61966-2-1 encoding (`12.92 x` up to `0.0031308`, otherwise
  `1.055 x^(1/2.4) - 0.055`), in binary64. Reported (i) before clamping, extended to negative `x` as
  `-sRGB(-x)`; (ii) after clamping `x` to `[0, 1]`; (iii) as rendered: the 8-bit code
  `round(255 sRGB(clamp(x)))`, counting the inputs whose code differs from the oracle's code and
  the largest code difference, and separately counting the inputs whose code differs from the
  code of A.

Reported per domain and per band: maximum, 99th and 50th percentile ULP error; maximum absolute
and relative error; counts of negative results, of zero results, of NaN and of infinite results;
and the monotonicity violations.

## Domains

**N, the normal physical domain**: every binary32 `q` with `+0 <= q <= 2^17 = 131072`, exhaustively
(1,207,959,553 values). Derivation: `pg_body`'s `q = k / max(s, 1e-4)`; the tests of the
generated crate (`crates/generated/tests/pigment.rs`) take `k` in `[0, 10]` and `s` from `1e-5`
to `10`, which gives `q` in `[0, 1e5]` (the floor `max(s, 1e-4)`); each channel of `pg_km` has
`k` between `pg_ks(0.995)` (about `1.2563e-5`) and `pg_ks(0.005)` (about `99.0025`), and `t` in
`[0, 1]` keeps `k` between them. `2^17` covers both with a margin. The ranges of `k` and `s` are
the tests' choice: koukan-art's own pigment table is not available to this experiment.

Bands reported inside N: `[0, 2^-20)`, `[2^-20, 1/64)`, `[1/64, 1)`, `[1, 16)`, `[16, 128)`,
`[128, 2^17]`.

**S, the small-input domain**: every binary32 `q` with `+0 <= q < 1/64` (a subset of N).

**V, the overflow and underflow region**: every binary32 `q` with `2^17 < q`, finite, exhaustively,
and `q = +inf`. Reported separately from N: where an intermediate overflows, where the result is
`0` or negative or NaN although `R(q) > 0`, and where `R(q)` is subnormal in binary32.

**X, out of the physical domain**: `q < 0` (including `-inf`, and every binary32 in `(-2, 0)` and
`[-2^17, -2]` by a sample of at least 10^6 values), NaN, and `-0`. Reported separately: the result
class (NaN, negative, other) against the required semantics.

End-to-end samples (fixed seeds, printed): `pg_body` with `k` uniform in `[0, 10]` and `s`
log-uniform in `[1e-5, 10]`, 10^6 pairs, plus the known input `k = 9.350367546081543`,
`s = 2.733606015681289e-05`; `pg_km` with the six channels uniform in `[0, 4]` (half of the
samples in `[0, 1]`) and `t` uniform in `[0, 1]`, 10^5 inputs, channel r.

## Acceptance criteria (per candidate)

| Id | Criterion | Domain |
|---|---|---|
| C1 | maximum ULP error `<= 4` | N |
| C2 | no negative result | N |
| C3 | no zero result (`RN(R(q))` is never zero on N) | N |
| C4 | no monotonicity violation: for every two consecutive binary32 `q1 < q2` in N, `y(q2) <= y(q1)` | N |
| C5 | maximum ULP error at most 1 above A's maximum ULP error | S |
| C6 | no NaN or infinite result | N |

A candidate meets the criteria if and only if C1 to C6 all hold. The result of each criterion is
reported, including the failures of A. The semantics of the stable functions above are tested
separately and reported with V and X.

## Negative controls

* B with the `+` of the denominator replaced by `-` (`1 / ((1 + q) - sqrt(q*q + 2*q))`) must fail C1.
* The measurement of A must reproduce `pg_body(9.350367546081543, 2.733606015681289e-05) = -0.0078125`.
* The oracle cross-check above must find no disagreement; a planted wrong oracle value (one ULP
  off at one input) must be reported as a disagreement.

## Also measured, not criteria

* GPU: B and C as WGSL on Mesa lavapipe (the only GPU target), on every 64th binary32 of N and the
  exceptional values: ULP error against the oracle and the count of results that differ from the
  Rust `f32` result. Not generalised to any other driver.
* CPU cost: the static operation count of each candidate.
* The bitwise differences of each candidate from A on N.

## Out of scope

A proven binary32 error bound (measurement only); any GPU other than lavapipe; any change of a
default, a manifest claim or a generated file.
