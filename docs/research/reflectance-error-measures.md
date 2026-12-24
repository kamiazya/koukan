# Results: which error measure should a requirement on the Kubelka–Munk reflectance use?

The pre-registration is
[`reflectance-error-measures-preregistration.md`](reflectance-error-measures-preregistration.md),
SHA-256 `9e5ee77131516ee2f624e76ea5e8f4c2c79cd42ec00338457467f0c0e3093279`, recorded at
2026-12-22T11:19:40Z, before the measuring code was written, and unchanged since. It was not committed at
that moment, so the git history cannot confirm the order. Forms (A, C, CF, D, O), ranges (Rkm, Rbody,
Rtype), paths and criteria are defined there. [Deviations](#deviations) are listed below.

Each statement is one of: **exhaustive** (every binary32 `q` of the range), **grid** or **sampled**
(nothing claimed beyond it), **argued** (not machine-checked), **proven** (a Lean theorem, about the
reals), **assumed**. No error bound is proven here, and nothing in the library changed.

## Conditions under which the numbers hold

* **CPU**: Intel Xeon 2.10 GHz (virtual, x86_64), Rust `f32` rounded to nearest, ties to even, with
  subnormals, no fused or reordered operations; rustc 1.97.0 (LLVM 22.1.6), edition 2021, `-O`, default
  target features. A measured maximum may be used as a guarantee only for these
  conditions, the stated form in the stated order, and the inputs that were swept exhaustively. Another
  compiler setting, rounding mode or processor needs a new measurement.
* **Lavapipe**: observations on samples, on one driver version. They guarantee nothing, not even for other
  inputs on that driver.
* **Other GPUs**: unknown. WGSL does not fix the direction of rounding, allows division an error of 2.5
  ULP (for a divisor in `[2^-126, 2^126]`), lets an implementation flush subnormals to zero and
  reassociate. (W3C Candidate Recommendation Draft of 28 November 2026, §§ 15.7.2, 15.7.4, 15.7.4.1, 15.7.5,
  as cited in takakazu's `Evidentc` sources and experiments; the specification itself was not re-read
  here.) In the reflectance step C, CF, D and E end in
  a division and A has none, so **the order of the forms on a
  GPU can differ from the one measured on the CPU**, and no number here supports an order there.

## Answer

On the CPU above, the measure changes the choice, in both directions.

| If the requirement is about the reflectance and | write it as | `pg_km`'s ratios, `q <= 99.0025`, at `w = 1` | the tests' `pg_body` range, `q <= 1e5` | every finite `q` | holds under |
|---|---|---|---|---|---|
| what an 8-bit sRGB display shows | absolute error `<= 1/(255 · 12.92) = 3.035e-4` | A, C, CF, D | C, CF, D | C, CF, D | the CPU; the display assumptions |
| a display with finer dark steps (PQ, 10 bit) | code difference on that display | A, C, CF, D | C, CF, D | C, CF, D | the CPU; the display assumptions |
| never negative | a sign condition, stated apart | A, C, CF, D | C, CF, D | C, CF, D | the CPU |
| never increasing in `q` | a monotonicity condition, stated apart | C, CF, D | C, CF, D | C, CF, D | the CPU |
| accuracy at the scale of 1 | absolute error `<= 2^-22` | C, CF, D | C, CF, D | C, CF, D | the CPU |
| later use that keeps ratios (large gains, logarithms) | 4 ULP | C, CF, D | C, CF, D | CF only | the CPU; CF above `2^125` fails on lavapipe |
| never zero | a sign condition, stated apart | A, C, CF, D | C, CF, D | CF only | the CPU; CF above `2^125` fails on lavapipe |

The entries are the forms with no violation in the exhaustive sweeps. For a GPU, only the way of writing the
requirement carries over, not the lists of forms.

`pg_km` multiplies the reflectance by `w`, the largest input component or 1 if that is smaller, and this
multiplies the absolute error by `w` as well. The table is about the reflectance itself (`w = 1`). The inputs
tried had `w = 1` (M1) and `w < 4` (M2). With A's largest absolute error in Rkm, 1.04e-5, the limit 3.035e-4 is
passed from about `w = 29`; larger `w` was not measured in this study.

1. **ULP errors and visibility are different things.** Up to `q = 99.0025` A is off by up to 22,240
   ULP and by at most 0.021 of an 8-bit code. From about `q = 2047` A's error can exceed half a
   code, from 4095 a whole one. In the other direction, C is wrong by 100 % (5.2e8 ULP) from `2^64` on, and no code
   changes.
2. **A is adequate for display in `pg_km` on the inputs tried (`w < 4`), not in `pg_body`** on the tests' range: up to 22 codes and a
   CIEDE2000 difference of 4.2 on greys, 16.1 on sampled colours.
3. **A display requirement does not need the switch to F.** C and CF give the same sRGB and PQ code for
   every finite `q` at gain 1. The overflow of C first shows in sRGB at a gain of `2^53`.
4. The switch matters only for a relative, ULP or "never zero" requirement at `q >= 2^64`. On
   lavapipe CF itself returns 0 above `2^125`.

## How far A reaches, by measure

Exhaustive, CPU. A satisfies the criterion for every binary32 `q` below the value.

| Criterion | First `q` where A violates it |
|---|---|
| never increasing | 5.96e-8 |
| 4 ULP | 0.41421598 |
| relative error `2^-21` | 0.73206323 |
| absolute error `2^-22` | 1.23607 |
| PQ value within half a code | 255.002 |
| PQ code within 1 | 440.93362 |
| sRGB value within half a code | 2047.0004 |
| `> 0` | 2047.3751 |
| sRGB code within 1; absolute error `3.035e-4` | 4095.0007 |
| `>= 0` | 5793.01 |
| CIEDE2000 at most 1 (greys) | 16383.003 |

With `s` at its floor `1e-4`, `q = 2047` is `k = 0.2047`. Whether koukan-art's pigments reach such
ratios is **unknown**: its table is not in this repository.

## Errors by range

Exhaustive in `q`, CPU, gain 1. sRGB and PQ values are unquantised code values; "codes" counts the
inputs whose code differs from that of the real value, with the largest difference in parentheses.

| Range | Form | ULP | relative | absolute | sRGB value | PQ value | CIEDE2000 (grey) | sRGB codes | PQ codes | negative | zero |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Rkm (1,120,272,713) | A | 22,240 | 1.70e-3 | 1.04e-5 | 0.0212 | 0.0895 | 0.0057 | 49,450 (1) | 181,488 (1) | 0 | 0 |
| | C, CF | 3 | 1.77e-7 | 1.34e-7 | < 0.001 | < 0.001 | < 0.001 | 743 (1) | 648 (1) | 0 | 0 |
| | O | 0 | 5.96e-8 | 2.98e-8 | < 0.001 | < 0.001 | < 0.001 | 288 (1) | 472 (1) | 0 | 0 |
| Rbody (1,203,982,337) | A | 1.9e9 | 1.56e3 | 7.82e-3 | 21.6 | 172 | 4.16 | 4,691,075 (22) | 62,432,599 (172) | 193,104 | 38,789,057 |
| | C, CF | 3 | 1.77e-7 | 1.34e-7 | < 0.001 | < 0.001 | < 0.001 | 750 (1) | 700 (1) | 0 | 0 |
| Rtype (2,139,095,040) | A | 2.7e9 | infinite | infinite | 255 | 594 | 100 | 7,370,983 (255) | 118,617,607 (669) | 540,762,615 | 430,652,341 |
| | C | 5.2e8 | 1 | 1.34e-7 | < 0.001 | < 0.001 | < 0.001 | 750 (1) | 701 (1) | 0 | 536,870,912 |
| | CF | 3 | 7.15e-7 | 1.34e-7 | < 0.001 | < 0.001 | < 0.001 | 750 (1) | 701 (1) | 0 | 0 |

* Even the correctly rounded O changes 288 codes in Rkm. "The same code for every input" is therefore not a
  usable requirement.
* A's negative results are not what is visible: the display clamps them to 0, and the real values there
  are below one code. The visible errors are the *positive* ones, such as `0.0078125` for a real
  `5.0e-6`. Clamping A at 0 would not remove them.
* Outside Rbody A can return 1 or more for a real value near `4e-8`, for example near `q = 1.26e7`:
  white instead of black.
* D equals CF in every verdict up to `2^127`, where it becomes 0. C becomes 0 earlier, at `2^64`.
* CF exceeds a relative `2^-21` for some `q` from 2.27e38, where the results are subnormal.

Tables per band, binade and gain: [`results/q.md`](../../research/reflectance-error-measures/results/q.md).

## From the inputs to the display

| Path | Coverage | A: sRGB codes off by 1 / by 2 or more (max) | A: max CIEDE2000; above 1 | C: codes off by 1 (max) | C: max absolute |
|---|---|---|---|---|---|
| M1, mix of sRGB codes | grid, 67,174,400 | 32,810 / 0 (1) | 0.0056; 0 | 136 (1) | 1.34e-7 |
| M2, mix of lit colours | sampled, 3 · 10^7 channels | 2,765 / 0 (1) | 0.0120; 0 | 35 (1) | 7.12e-7 |
| B1, `pg_body` | sampled, 3 · 10^7 channels | 663,516 / 189,712 (22) | 16.1; 53,249 of 10^7 colours | 28 (1) | 1.33e-7 |
| B2, two pigments mixed | sampled, 3 · 10^7 channels | 50,094 / 19,423 (17) | 13.0; 17,729 of 10^7 colours | 20 (1) | 1.57e-7 |
| X, any positive `k`, `s` | sampled, 10^7 | 16,248 / 15,135 (255) | 100; 12,004 (greys) | 3 (1) | 1.34e-7 |

* CF gives C's code on every path. In X, 1,587,914 results differ in bits and none in a code; quotients
  that overflow are among these inputs, and there A gives 247,109 NaN.
* In B2 the clamp of `pg_ks` hides A's error on a dark body unless the wrong value exceeds 0.005. Then
  mixing amplifies it: the largest absolute error grows from 7.8e-3 (B1) to 7.4e-2.
* The shares depend on the sampling distribution, which is not that of any picture.

Full table: [`results/paths.md`](../../research/reflectance-error-measures/results/paths.md).

## Gain

A code can differ between C and CF for two reasons.

* **Rounding.** From a gain of `2^13` (sRGB) or `2^5` (PQ), single inputs just above `q = 2^24` lie on
  a boundary between the two results, 1 ULP apart. The difference is one code, as for O.
* **Overflow of C.** At `q = 2^64` C is 0 and the real value about `2.7e-20`. This first changes a code at a
  gain of `2^53` in sRGB and `2^42` in PQ, by two codes from `2^54` and `2^44`.

Only `q` near a boundary was tried, which covers every possible difference by an argument given in
`measure.rs` (`gains`). Table:
[`results/gains.md`](../../research/reflectance-error-measures/results/gains.md).

## Lavapipe

Mesa 26.2.4, LLVM 20.1.2, llvmpipe. Samples only: observations, not guarantees.

* **C**: bit for bit equal to the CPU on all samples (8,380,465 `q` and 6,291,456 path results).
* **A** equals `(1 + q) - sqrt(q (q + 2))` on the CPU on every `q` tried, as the draft study of large `q`
  ([#35](https://github.com/kamiazya/koukan/pull/35)) found. Its errors are
  smaller but still visible: on 2^20 triples of B1 up to 13 codes and a CIEDE2000 of 7.4, against 22 codes
  and 16.0 on the CPU. No negative result appeared in the Rbody samples.
* **CF** returns 0 wherever the CPU returns a subnormal, that is for `q` above `2^125` (49,442 of the
  4,202,545 `q` of the prime step). So subnormal results are flushed here. #35 observed no
  flush with Mesa 25.2.8. WGSL permits both.

Tables: [`results/gpu.md`](../../research/reflectance-error-measures/results/gpu.md). Other GPUs: unknown.

## Predictions

| | Outcome |
|---|---|
| H1, A on Rkm | held (0.0212 of a code, predicted below 0.05). Not predicted: A also violates Mono there |
| H2, A on Rbody | held for the violations and the three intervals; the size was overestimated (22 codes, not 26: the sRGB slope falls above 0.0031) |
| H3, C and CF on Rkm and Rbody | held |
| H4, C needs no switch for the display | held |
| H5, first gain with a different code is `2^53` | **refuted as written**: `2^13`, by rounding at a boundary. `2^53` is where the overflow first shows |
| H6, CF violates Rel in `[2^125, max]` | held, from 2.27e38 |
| H7, paths | held on the inputs tried |
| H8, same verdicts on lavapipe | **partly refuted**: CF violates U and Pos above `2^125`, and A shows no negative result in the Rbody samples. The display verdicts of the paths are the same |

"The measure changes the choice" was to be refuted if U and S1 selected the same forms on every range. On
Rkm U selects {C, CF, D} and S1 {A, C, CF, D}; on Rtype U selects {CF} and S1 {C, CF, D}. It stands.

## What rests on what

* **Measured** (under the conditions stated at the top; finite sets as marked): all numbers above.
* **Proven over the reals** (`lean/km-real`): A's and C's formulas are equal, `0 < R <= 1`, and `R` is
  strictly decreasing, which the exact reference codes use. The proofs say nothing about binary32.
* **Argued**: an absolute error of at most 3.035e-4 changes an ideal sRGB code by at most 1, because the
  slope of the encoding is at most 12.92. An absolute bound is therefore enough for that display, and
  is the easiest of these requirements to prove. It is sufficient, not necessary.
* **Assumed**: the display path (no tone mapping, dither or blending, white at 1, an ideal encoder),
  the constants of the standards, which were not re-read, and CIEDE2000 = 1 as a visible difference.
  Near black that last convention is weak. Another path can move the limits in the tables: with a gain of 256
  A is off by up to 251 codes on Rbody.

## Controls

All passed ([`results/controls.md`](../../research/reflectance-error-measures/results/controls.md)).

* A gives `-0.0078125` on the known input.
* The wrong form W is rejected by S1 (102,070,845 inputs, up to 9 codes) and E1 (61,949,671) on Rkm.
* One planted value is found, and only that one. A table shifted by one code changes 1,120,272,612 of
  1,120,272,713 codes of O, against 288 with the right table.
* CIEDE2000 matches 7 published pairs within 4.2e-5.
* The paths written for this study equal the generated functions bit for bit on every input. `measure.rs`
  now stops on a difference; when the results were recorded it only wrote the counts, which were all 0
  (`results/paths.md`).
* Decimal check from the original cancelling expression: 21,751 `q` and 132,193 path results, 0
  disagreements, largest relative difference 5.4e-16. A changed line is reported.

## Deviations

1. **Second `q` sample on lavapipe.** Every 512th bit pattern ends in nine zero bits, which makes A's
   arithmetic more exact than usual: that sample showed at most 1 code of error on Rbody. After seeing this, a
   step of 509 (a prime) was added; it shows 6 codes. Both are reported.
2. The decimal check uses `60 + 2 log10(q)` digits, not 60: the original expression needs them at large
   `q`.
3. CIEDE2000 is computed on greys where the input is a single channel (sweeps, M1, X). The registration did
   not say so.
4. Maxima of unquantised values below 0.001 are reported only as "< 0.001".
5. "Undecided" ULP references are not counted where the result is subnormal.
6. Rkm ends at the binary32 nearest to 99.0025, which is slightly above it.
7. The gains for H5 were scanned from `2^0` to `2^66`; the registration did not fix a range. D was also run on
   lavapipe.
8. In the `q` sweeps the unquantised PQ value is taken after clamping to [0, 1], the PQ code before it.
   This matters only where A exceeds 1, outside Rbody (594 against 669 above).
9. rustc 1.97.0 was used, not the 1.97.1 the crate asks for. The GPU test was built with
   `--ignore-rust-version`.

## Exploration added after the registration

**Not part of the registered comparison.** After the main sweeps had started, another ordering of C's
sum was suggested, E = `1 / (1 + (q + sqrt(q (q + 2))))`, with a reported maximum of 2.23 ULP on
`[0, 2^17]`. It was measured beside C on every binary32 `q` there, with the same reference.

| Form | max error in units of the binary32 spacing | ULP distance 0 / 1 / 2 / 3 | max absolute | increases | sRGB codes (O on Rbody: 293) |
|---|---|---|---|---|---|
| C | 2.9497 at 31.153105 | 943,081,761 / 250,290,186 / 14,579,517 / 8,089 | 1.34e-7 | 0 | 750 (1) |
| E | 2.2305 at 127.12889 | 963,464,409 / 243,979,471 / 515,673 / 0 | 8.94e-8 | 0 | 515 (1) |

The reported number is reproduced, in that unit; as a distance between binary32 values, the unit of
criterion U, the maxima are 3 and 2. E has the same operations as C and the same radicand, so it
also loses the value from `2^64` (argued, not measured). Every criterion gives C and E the same verdict on this
range, so by the criteria of this study E is no reason to change a form.

Both maxima hold for the CPU conditions above only. E was **not run on any GPU**, so 2.23 ULP is no
guarantee there and no reason to rank E before C there. Also not measured: E above `2^17`, E in the paths.

## Reproducing

```sh
bash research/reflectance-error-measures/run.sh OUT         # CPU
VK_DRIVER_FILES=<lavapipe ICD> bash research/reflectance-error-measures/run.sh OUT --gpu
```

It needs `rustc` and `python3` (standard library only); `--gpu` also needs the crates of
`crates/generated/Cargo.lock` in the cargo cache, rustc 1.97.1 and a Vulkan driver. The long phases use two
threads.
