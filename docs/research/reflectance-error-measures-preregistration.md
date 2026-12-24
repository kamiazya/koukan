# Pre-registration: which error measure should a requirement on the Kubelka–Munk reflectance use?

Written before any measurement of this study was run and before its measuring code was written. The
SHA-256 of this file at that moment is recorded in the results document
([`reflectance-error-measures.md`](reflectance-error-measures.md)); every later departure is listed
there as a deviation. Limit: this file and the results are handed over together, uncommitted, so the
git history cannot show the order. The hash only shows that the file was not changed after the hash
was recorded.

Nothing in the generated files, the default functions, the public API, the dependencies or the CI
changes.

## Questions

Let `q = k / max(s, 1e-4)` and `R(q) = 1 + q - sqrt(q^2 + 2 q)`.

1. Does a large error in ULP reach the displayed colour?
2. Over which inputs does the current default give negative values or large absolute errors?
3. Does a requirement about the display need the switch to a second form at large `q`?
4. So: does the choice of the error measure change the choice of the form?

## What was known beforehand

These numbers were read before writing this file; the predictions use them.

* `README.md` (Measurements): the absolute error of the default form is at most 2.55e-6 for `q` in
  [1, 16), 1.04e-5 in [16, 99), 7.82e-3 in [99, 1e5].
* The study of large `q` (Draft pull request #35, not merged): over every binary32 `q >= 0`, C is
  within 3 ULP below `2^64` and 0 from there on; CF at `2^24` is within 3 ULP everywhere; the
  default form fails on `[2^-100, 2^17]`. A quotient `q` that overflows is lost by every form. On
  lavapipe the default form is evaluated as `(1 + q) - sqrt(q (q + 2))`.

This study does not repeat the choice of the threshold, the exact ULP oracle, or any proof.

## Forms

Binary32, one rounding per operation, in the order written.

| Id | Reflectance of `q` | Source |
|---|---|---|
| A | `(1 + q) - sqrt(q q + 2 q)` | generated `pg_body(q, 1)`, `pg_km_*` (default) |
| C | `1 / ((1 + q) + sqrt(q (q + 2)))` | generated `pg_body_stable(q, 1)`, `pg_km_stable_*` |
| CF | C if `q < 2^24`, else `r / ((1 + r) + sqrt(1 + u))`, `r = 1/q`, `u = 2/q` | written for this study from the definition in #35 |
| D | `1 / ((1 + q) + sqrt(q) sqrt(q + 2))` | as CF |
| O | the real `R(q)` rounded to binary32 | baseline: what any binary32 result loses |

## Input ranges

Kept apart, never pooled.

| Id | Range | Where it comes from |
|---|---|---|
| Rkm | `q` in [0, 99.0025] | **documented**: `pg_ks` clamps a reflectance to [0.005, 0.995], so for `t` in [0, 1] the ratio in `pg_km` is at most `0.995^2 / 0.01 = 99.0025` |
| Rbody | `q` in [0, 1e5] | **chosen by this repository's tests**: `k` in [0, 10], `s` in [1e-5, 10], with the floor `1e-4` |
| Rtype | every finite binary32 `q >= 0` | **allowed by the type** |

From the original source only this is known: `pg_body` takes one `k` and one `s` per channel, its
comment calls some pigments strongly and others weakly scattering, and `s` is floored at `1e-4`. The
pigment table is not in this repository, so the `q` that real pigments reach is **unknown**, and
Rbody is not claimed to be it.

`q` sweeps are exhaustive over the binary32 values. A share of a sweep counts bit patterns; it is
not a frequency in images. Bands reported: [0, 1), [1, 99.0025], (99.0025, 1e5], (1e5, 2^24),
[2^24, 2^64), [2^64, max], and each binade.

Paths:

| Id | Path | Inputs | Coverage |
|---|---|---|---|
| Q | `q` → reflectance → display | Rtype | exhaustive in `q` |
| M1 | mix → reflectance → display, one channel | `a`, `b` the binary32 linear values of the 256 sRGB codes each, `t = i/1024`, `i = 0..1024` (67,174,400; `w = 1`) | exhaustive on this grid; `t` between grid points not covered |
| M2 | the same, three channels, lit colours | 10^7 random, channels uniform in [0, 4), `t` uniform in [0, 1) | sample |
| B1 | `(k, s)` → reflectance → display, three channels | 10^7 random triples, `k` uniform in [0, 10), `s` log-uniform in [1e-5, 10) | sample |
| B2 | two pigments as B1 → `pg_body` → `pg_km` → display | 10^7 random, `t` uniform in [0, 1) | sample |
| X | `(k, s)` over the type | 10^7 random pairs of positive finite bit patterns | sample |

## From reflectance to display: assumptions

What koukan-art does after the reflectance (light, exposure, tone mapping, dither, blending, the
format of the target) is not in this repository. The study assumes the shortest path, and each item
is an **assumption**:

* Reflectances are linear RGB with the BT.709 primaries and the D65 white point (the repository says
  "linear RGB"; its `oklab` takes linear sRGB). White light of intensity 1; no tone mapping.
* **sRGB, 8 bit** (primary): clamp to [0, 1]; the encoding of IEC 61966-2-1, `12.92 x` for
  `x <= 0.0031308`, else `1.055 x^(1/2.4) - 0.055`; code = round to nearest of `255 v`.
* **PQ, 10 bit** (secondary, a display with finer dark steps): SMPTE ST 2084 inverse EOTF with
  reflectance 1 at 203 cd/m2 (the reference white of ITU-R BT.2408), full range, code = round to
  nearest of `1023 v`.
* The encoding itself is ideal (evaluated without binary32 error), so that a difference is due to
  the reflectance alone. A real shader or display adds errors of its own.
* **Gain**: `x` is multiplied by `g` in {1, 4, 16, 256} before the encoding, for exposure. 1 is
  primary.
* **Colour difference**: CIEDE2000 (`kL = kC = kH = 1`) between the unquantised colours clamped to
  [0, 1], through the linear sRGB to XYZ matrix and CIELAB with the D65 white. A difference of 1 is
  taken as the size of a just noticeable one. That is a convention for surface colours side by side,
  not a property of a rendered image, and it is weakly supported near black.

The constants of these standards are written from memory of the standards, which could not be re-read
for this study. The CIEDE2000 code is checked on published test pairs (controls).

## Reference values

* The code of the real `R(q)`: `R` is strictly decreasing (`refl_strictAntiOn`, proven over the
  reals in `lean/km-real`), so code `>= n` iff `q <= (1 - L)^2 / (2 L)` for the threshold
  `L = decode((n - 1/2) / N) / g`. `oracle.py` computes the thresholds with 80-digit decimals and
  rounds them to the neighbouring binary32 on the right side, so the reference code is exact for
  every binary32 `q`, up to the decimal precision. In the same way the code of a binary32 result is a
  comparison with the smallest binary32 `>= L`.
* Absolute, relative and ULP errors, and unquantised code values: binary64, `R = 1 / ((1 + q) +
  sqrt(q (q + 2)))` (no cancellation). For ULP, the reference is this value rounded to binary32;
  where it lies within a relative `2^-44` of a midpoint it is counted as undecided (at most 1 ULP).
* Paths: the same formulas in binary64 from the exact binary32 inputs, with the decimal literals
  0.005, 0.995, 1e-4. Inputs within `1e-9` of a code boundary are counted as undecided.
* Independent check: `oracle.py` recomputes a selection (at least 10^4 per path, and each input that
  gives a maximum) with 60-digit decimals from the *original* cancelling expression. One disagreement
  in a code, or a relative difference above 1e-12, stops the study.

## Measures and criteria

A form satisfies a criterion on a range when no input of it violates the criterion.

| Id | Criterion | Reason for the limit |
|---|---|---|
| U | at most 4 ULP | the existing criterion of this repository's test |
| Rel | relative error at most `2^-21` | the largest relative size of 4 ULP |
| Abs | absolute error at most `2^-22` | 4 ULP just below 1 |
| AbsD | absolute error at most `1/(255 · 12.92) = 3.035e-4` | the smallest linear step of 8-bit sRGB |
| S1 | sRGB code differs by at most 1 | visible only as one step |
| Shalf | unquantised sRGB code value differs by at most 0.5 | no more than the quantisation itself |
| P1, Phalf | the same for PQ | |
| E1 | CIEDE2000 at most 1 | the convention above |
| Pos | result `> 0`; NonNeg: result `>= 0` | later steps such as a logarithm or a power |
| Mono | never increasing between consecutive binary32 `q` | no banding from arithmetic |

"The same code for every input" is **not** a criterion: a result one rounding away from the real
value can fall on the other side of a boundary. The number of differing codes is reported beside
that of O.

An argument fixed here: the slope of the sRGB encoding is at most 12.92 (its power part has slope
at most 12.71 from the breakpoint on), so AbsD implies `|Δ(255 v)| <= 1` and hence S1. This links an
absolute-error bound, which can be proven, to the display.

## Predictions

* H1 (Rkm): A violates U, Rel and Abs, and satisfies AbsD, S1, Shalf, P1, Phalf, E1, NonNeg and Pos.
  Its largest unquantised sRGB difference is below 0.05 code.
* H2 (Rbody): A violates AbsD, S1, Shalf, E1 and NonNeg, by up to about 26 codes. The first `q` with
  a difference above half a code lies in [1024, 2048); the first with two codes in [2048, 4096); the
  first negative result in [1024, 8192).
* H3: C and CF satisfy every criterion on Rkm and Rbody, and are bitwise equal there.
* H4 (Rtype, gain 1): C satisfies Abs, AbsD, S1, Shalf, P1, Phalf, E1 and NonNeg everywhere, and
  violates U, Rel and Pos only from `2^64`. No code, sRGB or PQ, differs between C and CF. So a
  display requirement does not need the switch; a relative or ULP requirement on Rtype, or `> 0`,
  does.
* H5: the smallest power of two as gain at which C and CF differ by a code in 8-bit sRGB is `2^53`.
* H6: CF violates Rel in `[2^125, max]`, where results are subnormal (#35 lists 7.15e-7), and
  satisfies U there.
* H7 (paths): M1 and M2: A within one code, Shalf satisfied for `w = 1`. B1: A off by many codes. B2:
  the clamp in `pg_ks` removes the errors of dark bodies below 0.005 except where the wrong value
  exceeds 0.005, so A still violates S1. X: C and CF give equal codes, overflowing quotients
  included.
* H8 (lavapipe): the verdicts of A, C and CF per criterion are those of the CPU, although A's bits
  differ.

Refutation: one input that violates a "satisfies" statement, or a complete exhaustive sweep without a
violation where "violates" is stated. For the samples, finding no violation refutes "violates" for
that sample only. The answer "the measure changes the choice" is refuted if the same set of forms
satisfies U and S1 on each of Rkm, Rbody and Rtype.

## Controls

1. Known failure: A at `k = 9.350367546081543`, `s = 2.733606015681289e-05` must give `-0.0078125`.
2. A wrong form must fail in Rkm: W = `1 / ((1 + q) + sqrt(q (q + 1)))` must violate S1 and E1.
3. One planted value: O with one result in Rkm raised by `2 / (255 · 12.92)` must be reported as
   exactly one input with a difference above half a code, against none for O unchanged.
4. A broken reference: the threshold table shifted by one code must give differences for O nearly
   everywhere; a changed line in the selection for `oracle.py` must be reported.
5. CIEDE2000 on published test pairs to 1e-4.
6. The mixing written for CF and D, with A's reflectance, must equal the generated `pg_km_*` on every
   input of M1 and M2, and with C's the `pg_km_stable_*`.

## CPU and GPU

CPU: Rust `f32`, x86_64. GPU: Mesa lavapipe if it runs here, with the generated WESL for A and C; the
reflectance is read back and the ideal encoding applied on the CPU. Inputs: every 512th bit pattern
of Rtype and the first 2^20 inputs each of M2 and B1. If it does not run, that is reported. Nothing
is extended to other GPUs.
