# Numerically stable Kubelka–Munk reflectance: results

Research for the reflectance step of `pg_body` and `pg_km`. Definitions, domains and criteria are
fixed in `docs/research/km-stability-preregistration.md` (SHA-256
`2d72c886fc5fdd4fc0e64ce7ec64b51fef65df05809eea7623980cf5499a8b29`, unchanged since before the
first measurement). Nothing in `crates/generated/src`, the manifests, the vectors, `cost.json` or
any default changes; the candidates live in test code only.

## Summary

* **Defect.** The current `f32` expression `(1 + q) - sqrt(q*q + 2*q)` (candidate A) returns
  negative reflectances, zeros and values that increase with `q`, although the real `R(q)` is in
  `(0, 1]` and strictly decreasing. Over every `f32` `q` in `[0, 2^17]`: 230,347 negative results,
  42,690,555 zeros, 20,237,709 increases, up to 1.9e9 ULP and 0.0156 absolute.
  `pg_body(9.350367546081543, 2.733606015681289e-05)` is `-0.0078125`; the correctly rounded value
  is `5.347326e-06`. This is a numerical defect of the formula as written, not of the port: the CPU
  reading of the hand copy of the original returns the same `-0.0078125` (tested).
* **Candidates.** B `1/((1+q) + sqrt(q*q + 2*q))`, C `1/((1+q) + sqrt(q*(q+2)))` and D
  `1/((1+q) + sqrt(q)*sqrt(q+2))` meet every pre-registered criterion (at most 3 ULP on the
  whole domain, no negative, zero, NaN or non-monotone result, no loss below `q = 1/64`). E (A
  below `1/64`, B above) fails C4, because it keeps A's 131,072 increases below `1/64`.
* **Real numbers.** The identity, the nonzero denominator, `0 < R ≤ 1` and strict decrease are
  written as Lean/mathlib theorems in `lean/research/km-real`, **not built** (see below).
* **Compatibility.** The 45 generated files are byte-identical to `main`. The candidates differ
  from A bitwise on 34.6% of the domain and change the 8-bit sRGB code of 4.7 million of its
  1.2 billion inputs, so they are not a compatible replacement: a separate function, or a
  deliberate default change with its own approval.
* **Recommendation.** C, guarded (`refl_c_stable`), as the candidate for a future default. It is as
  accurate as B on the CPU, uses the same number of operations as A, and on Mesa lavapipe its WGSL
  equals the Rust `f32` result on all 18,874,369 sampled inputs, where B differs on 65,561.
  D is the only candidate correct above `q ≈ 2^64`, at the cost of a second square root; that
  region is far outside the physical domain.

## Provenance and the original

`crates/generated/tests/pigment_original.wgsl` is a hand copy of `pg_body`, `pg_ks` and `pg_km`
of koukan-art `shaders/pigment.wgsl` (commit `7f08981e`, git blob
`9b0534832b7e92f18e8a851b2ee6b4fd1e00fb33`), function bodies verbatim. Its `pg_body` is
`1.0 + q - sqrt(q * q + 2.0 * q)` with `q = p.k / max(p.s, vec3(1e-4))`, the same formula as the
Lean model (`KoukanEvident.Pigment.reflR`, `bodyR`) and the generated code, and the README records
the generated `pg_body` as bit-identical to the CPU reading of that copy on 13,447,171 inputs.

* **Tested here:** the CPU reading of the copy (`tests/common/pigment_reading.rs`) returns
  `-0.0078125` at the known input (`tests/km_stable.rs`, `counterexample`).
* **Not verified:** koukan-art itself. Its repository was not available to this experiment, so
  neither the copy against the current koukan-art sources nor the defect in a koukan-art build or
  rendering has been checked. Whether koukan-art's callers ever reach `q` above about 16 (the
  pigment table and its `k`, `s`) is also unknown; the domain here is the tests' choice.

## (a) Equality over the real numbers

`lean/research/km-real/KmReal.lean`, an independent Lake package (mathlib `v4.36.0`, the
toolchain and mathlib revision of `lean/energy`), not imported by the main package:

| Theorem | Statement (`q ≥ 0` unless stated) |
|---|---|
| `one_le_den`, `den_pos` | `1 ≤ (1 + q) + √(q q + 2 q)`, so the denominator is positive |
| `refl_eq_reflB` | `(1 + q) - √(q q + 2 q) = 1 / ((1 + q) + √(q q + 2 q))` |
| `reflC_eq_reflB` | the same with `√(q (q + 2))` (every `q`) |
| `reflD_eq_reflB` | the same with `√q √(q + 2)` |
| `refl_pos`, `refl_le_one` | `0 < R(q) ≤ 1` |
| `refl_le_inv` | `R(q) ≤ 1 / (1 + q)` (the reason `+inf` maps to `0`) |
| `refl_strictAntiOn`, `refl_antitoneOn` | `R` is strictly decreasing on `[0, ∞)` |

Status: **written, not built.** mathlib was not built or downloaded for this experiment, so the
file has not been checked by Lean at all; it may need fixes when CI builds it. Lemma names were
kept to ones `lean/energy` already uses at this revision (`Real.sq_sqrt`, `Real.sqrt_lt_sqrt`,
`Real.sqrt_nonneg`) plus long-standing ones (`Real.sqrt_mul`, `eq_div_iff`, `div_pos`,
`mul_le_mul_of_nonneg_left`, `mul_lt_mul_of_pos_left`, `div_one`). CI does not build it: that
needs a `check.sh` step like `energy` (`lake exe cache get && lake build && lake env lean
Axioms.lean`, failing on any axiom but `propext`, `Classical.choice`, `Quot.sound`) and a job or
step in `.github/workflows/ci.yml` with its own mathlib cache key. Neither is changed here.

Not proven: anything about `f32`. The rounding error of the candidates is measured only.

## (b) Finite precision (measured)

Environment: x86_64 Linux, Python 3.13.18, numpy 2.5.3 (`float32` ufuncs: one rounding per
operation, correctly rounded `sqrt`, no FMA); Rust 1.97.1 for the cross-check; Mesa 25.2.8
lavapipe (llvmpipe, LLVM 20.1.2), wgpu 30.0.2, for the GPU. The numpy candidates equal the Rust
ones bit for bit on the 2,000 inputs of `tests/km-stable-vectors.txt` (tested), and A equals the
generated `pg_body(q, 1)` on them.

Oracle: the correctly rounded `RN(R(q))`, decided exactly (binary64 approximation, and
`fractions.Fraction` comparisons for the 1,122 inputs of N and 4,196 of V that fell within
`2^-44` of a midpoint). Independent check: on 20,000 random `q` from N, the original form in
`decimal` at `100 + 2 log10 q` digits rounds to the same `f32` on all 20,000; a planted value one
ULP off was detected. Negative control: B with the denominator's `+` flipped (NC) fails C1, C2, C4,
C5 and C6.

Error measure: `|ord(y) - ord(RN(R(q)))|` in `f32` steps. The criteria are checked over every
`f32` `q` in `[0, 2^17]` (1,207,959,553 values).

### Criteria (domain N, exhaustive)

| Candidate | C1 max ULP ≤ 4 | C2 no negative | C3 no zero | C4 monotone | C5 S: max ≤ A's + 1 | C6 no NaN/inf | all |
|---|---|---|---|---|---|---|---|
| A | FAIL (1,924,465,896) | FAIL (230,347) | FAIL (42,690,555) | FAIL (20,237,709) | pass (2 vs 2) | pass | FAIL |
| B | pass (3) | pass | pass | pass | pass (2 vs 2) | pass | **pass** |
| C | pass (3) | pass | pass | pass | pass (2 vs 2) | pass | **pass** |
| D | pass (3) | pass | pass | pass | pass (2 vs 2) | pass | **pass** |
| E | pass (3) | pass | pass | FAIL (131,072) | pass (2 vs 2) | pass | FAIL |
| NC | FAIL (2,109,012,435) | FAIL (230,347) | pass | FAIL (31,915,057) | FAIL (4,335,002) | FAIL (42,690,555) | FAIL |

### Maximum ULP error by band of q (N)

| band | values | A | B | C | D | E | NC |
|---|---|---|---|---|---|---|---|
| [0, 2^-20) | 897,581,056 | 2 | 2 | 2 | 2 | 2 | 34,747 |
| [2^-20, 1/64) | 117,440,512 | 2 | 2 | 2 | 2 | 2 | 4,335,002 |
| [1/64, 1) | 50,331,648 | 6 | 2 | 2 | 3 | 2 | 31,828,301 |
| [1, 16) | 33,554,432 | 1,367 | 3 | 3 | 3 | 3 | 85,376,205 |
| [16, 128) | 25,165,824 | 88,380 | 3 | 3 | 3 | 3 | 134,446,997 |
| [128, 2^17] | 83,886,081 | 1,924,465,896 | 2 | 2 | 3 | 2 | 2,109,012,435 |

### 50th / 99th percentile ULP error by band (N)

| band | A | B | C | D | E |
|---|---|---|---|---|---|
| [0, 2^-20) | 0 / 1 | 0 / 1 | 0 / 1 | 0 / 1 | 0 / 1 |
| [2^-20, 1/64) | 1 / 1 | 1 / 2 | 1 / 2 | 1 / 2 | 1 / 1 |
| [1/64, 1) | 1 / 4 | 0 / 1 | 0 / 1 | 0 / 1 | 0 / 1 |
| [1, 16) | 13 / 518 | 0 / 2 | 0 / 2 | 0 / 2 | 0 / 2 |
| [16, 128) | 950 / [2^13, 2^14) | 0 / 1 | 0 / 1 | 0 / 2 | 0 / 1 |
| [128, 2^17] | [2^29, 2^30) / [2^29, 2^30) | 0 / 1 | 0 / 1 | 0 / 2 | 0 / 1 |

The small-input domain S (`q < 1/64`) is where A is good: max 2 ULP. B, C and D are also at most 2
there (C5 holds with no loss of maximum), but their 99th percentile in `[2^-20, 1/64)` is 2 where
A's is 1. A is not monotone there either (131,072 increases), which is why E fails C4.

### Totals and colour over N

| Candidate | max abs error | max rel error | negative | zero | NaN/inf | increases | bitwise ≠ A |
|---|---|---|---|---|---|---|---|
| A | 0.0156 | 4.1e+03 | 230,347 | 42,690,555 | 0 | 20,237,709 | — |
| B | 1.34e-07 | 1.66e-07 | 0 | 0 | 0 | 0 | 417,792,552 (34.6%) |
| C | 1.34e-07 | 1.77e-07 | 0 | 0 | 0 | 0 | 417,541,326 (34.6%) |
| D | 1.35e-07 | 2.0e-07 | 0 | 0 | 0 | 0 | 417,630,584 (34.6%) |
| E | 1.02e-07 | 1.66e-07 | 0 | 0 | 0 | 131,072 | 177,339,657 (14.7%) |

sRGB (IEC 61966-2-1, binary64) of the result against that of the real `R(q)`; the 8-bit code is
`floor(255 sRGB + 0.5)` after clamping to `[0, 1]`:

| Candidate | max sRGB diff, before clamp | after clamp | 8-bit code ≠ oracle's | max code diff | 8-bit code ≠ A's |
|---|---|---|---|---|---|
| A | 0.131 | 0.131 | 4,729,550 | 34 | — |
| B | 6.13e-08 | 6.13e-08 | 758 | 1 | 4,730,076 |
| C | 6.23e-08 | 6.23e-08 | 750 | 1 | 4,730,092 |
| D | 6.37e-08 | 6.37e-08 | 776 | 1 | 4,730,122 |
| E | 5.19e-08 | 5.19e-08 | 724 | 1 | 4,729,090 |

The code differences of B, C and D from the oracle (at most 1) are inputs whose real sRGB value
lies within a rounding error of a code boundary.

### End to end

`pg_body`, 1,000,001 inputs (`k` uniform in `[0, 10]`, `s` log-uniform in `[1e-5, 10]`, seed 17,
and the known input); the oracle is `RN(R(q))` at the `f32` `q` that the shared code computes:

| Candidate | max ULP | p50 / p99 | max abs | negative | zero | sRGB diff before / after clamp | code ≠ oracle's (max) | code ≠ A's |
|---|---|---|---|---|---|---|---|---|
| A | 1,924,461,852 | [2^15, 2^16) / [2^29, 2^30) | 7.82e-03 | 1,741 | 324,530 | 0.0848 / 0.0847 | 28,376 (22) | — |
| B | 3 | 0 / 1 | 1.24e-07 | 0 | 0 | 5.63e-08 / 5.63e-08 | 1 (1) | 28,377 |
| C | 3 | 0 / 1 | 1.24e-07 | 0 | 0 | 5.63e-08 / 5.63e-08 | 1 (1) | 28,377 |
| D | 3 | 0 / 2 | 1.24e-07 | 0 | 0 | 5.63e-08 / 5.63e-08 | 1 (1) | 28,377 |
| E | 3 | 0 / 1 | 9.49e-08 | 0 | 0 | 4.84e-08 / 4.84e-08 | 1 (1) | 28,377 |

With `s` log-uniform, one sixth of the samples have `s` below the floor `1e-4` (`q` up to `1e5`)
and many more have `q` in the thousands, where A breaks down; these shares are properties of this
sampling, not of real pigments. Rendered, A is off by up to 22 of 255 in 8-bit sRGB.

`pg_km` channel r, 100,000 inputs (channels uniform in `[0, 4]`, half in `[0, 1]`; `t` in
`[0, 1]`); the oracle is `RN(R(k) w)`:

| Candidate | max ULP | p50 / p99 | max abs | sRGB diff before / after clamp | code ≠ oracle's | code ≠ A's |
|---|---|---|---|---|---|---|
| A | 16,987 | 1 / 737 | 2.89e-05 | 1.25e-04 / 1.25e-04 | 12 | — |
| B | 3 | 0 / 2 | 6.01e-07 | 1.21e-07 / 6.53e-08 | 0 | 12 |
| C | 3 | 0 / 2 | 6.01e-07 | 1.21e-07 / 6.53e-08 | 0 | 12 |
| D | 3 | 0 / 2 | 5.93e-07 | 1.21e-07 / 7.0e-08 | 0 | 12 |
| E | 3 | 0 / 1 | 4.80e-07 | 1.08e-07 / 6.53e-08 | 0 | 12 |

In `pg_km`, `k` stays below about 99; in this sample A has no negative result and its 8-bit code
is at most 1 off.

### Overflow and underflow (region V, `q > 2^17`, exhaustive), reported apart from N

Each cell: results equal to 0 / negative / NaN or infinite / max ULP of the finite results.

| band | values | R(q) subnormal | A | B | C | D |
|---|---|---|---|---|---|---|
| (2^17, 2^64) | 394,264,575 | 0 | 387,961,786 / 3,661,356 / 0 / 1.9e9 | 0 / 0 / 0 / 2 | 0 / 0 / 0 / 2 | 0 / 0 / 0 / 3 |
| [2^64, 2^126) | 520,093,696 | 8,388,607 | 0 / all / all (−inf) / — | all 0 | all 0 | 0 / 0 / 0 / 2 |
| [2^126, max] | 16,777,216 | all | 0 / all / all (−inf) / — | all 0 | all 0 | 8,388,608 / 0 / 0 / 2 |

From `q ≥ 2^64` the square `q*q` overflows: A returns `-inf`, B and C return `0` (the true value is
below `2^-64`; the stable semantics accept `0` only at `q = +inf`, so this is an out-of-domain
underflow to zero, not a NaN or a sign error). D is within 2 ULP on `[2^64, 2^126)` and, in a
supplementary run of the same script's functions over `[2^126, 2^127)` (8,388,608 values, not in
`results/`), within 1 ULP; for every `q ≥ 2^127` it returns `0`, because
`(1 + q) + sqrt(q) sqrt(q + 2)` overflows. The maximum of 2,097,152 ULP in the table's last row is
those zeros. At `q = +inf` A is NaN and B, C, D are `+0`.

### Out of the physical domain (region X)

Counts of NaN / negative / exactly 1 / other:

| inputs | n | A | B | C | D | Bs, Cs, Ds (guarded) |
|---|---|---|---|---|---|---|
| (-2, 0), sample | 1,048,576 | all NaN | all NaN | all NaN | all NaN | all NaN |
| [-2^17, -2], sample | 1,048,576 | all negative | 713,418 negative, 335,158 other (≥ 0) | 707,497 / 341,079 | all NaN | all NaN |
| -2, -2^17, -max, -inf | 4 | 2 NaN, 2 negative | 2 NaN, 1 negative, 1 other | 1, 1, 2 | 4 NaN | 4 NaN |
| NaN payloads | 5 | NaN | NaN | NaN | NaN | NaN |
| -0 | 1 | 1 | 1 | 1 | 1 | 1 |

Unguarded B and C are not NaN for `q ≤ -2` (`-1` at `q = -2`). The guard `if q < 0 { sqrt(q) }`
gives the required semantics in Rust (tested in `tests/km_stable.rs`, `stable_semantics`, on the
listed values). As we read the WGSL specification, `sqrt` of a negative number and NaN propagation
are not guaranteed there, so the guard's NaN is a Rust property only; the guard was not run on
the GPU.

### GPU (Mesa lavapipe only)

B and C as WGSL (`tests/km_stable_gpu.rs`, naga-validated) on every 64th `f32` of N
(18,874,369 values):

| Kernel | max ULP | p99 | negative / zero / NaN | increases between adjacent samples | ≠ Rust `f32` |
|---|---|---|---|---|---|
| B | 2 | 2 | 0 / 0 / 0 | 0 | 65,561 |
| C | 2 | 2 | 0 / 0 / 0 | 0 | 0 |

On the 11 exceptional inputs (`-0`, `±inf`, NaN, the smallest subnormal, `2^64`, `2^126`, the
largest finite value, `-1`, `-2`, `-3`) both kernels equal the Rust results. The B differences match
the rewrite of `q*q + 2*q` into `q*(q + 2)` already observed on lavapipe for the current
expression (GAPS.md 33), which is exactly C's radicand; this is an inference from the counts, not
an inspection of the compiled shader. Measured on this one driver only; nothing is claimed for
other drivers.

### Cost

Static operation count per call: A 6 (2 add, 2 mul, 1 sqrt, 1 sub); B 7 (3 add, 2 mul, 1 sqrt,
1 div); C 6 (3 add, 1 mul, 1 sqrt, 1 div); D 7 (3 add, 1 mul, 2 sqrt, 1 div); E a comparison and
a selection plus A or B; the guard adds a comparison and a selection. Not timed.

## (c) Generated-code compatibility

* `git diff 8578ba7` over tracked files: empty. The 45 generated files (`src/*.rs`, `src/*.wesl`,
  the 11 manifests, the 11 vector files, `cost.json`) have the git blob hashes of `main`. The
  generator was not re-run (`check.sh gen` builds the Lean proofs); unchanged sources and unchanged
  outputs are compared instead.
* New files, all hand-written: `crates/generated/tests/common/km_stable.rs` (the candidates),
  `tests/km_stable.rs` (4 tests, in `check.sh cpu`), `tests/km_stable_gpu.rs` (only with
  `--features gpu-test`, not run by `check.sh`), `tests/km-stable-vectors.txt`.
* The stable functions are **not** bitwise compatible with the current ones: they differ on 34.6% of
  N and change the 8-bit sRGB code of 4,730,092 (C) of its inputs. Adopting one would change
  `pg_body`'s and `pg_km`'s outputs, their vectors, the manifest claims "bit for bit against the
  reading of the original" and the GPU tolerances; that is a separate decision.

## Deviations from the pre-registration

* The pre-registration was hashed (above) before the measurement run started, but not committed
  separately before it.
* The decimal cross-check ran on 20,000 random inputs of N; the `q` of the special-value table were
  checked by the exact `Fraction` oracle only, not also by `decimal`.
* The GPU analysis first counted two appended exceptional inputs as part of the N grid (one false
  "increase"); `measure.py --gpu` was corrected to read the grid alone before the numbers above.
* The oracle's 8-bit code in (iii) is computed from the binary64 value of the true reflectance, not
  from its correctly rounded `f32` value `RN(R)`.
* `measure.py` was last edited after the main run (the GPU-grid correction above). A partial rerun
  of the unchanged measurement paths (special values, the decimal cross-check, X, the end-to-end
  table and the N band [1, 16)) reproduced `results.json` exactly; the rest of N and V were not
  rerun.
* The independent decimal cross-check covers 20,000 inputs of N only. V and the `pg_km` oracle rest
  on the exact `Fraction` comparison and a binary64 error estimate.

## Unverified

* koukan-art: the defect in koukan-art's own build and rendering, and its real `k`, `s` ranges.
* The Lean file: never built.
* Any GPU other than lavapipe; any CPU other than x86_64 with this compiler and numpy.
* A proven `f32` error bound: measurement only. takakazu's `experiments/binary32-real` has the
  single-operation standard model for `+`, `*`, `/` and `sqrt` (`add_rel`, `sqrt_rel`), but its
  composition (`Expr`) has no addition, subtraction or square root (it builds on Lean and mathlib
  v4.36.0, like this project). B and C add only nonnegative terms for `q ≥ 0`, so a relative bound should
  compose in principle; that was not attempted.
  The related takakazu issues: #587 (certified numerical-stability rewrites, the general form of
  this study), #73 and #97 (closed: error bounds and the shared rounding lemmas), #86
  (compositional error bounds), #81 (several realizations of one model), #84, #85, #192 and #195
  (sampling is not a universal bound; dense sampling near cancellation), #155 (per-target rounding
  and exceptions). The missing `Expr` operations are filed as takakazu #744.

## Reproduce

```sh
python3 -I research/km-stability/measure.py OUTDIR      # 36 min on one core; results.json, measure.log
python3 -I research/km-stability/measure.py OUTDIR --vectors crates/generated/tests/km-stable-vectors.txt
RUSTFLAGS="-D warnings" cargo test --release --locked --offline \
  --manifest-path crates/generated/Cargo.toml --test km_stable -- --nocapture
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json KM_GPU_DUMP=OUTDIR/km-gpu.bin \
  cargo test --release --locked --offline --manifest-path crates/generated/Cargo.toml \
  --features gpu-test --test km_stable_gpu -- --nocapture
python3 -I research/km-stability/measure.py OUTDIR --gpu OUTDIR/km-gpu.bin
python3 -I research/km-stability/tables.py OUTDIR/results.json OUTDIR/gpu.json
(cd lean/research/km-real && lake exe cache get && lake build && lake env lean Axioms.lean)  # not run
```

The outputs of the run reported here are in `research/km-stability/results/`.
