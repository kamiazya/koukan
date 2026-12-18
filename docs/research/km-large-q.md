# Results: the stable reflectance at large and extreme inputs, and range-switched realisations

Study of the issue "Stable reflectance for very large q: compare the C, D and F forms and
range-switched realisations" (#28). The pre-registration is
[`km-large-q-preregistration.md`](km-large-q-preregistration.md) (revision 2, commit `2dada98`); it
was not edited after the measurements started. Every departure from it is listed under
[Deviations](#deviations). Nothing in `crates/generated/src`, the manifests, the vectors, the Lean
models, `check.sh` or any default changed: the candidates are research code in new files
(`research/km-large-q/`, `crates/generated/tests/km_large_q*.rs`,
`crates/generated/tests/common/km_large_q.rs`).

How each statement is established is marked:

* **exhaustive**: every binary32 input of the stated set was evaluated and compared with the oracle;
* **sampled**: a stated sample; nothing is claimed beyond it;
* **argued**: a short mathematical argument, not machine-checked;
* **measured here**: a timing or a target behaviour on this machine and driver only.

No error bound is proven in this study.

## Summary

Valid domains per candidate (criteria K1–K6 of the pre-registration, exhaustive on T, N, V1–V4;
listed inputs on Z and X; "X" is K6 of the guarded form):

| Candidate | Z | T | N | V1 | V2 | V3 | V4 | X (guarded) |
|---|---|---|---|---|---|---|---|---|
| A (current) | valid | valid | fails K1–K4 | fails K1–K4 | fails | fails | fails | fails (`+inf` gives NaN) |
| C | valid | valid | valid | valid | fails K1, K3 (0 from `q = 2^64`) | fails K1, K3 | fails K1s, K3 | valid |
| D | valid | valid | valid | valid | valid | valid | fails K1s, K3 (0 from `q = 2^127`) | valid |
| F | fails (NaN) | fails K1, K3, K4, K5 | fails K4 | fails K4 | valid | valid | valid | fails (NaN at `±0`) |
| F2 | as F (bitwise identical to F on every positive finite binary32, exhaustive) | | | | | | | |
| P | fails (0.5) | fails K1 | fails K1 | valid | valid | valid | valid | fails |
| CF, τ = 2^24 | valid | valid | valid | valid | valid | valid | valid | valid |
| CF2, τ = 2^24 | valid | valid | valid | valid | valid | valid | valid | valid |
| CD, every τ | valid | valid | valid | valid | valid | valid | fails K1s, K3 | valid |
| CP, τ = 2^10 | valid | valid | valid (max 4 ULP) | valid | valid | valid | valid | valid |

* The selection rule picks **CF: τ = 2^24, CF2: τ = 2^24, CP: τ = 2^10**; **no τ qualifies for CD**,
  reported as failing with τ = 2^10. From `q = 2^127` D's denominator overflows to `+inf` and D
  returns `1/inf = 0`; every τ is at most 2^60, so CD uses D on all of V4 (`[2^125, max]`), returns
  0 on `[2^127, max]` and fails K1s and K3 there, whatever τ.
* CF and CF2 at τ = 2^24, and CP at τ from 2^10 to 2^60, are valid on every domain T, N, V1–V4 and
  monotone over their union (exhaustive). CP at τ = 2^10 reaches exactly the 4 ULP limit on N.
* The independent checks of the selected τ: on the physical `pg_body` sample E1, CF and CF2 have a
  maximum of 3 ULP end to end; CP at τ = 2^10 has 5 ULP end to end (461 of 10^6 inputs above 4) and
  4 ULP in the reflectance step alone. On E2 (extreme `k`, `s`) every candidate loses the inputs
  where `q = k / max(s, 1e-4)` overflows to infinity (26,620 of 1,000,004): that loss is in the
  quotient, not in the reflectance. For CF and CF2 these are all of E2's failures; CP also has 41
  inputs with a finite `q` at 5 ULP end to end, of the same kind as its 461 in E1.
* Rust `f32` equals numpy bit for bit on all 2,645,114 vector rows, every column (124 per row),
  NaN payloads included, and on the 2,000,004 `pg_body` pairs.
* Lavapipe (Mesa 25.2.8, LLVM 20.1.2) equals Rust bit for bit on every column except **A**: on every
  vector row lavapipe's A equals `(1 + q) - sqrt(q*(q + 2))`, i.e. the radicand `q*q + 2*q` was
  factored, a rewrite that is not valid in IEEE arithmetic; 69,408 rows differ from Rust because of
  it. No flush to zero was observed. The `select` and `if` forms of every range-switched candidate
  gave the same bits as Rust.
* On this CPU, inputs producing subnormal intermediates or results cost more, by a factor that
  depends on the candidate: V4's time over the same candidate's time on N–V3 (same input order) is
  about 18–26 for F (19.4–26.1 ns against about 1.0 ns), 18–23 for F2, 12–14 for P, 8–12 for D,
  13–21 for CF at τ = 2^24, 10–12 for CP at τ = 2^10 and 6–9 for CD at τ = 2^10 (about 6 ordered,
  9 shuffled). Outside V4, CF at τ = 2^24 takes 1.25–1.39 ns per input in the `if` form and
  1.54–1.78 ns in the arithmetic-select form; shuffled inputs take between 7 % less and 5 % more
  time than ordered ones, except the select form on V3, where shuffled inputs take 16 % more.

## Environment and versions

| Item | Value |
|---|---|
| Baseline | `main` at `69622a0`; pre-registration commit `2dada98` |
| Python, numpy | 3.13.18, 2.5.3 (single thread, `python3 -I`, `MALLOC_ARENA_MAX=2`) |
| Rust | rustc 1.97.1 (8bab26f4f 2026-07-14), `--release`, x86_64, default target features |
| wgpu, naga | 30.0.2, 30.0.2 (the crate's `gpu-test` feature) |
| Vulkan | libvulkan1 1.3.275.0-1build1; mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5 |
| Adapter | `llvmpipe (LLVM 20.1.2, 256 bits)`, driver `llvmpipe`, driver info `Mesa 25.2.8-0ubuntu0.24.04.5 (LLVM 20.1.2)` |
| CPU | `Intel(R) Xeon(R) Processor @ 2.30GHz` (virtual machine, 4 vCPU, AVX-512 present), Linux 6.18 |

## Applicability check of the oracle

Done before any candidate was measured (`results/check.json`, `results/controls.json`).

1. The binary64 approximation was finite and positive on every input of every exhaustive domain
   (counted during the sweep: 0 failures in T, N, V1–V4), at the domain extremes, and on E1 and E2
   (0 failures). At `q = max` it is `1.469e-39`.
2. Inputs decided exactly with `fractions.Fraction` (approximation within a relative `2^-44` of a
   binary32 midpoint): T 0, N 1,122 (the same number as the earlier study's N, T and Z together),
   V1 1,267, V2 184, V3 2,714, V4 31, E1 2, E2 2.
3. Independent decimal cross-check (original form, `110 + 2 ceil(log10(max(q, 1)))` digits, rounded
   directly to the binary32 grid): 10^4 random inputs of each of T, N, V1, V2, V3, V4 and of E2 (with
   the exact rational `q`), and the 60 inputs printed in the tables below: **0 disagreements**; 0
   inputs needed the exact comparison because `R(q)` was at or within `10^-80 R(q)` of a grid point
   or midpoint. The planted oracle error (input `0x31d827b4` of N, oracle moved one ULP) was
   **detected**.

## Negative controls

| Control | Expected | Result |
|---|---|---|
| A at `pg_body(9.350367546081543, 2.733606015681289e-05)` | `-0.0078125` | `-0.0078125` (numpy, Rust A and the generated `pg_body`) |
| Max ULP of A, C, D on `[1, 16)` | 1,367, 3, 3 | 1,367, 3, 3 (before the sweep, and again from the sweep) |
| Zero results of C on `[2^64, 2^126)` | all 520,093,696 | 520,093,696 of 520,093,696 (before the sweep, and again from the sweep's per-binade results; see below) |
| NC fails K1 on N | fails | max 1,224,736,896 ULP |
| Planted oracle error in the decimal cross-check | disagreement | detected |
| Planted candidate errors on a copy of the oracle array, per domain T, N, V1–V4 | distance 1 at the input moved toward zero; maximum exactly 1 for the input moved away; exactly 1 monotonicity violation | all three hold in every domain (planted inputs in `results/assembled.json`, `negative_controls_sweep`) |
| Assembled range-switched result against a directly evaluated one (CF, τ = 2^20) | equal | equal in every domain and the union |

The reproduction of C's zero count from the sweep was at first skipped without notice: `assemble`
required 63 binades in `[2^64, 2^126)`, which has 62. With the count corrected, `assemble` was
re-run on the existing per-binade results (no new sweep) and gives 520,093,696 zeros of 520,093,696
inputs (`results/assembled.json`, `reproduction_from_sweep`; `results/measure-assemble.log`).

The Rust cross-check has no recorded negative control. A planted value (one vector row with C moved
one ULP) was tried once by hand during development; no code, log or output of it was kept, so it is
not counted as an executed control.

## Per domain and base candidate (exhaustive)

`max ULP (at q)`; percentiles of the ULP distance; histogram of the distances 0, 1, 2, 3, 4, >4;
the maximum absolute and relative error against the binary64 approximation (finite results);
counts of negative, zero, NaN and infinite results; monotonicity violations between consecutive
binary32 inputs. A NaN result has no ULP distance: it is counted under NaN and makes K1 fail. In V4
one ULP is the subnormal spacing `2^-149`. The full generated tables, with the first input of each
failure, are `research/km-large-q/results/tables.md`. Its monotonicity positions come from the
stored segments and may name either element of a pair; `research/km-large-q/results/README.md`
gives the rule that converts them to the pair's first element, the convention used in this text.

#### T: subnormal `q` and `[2^-126, 2^-100)` (226,492,415 inputs)

| cand | max ULP (at q) | p50 / p99 / p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg / zero / NaN / inf | mono | criteria |
|---|---|---|---|---|---|---|---|---|
| A | 0 | 0 / 0 / 0 | 226492415,0,0,0,0,0 | 1.33e-15 | 1.33e-15 | 0 / 0 / 0 / 0 | 0 | valid |
| C | 0 | 0 / 0 / 0 | 226492415,0,0,0,0,0 | 1.33e-15 | 1.33e-15 | 0 / 0 / 0 / 0 | 0 | valid |
| D | 0 | 0 / 0 / 0 | 226492415,0,0,0,0,0 | 1.33e-15 | 1.33e-15 | 0 / 0 / 0 / 0 | 0 | valid |
| F, F2 | 1065353216 (`0x00200001`) | 0 / 0 / [2^29, 2^30) | 222298111,0,0,0,0,2097152 | 1 | 1 | 0 / 2097152 / 2097152 / 0 | 1 | fails K1, K3, K4, K5 |
| P | 8388608 | 2^23 / 2^23 / 2^23 | 0,0,0,0,0,226492415 | 0.5 | 0.5 | 0 / 0 / 0 / 0 | 0 | fails K1 |
| NC | 0 | 0 / 0 / 0 | 226492415,0,0,0,0,0 | 1.33e-15 | 1.33e-15 | 0 / 0 / 0 / 0 | 0 | valid |

`RN(R(q)) = 1` on all of T (the oracle's minimum over T is 1). F and F2 are NaN for `q <= 2^-128`
(`1/q` overflows) and 0 for `2^-128 < q <= 2^-127` (`2/q` overflows).

#### N: `[2^-100, 2^17]` (981,467,137 inputs)

| cand | max ULP (at q) | p50 / p99 / p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg / zero / NaN / inf | mono | criteria |
|---|---|---|---|---|---|---|---|---|
| A | 1924465896 (`0x47b5047e`) | 0 / 2^29 / 2^30 | 721284987,113130881,6426617,3578436,2270420,134775796 | 0.0156 | 4.1e+03 | 230347 / 42690555 / 0 / 0 | 20237709 | fails K1–K4 |
| C | 3 (`0x3f9e3a45`) | 0 / 2 / 2 | 716589345,250290185,14579518,8089,0,0 | 1.34e-07 | 1.77e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| D | 3 (`0x3e8112be`) | 0 / 2 / 2 | 708893567,256603244,15945802,24524,0,0 | 1.35e-07 | 2.0e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| F, F2 | 3 (`0x40445ece`) | 0 / 1 / 2 | 748640708,228328934,4479080,18415,0,0 | 1.47e-07 | 2.36e-07 | 0 / 0 / 0 / 0 | 11427308 | fails K4 |
| P | 8388608 (`0x0d800000`) | 2^22 / 2^23 / 2^23 | 47139187,8242761,3049905,2739637,1523157,918772490 | 0.5 | 0.5 | 0 / 0 / 0 / 0 | 0 | fails K1 |
| NC | 1224736896 (`0x48000000`) | 21 / 2^30 / 2^30 | 411041793,1,26214399,12058625,0,532152319 | 8.19e+03 | 3.36e+07 | 0 / 0 / 0 / 43666811 | 29478006 | fails K1, K4, K5 |

Percentiles above 1023 are histogram bins `[2^k, 2^(k+1))`, written `2^k`. A monotonicity
violation is a pair of consecutive binary32 inputs `(q_i, q_i+1)` with `y(q_i+1) > y(q_i)`; it is
located by the pair's first element `q_i`, here and everywhere below. F's monotonicity violations in
N start at `0x26ffffff` (the pair `0x26ffffff`, `0x27000000 = 2^-49`); 16 of them lie in
`[2^16, 2^17]`, the first of those at `0x4786d905` (about `6.9e4`) (from CF at τ = 2^16 below).

#### V1: `(2^17, 2^62)` (377,487,359 inputs)

| cand | max ULP (at q) | p50 / p99 / p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg / zero / NaN / inf | mono | criteria |
|---|---|---|---|---|---|---|---|---|
| A | 1929375743 | 2^29 / 2^29 / 2^30 | 0,0,0,0,0,377487359 | 4 | 3.8e+08 | 3661356 / 371184570 / 0 / 0 | 5100571 | fails K1–K4 |
| C | 2 (`0x4c000801`) | 0 / 1 / 2 | 368147501,9234275,105583,0,0,0 | 1.14e-13 | 1.19e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| D | 3 (`0x4c8005ab`) | 0 / 2 / 2 | 301502701,63779721,12195113,9824,0,0 | 5.64e-13 | 1.64e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| F, F2 | 2 (`0x48028ccd`) | 0 / 1 / 2 | 341511735,35481212,494412,0,0,0 | 5.42e-13 | 1.77e-07 | 0 / 0 / 0 / 0 | 15 | fails K4 |
| P | 1 (`0x48000568`) | 0 / 1 / 1 | 369090211,8397148,0,0,0,0 | 1.14e-13 | 8.94e-08 | 0 / 0 / 0 / 0 | 0 | valid |
| NC | 1912598528 | 2^30 / 2^30 / 2^30 | 0,0,0,0,0,377487359 | 64 | 3.36e+07 | 4192576 / 0 / 0 / 371196387 | 5108101 | fails K1, K2, K4, K5 |

F's 15 violations in V1 start at `0x4806d905` (about `1.4e5`); only one lies at or above `2^20`, at
`0x4aaaaaab` (about `5.6e6`), and none at or above `2^24` (from the range-switched tables below).

#### V2: `[2^62, 2^66)` (33,554,432 inputs)

| cand | max ULP (at q) | p50 / p99 / p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg / zero / NaN / inf | mono | criteria |
|---|---|---|---|---|---|---|---|---|
| A | 2659188736 | 2^29 / 2^31 / 2^31 | 0,0,0,0,0,33554432 | 1.08e-19 | 1 | 16777216 / 16777216 / 0 / 16777216 | 0 | fails K1, K2, K3, K5 |
| C | 520093696 (`0x5f800000`) | 0 / 2^28 / 2^28 | 16777216,0,0,0,0,16777216 | 2.71e-20 | 1 | 0 / 16777216 / 0 / 0 | 0 | fails K1, K3 |
| D | 2 (`0x5e800001`) | 0 / 2 / 2 | 26740932,5574972,1238528,0,0,0 | 1.61e-26 | 1.49e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| F, F2 | 0 | 0 / 0 / 0 | 33554432,0,0,0,0,0 | 3.23e-27 | 5.96e-08 | 0 / 0 / 0 / 0 | 0 | valid |
| P | 0 | 0 / 0 / 0 | 33554432,0,0,0,0,0 | 3.23e-27 | 5.96e-08 | 0 / 0 / 0 / 0 | 0 | valid |
| NC | 1619001343 | 2^28 / 2^30 / 2^30 | 0,0,0,0,0,33554432 | 2.71e-20 | 1 | 0 / 16777216 / 0 / 16777216 | 0 | fails K1, K3, K5 |

C is correct (distance 0) on `[2^62, 2^64)` and returns 0 on all of `[2^64, 2^66)`.

#### V3: `[2^66, 2^125)` (494,927,872 inputs)

| cand | max ULP (at q) | p50 / p99 / p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg / zero / NaN / inf | mono | criteria |
|---|---|---|---|---|---|---|---|---|
| A | 2642411520 | 2^31 / 2^31 / 2^31 | 0,0,0,0,0,494927872 | (inf) | | 494927872 / 0 / 0 / 494927872 | 0 | fails K1, K2, K5 |
| C | 503316480 | 2^27 / 2^28 / 2^28 | 0,0,0,0,0,494927872 | 6.78e-21 | 1 | 0 / 494927872 / 0 / 0 | 0 | fails K1, K3 |
| D | 2 (`0x60800001`) | 0 / 2 / 2 | 394124382,82464232,18339258,0,0,0 | 1.01e-27 | 1.49e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| F, F2 | 0 | 0 / 0 / 0 | 494927872,0,0,0,0,0 | 2.02e-28 | 5.96e-08 | 0 / 0 / 0 / 0 | 0 | valid |
| P | 0 | 0 / 0 / 0 | 494927872,0,0,0,0,0 | 2.02e-28 | 5.96e-08 | 0 / 0 / 0 / 0 | 0 | valid |
| NC | 503316480 | 2^27 / 2^28 / 2^28 | 0,0,0,0,0,494927872 | 6.78e-21 | 1 | 0 / 494927872 / 0 / 0 | 0 | fails K1, K3 |

#### V4: `[2^125, max]` (25,165,824 inputs; ULPs are subnormal ULPs)

| cand | max ULP (at q) | p50 / p99 / p99.99 | hist 0,1,2,3,4,>4 | max abs | max rel | neg / zero / NaN / inf | mono | criteria |
|---|---|---|---|---|---|---|---|---|
| A | 2147483648 | 2^30 / 2^30 / 2^30 | 0,0,0,0,0,25165824 | (inf) | | 25165824 / 0 / 0 / 25165824 | 0 | fails K1s, K2, K5 |
| C | 8388608 | 2^21 / 2^22 / 2^22 | 0,0,0,0,0,25165824 | 1.18e-38 | 1 | 0 / 25165824 / 0 / 0 | 0 | fails K1s, K3 |
| D | 2097152 (`0x7f000000`) | 0 / 2^20 / 2^20 | 15361069,1416147,0,0,0,8388608 | 2.94e-39 | 1 | 0 / 8388608 / 0 / 0 | 0 | fails K1s, K3 |
| F, F2 | 1 (`0x7e0005a9`) | 0 / 1 / 1 | 18876611,6289213,0,0,0,0 | 1.05e-45 | 7.15e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| P | 0 | 0 / 0 / 0 | 25165824,0,0,0,0,0 | 7.01e-46 | 4.77e-07 | 0 / 0 / 0 / 0 | 0 | valid |
| NC | 8388608 | 2^21 / 2^22 / 2^22 | 0,0,0,0,0,25165824 | 1.18e-38 | 1 | 0 / 25165824 / 0 / 0 | 0 | fails K1s, K3 |

A's absolute error is not finite where A is infinite; the table generator reports 0 for those
columns because only finite results enter them. D is correct below `2^127` and 0 from `2^127`.

#### Monotonicity over the union of T, N and V1–V4

A 25,338,280, C 0, D 0, F and F2 11,427,324, P 0, NC 34,586,107 violations (including the pairs
across the domain boundaries).

## Overflow, underflow and absorption boundaries

Located by bisection over binary32 bit patterns, assuming the event is monotone in `q`; that
assumption was checked exhaustively within `2^16` ULPs of each boundary and on every 256th positive
binary32 (`results/boundaries.json`). Exhaustive sweep facts (first failing input per domain) are in
the per-domain tables.

| Candidate | Intermediate | Event | q (bits) | q |
|---|---|---|---|---|
| A | `q*q`, `q*q + 2*q`, `sqrt`, result | first infinite | `0x5f800000` | `2^64` |
| A | `2*q` | first infinite | `0x7f000000` | `2^127` |
| A | `q*q` | zero up to | `0x1a000000` | `2^-75` |
| C | `q*(q + 2)`, `sqrt`, denominator | first infinite | `0x5f800000` | `2^64` |
| C | result | first zero (wrong from here) | `0x5f800000` | `2^64` |
| D | denominator `(1 + q) + sqrt(q)*sqrt(q + 2)` | first infinite | `0x7f000000` | `2^127` |
| D | result | first zero (wrong from here) | `0x7f000000` | `2^127` |
| F, F2 | `r = 1/q`, `1 + r` | infinite up to | `0x00200000` | `2^-128` |
| F | `u = 2/q`, `1 + u`, `sqrt`, denominator | infinite up to | `0x00400000` | `2^-127` |
| F2 | `2*r`, `1 + 2*r`, `sqrt`, denominator | infinite up to | `0x00400000` | `2^-127` |
| F, F2 | `r = 1/q` subnormal (fewer than 24 significant bits) | from | `0x7e800001` | just above `2^126` |
| F | `u = 2/q` subnormal | from | `0x7f000001` | just above `2^127` |
| F2 | `2*r` subnormal | from | `0x7f000002` | |
| P | `1 + q` | never infinite for finite `q` | | |
| (oracle) | `RN(R(q))` subnormal | from | `0x7e000001` | just above `2^125` |

Absorption (exhaustive on `[2^20, 2^28)` for `q` and `[2^22, 2^30)` for `r`; argued above):

| Event | First q where it holds | Holds for every larger q from |
|---|---|---|
| `1 + q == q` | `0x4b800000` (`2^24`) | `0x4c000000` (`2^25`) |
| `q + 2 == q` | `0x4c000000` (`2^25`) | `0x4c800000` (`2^26`) |
| `1 + r == 1`, `r = 1/q` | `0x4b800000` (`2^24`) | `0x4b800000` |
| `1 + u == 1`, `1 + 2*r == 1` | `0x4c000000` (`2^25`) | `0x4c000000` |

Absorption loses no accuracy here: the oracle distances of C, D, F and P on V1–V3 (above) include
those ranges.

## Range-switched candidates: every τ on every domain

Assembled from the exhaustive base results: a range-switched result is the result of C below τ and of
the second form from τ on, and every τ is a binade boundary, so each binade's statistics are those of
one base candidate; the pairs across binade boundaries (and across τ) were evaluated with the values
of the candidates selected there. The assembly was checked against a direct evaluation of CF at
τ = 2^20 (equal everywhere). Cell: max ULP (subnormal ULPs on V4) and failing criteria.

#### CF (C below τ, F from τ)

| τ | T | N | V1 | V2 | V3 | V4 | mono across τ | K4 union | qualifies |
|---|---|---|---|---|---|---|---|---|---|
| 2^10 | 0 ok | 3 FAIL K4 | 2 FAIL K4 | 0 ok | 0 ok | 1 ok | 0 | no | no |
| 2^16 | 0 ok | 3 FAIL K4 | 2 FAIL K4 | 0 ok | 0 ok | 1 ok | 0 | no | no |
| 2^20 | 0 ok | 3 ok | 2 FAIL K4 | 0 ok | 0 ok | 1 ok | 0 | no | no |
| **2^24** | 0 ok | 3 ok | 1 ok | 0 ok | 0 ok | 1 ok | 0 | yes | **yes (selected)** |
| 2^32 | 0 ok | 3 ok | 2 ok | 0 ok | 0 ok | 1 ok | 0 | yes | yes |
| 2^48 | 0 ok | 3 ok | 2 ok | 0 ok | 0 ok | 1 ok | 0 | yes | yes |
| 2^60 | 0 ok | 3 ok | 2 ok | 0 ok | 0 ok | 1 ok | 0 | yes | yes |

CF2 gives the same table (F2 is bitwise F); selected τ = 2^24. At τ = 2^20 the one remaining
violation is F's at `0x4aaaaaab`.

#### CD (C below τ, D from τ)

| τ | T | N | V1 | V2 | V3 | V4 | mono across τ | K4 union | qualifies |
|---|---|---|---|---|---|---|---|---|---|
| 2^10 … 2^32 | 0 ok | 3 ok | 3 ok | 2 ok | 2 ok | 2097152 FAIL K1s, K3 | 0 | yes | no |
| 2^48, 2^60 | 0 ok | 3 ok | 2 ok | 2 ok | 2 ok | 2097152 FAIL K1s, K3 | 0 | yes | no |

No τ qualifies; by the fallback rule (fewest invalid domains, then the smallest maximum, then — not
pre-registered — the smallest τ) τ = 2^10 is reported, **failing**.

#### CP (C below τ, P from τ)

| τ | T | N | V1 | V2 | V3 | V4 | mono across τ | K4 union | qualifies |
|---|---|---|---|---|---|---|---|---|---|
| **2^10** | 0 ok | 4 ok | 1 ok | 0 ok | 0 ok | 0 ok | 0 | yes | **yes (selected)** |
| 2^16, 2^20, 2^24 | 0 ok | 3 ok | 1 ok | 0 ok | 0 ok | 0 ok | 0 | yes | yes |
| 2^32, 2^48, 2^60 | 0 ok | 3 ok | 2 ok | 0 ok | 0 ok | 0 ok | 0 | yes | yes |

P's error at τ is the asymptotic remainder (argued): `R(q) = (1/(2(1 + q))) (1 + 1/(4(1 + q)^2) + ...)`,
a relative `2.4e-7` at `q = 2^10`, where one ULP of the result is a relative `6.0e-8`: about 4 ULP,
the limit, which the measured maximum reaches. The remainder falls by a factor 4 per doubling of
`q`.

## Z and X

| Candidate | `+0` | `-0` | `+inf` | `-inf` | NaN payloads → NaN | `(-2, 0)` → NaN | `[-2^17, -2]` → NaN | K6 |
|---|---|---|---|---|---|---|---|---|
| A / As (guarded) | 1 | 1 | NaN | NaN | 5/5 | 10^6 | 0 / 10^6 | fails (`+inf`) |
| C / Cs | 1 | 1 | `+0` | NaN | 5/5 | 10^6 | 0 / 10^6 | Cs holds |
| D / Ds | 1 | 1 | `+0` | NaN | 5/5 | 10^6 | 10^6 / 10^6 | both hold |
| F, F2 / guarded | NaN | NaN | `+0` | `-0` / NaN | 5/5 | 10^6 | 0 / 10^6 | fail (`±0`) |
| P / Ps | 0.5 | 0.5 | `+0` | `-0` / NaN | 5/5 | 0 / 10^6 | 0 / 10^6 | fail (`±0`) |
| CF, CF2 at 2^24, CD and CP at 2^10 / guarded | 1 | 1 | `+0` | NaN | 5/5 | 10^6 | 0 / 10^6 | guarded forms hold |

Every guarded range-switched candidate at every τ satisfies K6 (`results/special.json`, `K6`). The
unguarded C already gives NaN on `(-2, 0)` (negative radicand) but not on `[-2^17, -2]`; the guard is
needed there.

## From the original inputs: `pg_body` samples E1 and E2

`q = k / max(s, 1e-4)` in binary32 (`1e-4` is `0x38d1b717`), then the candidate. "End to end"
compares with `RN(R(k / max(s, 1e-4)))` over the reals (exact rational `q`); "reflectance step"
compares with `RN(R(q))` for the rounded `q`, over the inputs where `q` is finite. Range-switched
candidates are shown at the selected τ (every τ is in `results/special.json`). **Sampled**.

### E1 (physical: `k` uniform in `[0, 10]`, `s` log-uniform in `[1e-5, 10]`, 10^6 pairs, seed 2)

`q` in `[1.24e-5, 99999.48]`; no infinite, zero or subnormal `q`. Loss in the `q` step: at most 1
ULP between `RN(R(q))` and `RN(R(q_real))` (245,239 inputs differ by 1).

| cand | end to end: max ULP (at q) | p99 | hist 0..4,>4 | neg / zero | reflectance step: max ULP | hist 0..4,>4 |
|---|---|---|---|---|---|---|
| A | 1924461594 | 2^29 | 26038,40924,25227,17300,12903,877608 | 1714 / 323642 | 1924461594 | 26085,40957,25348,17258,12719,877633 |
| C | 3 (`0x405cb061`) | 2 | 637226,346489,16114,171,0,0 | 0 / 0 | 3 | 749338,244125,6509,28,0,0 |
| D | 4 | 2 | 601048,369859,27815,1277,1,0 | 0 / 0 | 3 | 697376,284157,18357,110,0,0 |
| F, F2 | 4 | 2 | 511101,445727,42077,1094,1,0 | 0 / 0 | 3 | 543803,431815,24281,101,0,0 |
| P | 8305513 | 2^21 | 268300,130651,19998,16008,9651,555392 | 0 / 0 | 8305513 | |
| CF, CF2 at 2^24 | 3 | 2 | 637226,346489,16114,171,0,0 | 0 / 0 | 3 | 749338,244125,6509,28,0,0 |
| CD at 2^10 | 4 | 2 | 612749,361565,24662,1023,1,0 | 0 / 0 | 3 | 712853,271762,15348,37,0,0 |
| CP at 2^10 | **5** (`0x4481c6a6`) | 3 | 616368,344082,27842,7860,3387,461 | 0 / 0 | 4 | 725254,243802,19206,8386,3352,0 |

The E1 `q` never reaches `2^24`, so CF, CF2 and C coincide there.

### E2 (extreme: `k` log-uniform over the positive normal range, `s` log-uniform over `[2^-149, max]`, 10^6 pairs, seed 2, plus `k = max` with `s` in `{2^-149, 1e-4, 1, max}`: 1,000,004 pairs)

The real quotient reaches `3.40e42` (above `2^141`). The `q` step: **26,620 inputs give `q = +inf`**
although the real quotient is finite, and 76,599 give `q = 0` although it is positive (`RN(R)` is 1
for those either way, so the zero loses nothing); 39,403 give a subnormal `q`. The loss in the `q`
step alone (`RN(R(q))` against `RN(R(q_real))`): more than 4 ULP on exactly the 26,620 infinite
quotients (up to 1,048,546 ULP), at most 1 ULP elsewhere.

| cand | end to end: max ULP | hist 0..4,>4 | zero / NaN / inf | reflectance step (finite q): max ULP | hist 0..4,>4 | zero |
|---|---|---|---|---|---|---|
| A | 2659177405 | 529473,53644,3062,1800,1135,384270 | 174485 / 26620 / 164849 | 2659177404 | | 174485 |
| C | 520082365 | 632224,168498,7792,21,0,191469 | 191469 / 0 / 0 | 520082364 | 679231,122386,6913,5,0,164849 | 164849 |
| D | 2096271 | 708781,238912,21903,1616,1,28791 | 28791 / 0 / 0 | 2096271 | 777160,172238,21802,13,0,2171 | 2171 |
| F, F2 | 1065353216 | 654989,199611,4486,82,0,28345 | 28345 / 112491 / 0 | 1065353216 | 734295,122435,2432,6,0,1725 | 1725 |
| P | 8388608 | 251871,95436,1696,1192,705,649104 | 26620 / 0 / 0 | 8388608 | | 0 |
| CF, CF2 at 2^24 | 1048546 (at `q = +inf`) | 752878,212825,7667,14,0,26620 | 26620 / 0 / 0 | **3** | 842855,123686,6838,5,0,0 | 0 |
| CD at 2^10 | 2096271 | 709890,238147,21578,1598,0,28791 | 28791 / 0 / 0 | 2096271 | 778504,171192,21509,8,0,2171 | 2171 |
| CP at 2^10 | 1048546 (at `q = +inf`) | 752463,211457,8589,587,247,26661 | 26620 / 0 / 0 | 4 | 842695,121981,7804,654,250,0 | 0 |

For CF and CF2 every end-to-end failure is an input whose `q` overflowed (26,620 of 26,620). CP has
26,661 end-to-end failures: the 26,620 with `q = +inf`, and 41 with a finite `q` at 5 ULP end to
end, of the same kind as E1's 461 (consistent with the reflectance step's maximum of 4 ULP plus the
`q` step's at most 1 ULP on finite `q`). The reflectance step itself stays within 3 (CF, CF2) or 4
(CP) ULP on every finite `q` of the sample. The listed input
`k = max, s = 2^-149` (and `s = 1e-4`) has the real `RN(R) = 0x00000069` (subnormal) and every stable
candidate returns `+0` from `q = +inf`. Rust: the generated `pg_body`, the quotient and A, C, D, F,
F2, P equal numpy on all 2,000,004 pairs of E1 and E2.

## Flush to zero, emulated on the CPU

Subnormal inputs and every subnormal intermediate and result replaced by a zero of the same sign
after each operation (numpy); exhaustive on T and V4, and on the E2 sample. This shows what an FTZ
target would do, not that any target does it.

| cand | T: results differing from gradual underflow | T under FTZ: max ULP / zero / NaN | V4: differing | V4 under FTZ: max ULP / zero |
|---|---|---|---|---|
| A | 0 | 0 / 0 / 0 | 0 | (as gradual) |
| C | 0 | 0 / 0 / 0 | 0 | 8388608 / 25165824 (as gradual) |
| D | 0 | 0 / 0 / 0 | 16777215 | 8388607 / 25165823 |
| F, F2 | 6291455 | 0 / 0 / 8388607 | 25165823 | 8388607 / 25165823 |
| P | 0 | (fails K1 as gradual) | 25165823 | 8388607 / 25165823 |
| CF, CF2 at 2^24; CD, CP at 2^10 | — | 0 / 0 / 0 | — | 8388607 / 25165823 |

Under FTZ, D, F, F2, P and every selected range-switched candidate return 0 for every `q` in V4
except `q = 2^125` (whose `RN(R)` is the smallest normal; C and NC are 0 there already): V4's
results are subnormal, and an FTZ target cannot represent them whatever the formula. On T, F and F2
turn every subnormal `q` into a NaN (`1/0`); the range-switched candidates use C there and are
unaffected. On E2, FTZ changed 4,291 (D, CD), 9,973 (F, F2) and 6,462 (P, CF, CF2, CP) results.

## CPU: branch and select, and time per input (measured here)

Rust release loop over `2^24` inputs evenly spaced in bit patterns over each domain, in order and
shuffled (Fisher–Yates with SplitMix64, seed 3), seven runs interleaved across candidates, median ns
per input (`results/cpu-time.tsv`, all τ):

| cand | N ord | N shuf | V1 ord | V1 shuf | V2 ord | V2 shuf | V3 ord | V3 shuf | V4 ord | V4 shuf |
|---|---|---|---|---|---|---|---|---|---|---|
| A | 2.00 | 4.36 | 0.71 | 0.67 | 0.72 | 0.71 | 0.71 | 0.82 | 0.69 | 0.79 |
| C | 0.72 | 0.65 | 0.72 | 0.68 | 0.68 | 0.70 | 0.69 | 0.81 | 0.69 | 0.75 |
| D | 0.84 | 0.82 | 0.82 | 0.84 | 0.82 | 0.83 | 0.83 | 0.85 | 6.75 | 9.62 |
| F | 1.06 | 1.00 | 1.01 | 0.99 | 1.01 | 1.06 | 1.04 | 1.02 | 19.40 | 26.08 |
| F2 | 0.91 | 0.86 | 0.84 | 0.85 | 0.84 | 0.86 | 0.85 | 0.86 | 16.52 | 19.22 |
| P | 0.69 | 0.64 | 0.75 | 0.69 | 0.72 | 0.75 | 0.69 | 0.76 | 8.91 | 8.87 |
| CF@2^24 if | 1.34 | 1.39 | 1.34 | 1.25 | 1.29 | 1.34 | 1.33 | 1.33 | 20.01 | 26.83 |
| CF@2^24 select | 1.62 | 1.64 | 1.65 | 1.61 | 1.54 | 1.62 | 1.54 | 1.78 | 20.87 | 27.20 |
| CF2@2^24 if | 1.27 | 1.21 | 1.15 | 1.10 | 1.08 | 1.17 | 1.10 | 1.21 | 16.94 | 20.09 |
| CF2@2^24 select | 1.50 | 1.51 | 1.49 | 1.50 | 1.46 | 1.44 | 1.50 | 1.48 | 17.36 | 20.85 |
| CD@2^10 if | 1.19 | 1.17 | 1.18 | 1.13 | 1.23 | 1.13 | 1.17 | 1.13 | 7.25 | 10.29 |
| CD@2^10 select | 1.18 | 1.12 | 1.17 | 1.13 | 1.19 | 1.13 | 1.20 | 1.13 | 7.15 | 10.35 |
| CP@2^10 if | 0.99 | 0.93 | 0.97 | 0.91 | 0.90 | 0.93 | 0.93 | 0.91 | 10.26 | 10.16 |
| CP@2^10 select | 1.01 | 0.98 | 0.94 | 0.92 | 0.90 | 0.93 | 0.95 | 0.90 | 10.29 | 10.37 |

Reading (measured here; the generated machine code was not inspected):

* For every range-switched candidate and τ, the shuffled and the ordered times in N and V1 (where τ
  splits the inputs) are within 12 % of each other, in either direction: no sign of branch
  misprediction. The times (about 1 ns per input, below
  one division's latency) are consistent with the compiler having vectorised both forms, i.e. with
  the `if` form evaluated as a select. This is an inference from the timings.
* Outside V4, the `if` form of CF and CF2 took 12–30 % less time than the arithmetic select
  (bit-mask) form at every τ; for CD and CP the two forms were within 6 % of each other.
* Subnormal operands cost much more on this CPU: V4 (subnormal `r = 1/q` in F and F2, subnormal
  results in D and P) takes 7–27 ns per input against under 1.1 ns (base forms) and under 1.8 ns
  (range-switched forms) elsewhere; A in N (subnormal
  `q*q` below `q = 2^-63`) 2.0 ns ordered and 4.4 ns shuffled. C is fast in V4 only because it
  returns 0 there through an overflow.

## Static operation counts

From the expressions (`+` counts additions and subtractions; the guard adds one comparison, one
`sqrt` and one selection). A range-switched candidate in `select` form evaluates both sides; in `if`
form one side per input.

| Candidate | `+` | `*` | `/` | `sqrt` | compare | select |
|---|---|---|---|---|---|---|
| A | 3 | 2 | 0 | 1 | 0 | 0 |
| C | 3 | 1 | 1 | 1 | 0 | 0 |
| D | 3 | 1 | 1 | 2 | 0 | 0 |
| F | 3 | 0 | 3 | 1 | 0 | 0 |
| F2 | 3 | 1 | 2 | 1 | 0 | 0 |
| P | 1 | 0 | 1 | 0 | 0 | 0 |
| CF (both sides) | 6 | 1 | 4 | 2 | 1 | 1 |
| CF2 (both sides) | 6 | 2 | 3 | 2 | 1 | 1 |
| CD (both sides; `1 + q`, `q + 2` shared: 4 `+`) | 6 | 2 | 2 | 3 | 1 | 1 |
| CP (both sides; `1 + q` shared: 3 `+`) | 4 | 1 | 2 | 1 | 1 | 1 |

## Lavapipe (WGSL; measured here, this driver only)

Every candidate column of the vectors (the 7 base forms, 5 guarded forms, and per range-switched
candidate and τ the `if`, `select`, guarded `if` and guarded `select` forms: 124 columns), plus two
probes `q * 2` and `q * 0.5`, on all 2,645,114 vector rows (every 4096th binary32 of each domain,
every input within `2^12` ULPs of each located boundary and of each τ, Z, and the inputs of X;
`results/vectors-*.json`). The WGSL is `results/km_large_q.wgsl`.

* **Differences from Rust: only in A.** 4,518 rows of the domain part (N 1,129, V1 3,387, X 2) and
  64,890 of the negative samples of X. On **every** row (2,645,114), lavapipe's A equals the factored
  form `(1 + q) - sqrt(q*(q + 2))` (NaN compared as NaN). naga's own IR keeps `q*q + 2*q` (a WGSL
  round trip through `naga` 30.0.2 prints it unchanged), so the factoring happened after naga's
  front end — in naga's SPIR-V output or in Mesa; which one was not determined. A factoring
  rewrite `a*b + a*c -> a*(b + c)` is not valid in IEEE arithmetic, and WGSL does not mark operations
  as exact, so a driver may apply it.
* **No difference in any stable candidate** (C, D, F, F2, P, NC, guarded forms) and in **neither
  form** of any range-switched candidate at any τ, NaN payloads included (0 NaN-payload
  differences).
* **Subnormals:** the T rows (subnormal `q`), the V4 rows (subnormal results of D, F, F2, P) and both
  probes equal Rust: no flush to zero of inputs or results was observed on these vectors.
* **The branch not taken:** in the `select` form both sides are evaluated. Measured on the vectors
  (IEEE values, and the same with the GPU's own base results): for CF and CF2 at every τ the
  unselected F side is NaN on Z (2 rows), on T for `q <= 2^-128` (4,608 rows) and on the 5 NaN inputs
  and 10^6 negative inputs of X; for CD 8 special inputs and 2·10^6 negatives; for CP 5 special
  inputs. No unselected side was infinite. On lavapipe this changed no selected result. Under WGSL's
  permission to assume that no value is a NaN or infinite, a compiler could legally use the NaN of
  the unselected side; the `if` form does not evaluate it.

## How the requirement would be expressed (written analysis)

What a generator would need to be told to choose among these realisations, and what this study
shows it cannot infer from the expression alone:

1. **The function and its domain**: `R(q) = 1 + q - sqrt(q^2 + 2q)` for `q >= 0`, with the
   mathematical equivalences (rationalised C; the scaled F, valid only for `q > 0`; the asymptotic P,
   not an equivalence but an approximation with remainder `O(q^-3)`). F and P are not
   rewrite-equivalent to C on the whole domain (F is undefined at 0; P is a different function), so
   an equivalence-based selector needs the domain of each rewrite as part of the rule.
2. **The expected input range**, as an interval per use: `pg_km`'s `k` stays in about
   `[1.26e-5, 99.0025]`, inside N, where C alone is valid; `pg_body`'s `q` can reach `max` and `+inf`
   only for extreme `k`, `s`. Without that range a selector must cover all of `[0, max]`, which only
   CF, CF2 (τ = 2^24) and CP (τ ≥ 2^10) do among the candidates.
3. **The error allowed per range**, in ULP of the result and with the unit stated for subnormal
   results (here 4 subnormal ULPs in V4). Whether a 0 for a true subnormal result is acceptable is a
   requirement, not a numerical fact: C's and D's zeros at large `q` are small in absolute terms
   (an absolute error of at most `R(2^64) ≈ 2.71e-20` for C, at most `R(2^127) ≈ 2.94e-39` for D)
   but far off in ULP (up to 520,093,696 ULP for C, up to 2,097,152 subnormal ULP for D) and fail a
   relative criterion completely.
4. **Properties beyond the error**: positivity (fails for A), no zero (fails for C, D at large `q`),
   monotonicity, including across the switch (F alone breaks it 11.4 million times in N; CF breaks it
   for τ ≤ 2^20), `R(±0) = 1`, `R(+inf) = +0`, NaN for NaN and for negative input (needs the guard
   for `q <= -2`).
5. **What may not be assumed of the target**: gradual underflow (V4's results are all subnormal; an
   FTZ target returns 0 there whatever the formula), NaN and infinity semantics (the `select` form
   evaluates a NaN on T and at 0 for CF, harmless only under IEEE semantics), and the absence of
   algebraic rewrites (lavapipe evaluated A's `q*q + 2*q` as `q*(q + 2)`). A requirement such as
   "evaluate exactly as written" has to be part of the contract for each target; WGSL has no such
   annotation, so on WGSL targets it cannot be required, only tested.
6. **Cost**: operation counts are static; time depends on whether subnormal operands occur (6 to
   26 times as long on this CPU, depending on the candidate) more than on the formula, and on
   whether the branch is compiled as a select. A
   selector would need the input distribution, not only the range, to compare costs.

## Deviations

1. **Mono plant in T.** The pre-registration plants the monotonicity error at an input "whose value
   is below its predecessor's". On T the oracle is 1 for every input (measured: its minimum over T is
   1; argued: `R(q) > 1 - 2^-49` there), so no such input exists. In T the plant used the first input
   (at two thirds of the domain) whose value is *equal to* its predecessor's; the count was exactly 1
   as required. The other domains used the strict rule.
2. **NaN and K1.** A NaN result has no ULP distance. It is counted under K5 and also makes K1 (K1s)
   fail; the maximum ULP column is over non-NaN results. Monotonicity counts treat a comparison with
   NaN as no violation (NaN is caught by K5).
3. **Fallback tie-break.** For CD no τ qualifies, and every τ has one invalid domain and the same
   maxima; the smallest τ was reported. The "smallest maximum ULP distance" of the fallback was taken
   over T, N, V1–V3 (V4's is the same for every τ).
4. **X sample.** The pre-registration says "the #21 sample: 10^6 in `(-2, 0)` and 10^6 in
   `[-2^17, -2]`, seed 1". The earlier study's code drew `2^20` of each with seed 17. This study used
   10^6 of each with seed 1, as written, so the sample is not the earlier study's sample.
5. **Decimal precision.** `110 + 2 ceil(log10(max(q, 1)))` digits, 10 more than pre-registered.
   Seeds not pre-registered: the decimal samples of the domains use seed 5, the E2 subsample seed 6.
6. **E2 generator.** Log-uniform as `exp2(uniform)` in binary64, rounded to binary32, clamped to
   `[2^-126, max]` (`k`) and `[2^-149, max]` (`s`). E1 uses the earlier study's generator with seed 2.
7. **Vector centres.** The `±2^12` ULP neighbourhoods were taken around every located boundary of the
   boundary table (including the absorption and the "up to" boundaries), and around each τ.
8. **Vectors in parts.** Because of the disk space available, the binary vectors (domain part, X
   part, `pg_body` part) were written and run one at a time and deleted afterwards; they are
   regenerated by `run.sh`.
9. **CPU timing domains.** "The same over V1 to V4" was read as one set per domain V1, V2, V3, V4.
   The shuffle uses SplitMix64 seeded with 3 (no random-number crate is a dependency).
10. **Guarded range-switched forms** were measured on Z and X only; on `q >= 0` and NaN the guard
    `q < 0` is false and the guarded form returns the unguarded result (argued; and equal on every
    vector row in Rust and on lavapipe).
11. **Supplementary checks, not pre-registered**: F against F2 bitwise over every positive finite
    binary32 (0 differences, exhaustive; `results/f-vs-f2.json`), and lavapipe's A against the
    factored form on every vector row (`results/gpu-a-factored-*.json`). The Rust cross-check also
    compares the generated `pg_body(q, 1)` with A. It has no recorded planted control (see
    [Negative controls](#negative-controls)).

## Limits

* Only lavapipe was run; WGSL lets an implementation flush subnormals and assume no NaN or infinity,
  and other drivers may rewrite differently. The lavapipe run covers the vectors, not every binary32.
* The CPU is one virtual x86_64 machine; the timings are medians of 7 interleaved runs there and say
  nothing about other CPUs. Whether the compiler vectorised or if-converted the forms was inferred
  from the timings, not read from the machine code.
* The overflow boundaries assume that each event is monotone in `q`; that was checked exhaustively
  near each boundary and on every 256th binary32, not on every binary32.
* E1 and E2 are samples. The selected τ were checked on them, not proven.
* No error bound is proven; every "valid" above is an exhaustive measurement over binary32 inputs of
  the stated domain with numpy's arithmetic, cross-checked against Rust on the vectors.
* `pg_km`'s path was not repeated (its `k` lies inside N, per the earlier study).

## Reproduction

From the repository root, with Python 3 and numpy, Rust 1.97.1 and the crates of
`crates/generated/Cargo.lock` in the cargo cache, and for the GPU step the Vulkan loader and Mesa
lavapipe:

```sh
SCRATCH=/tmp/km-large-q bash research/km-large-q/run.sh python   # about 25 minutes, single thread
SCRATCH=/tmp/km-large-q bash research/km-large-q/run.sh rust:dom rust:x rust:e gpu:dom gpu:x
SCRATCH=/tmp/km-large-q bash research/km-large-q/run.sh time      # about 5 minutes
```

`python` writes `research/km-large-q/results/*.json` and `tables.md`; the sweep keeps per-binade
statistics in `results/segs/`.

## Follow-up: the full `pg_body` path for A, C and CF at τ = 2^24 (2026-12-18)

A stays the default; C and CF (switch at `q = 2^24`) are candidates. Pre-registration
[`research/km-large-q/full-path-prereg.md`](../../research/km-large-q/full-path-prereg.md), results
with every table, the deviations and the limits in
[`research/km-large-q/full-path-results.md`](../../research/km-large-q/full-path-results.md). The
reference is `RN(R(k / s'))` over the reals, `s' = max(s, 1e-4)` as in `pg_body`, computed in Rust
in binary64 and decided exactly near midpoints; cross-checked against the decimal oracle above on
149,764 inputs (0 disagreements; a planted one-ULP change detected).

Facts (exhaustive over the stated walks, sampled on R1 and R2):

* **q alone** (every binary32 `q` from `+0` to `+inf`): CF within 3 ULP, no NaN, no negative result,
  `+0` only at `+inf`, 0 monotonicity violations, 0 among the `2^21` pairs around `2^24`. C within 3
  ULP below `2^64` and `+0` on all of `[2^64, max]`.
* **Full path**, 24 lines (every `k` for 12 values of `s`; every `s` for 12 values of `k`, only every 64th
  bit pattern where `s` is more than `2^16` ULPs below `1e-4` and `s'` is constant), a grid
  over the documented range, and 10^9 random pairs each of the physical and of every input:
  CF's end-to-end distance is at most **3 ULP** wherever `q_f32` is finite, C's wherever
  `q_f32 < 2^64`; A reaches 2,659,188,736. The rounding of `q` moves `RN(R)` by at most 1 ULP
  (normal `q`) and by 0 (zero or subnormal `q`). Every `s < 1e-4` (3,092,363,032 values) gives
  `s' = 1e-4`.
* **Overflow:** `q_f32 = +inf` exactly when `k >= (2^128 - 2^103) s'` or `k = +inf`; there C and CF
  return `+0` (absolute error at most `R(max) = 1.47e-39`, up to 1,048,576 subnormal ULPs) and A
  returns NaN.
* **NaN:** C and CF (both forms) never NaN on the domain; the unselected F arm of the select form is
  NaN exactly when `|q_f32| <= 2^-128` on the domain (`q >= 0` and `-0`; outside it, F is also NaN
  for `-2 < q < -2^-128`).
* **Monotonicity:** C and CF are non-increasing in `k` and non-decreasing in `s` along every line;
  A violates it on every line except those where `q` stays at or below `10^-26` or is constant.
* **Lavapipe** (Mesa 25.2.8, LLVM 20.1.2; 22,372,385 pairs): `q`, C and CF in both forms equal Rust
  bit for bit; A differs on 297,791 pairs, all equal to the factored radicand.
* **Compatibility:** on E1, C and CF change 977,259 of 10^6 outputs of A (up to 7.8e-3 in absolute
  terms); 959,606 move closer to the reference, 10,004 farther, all of the latter where A was within
  4 ULP.
* **Cost** (this CPU, one virtual CPU, medians of 11 runs): C is not distinguished from A on the
  physical inputs; CF `if` costs about 0.4 ns (about 30 %) more per pair outside R2 and 3.5 ns more
  on R2, distinguished from C in 12 of 16 cells; the select form costs 0.2–0.5 ns more again,
  distinguished from `if` in only 7 of 16 cells.

Refuted against the pre-registration: its inference that the relative change of `R` is strictly
smaller than that of `q`; the measured ratio reaches 1.000000060 (second order at large `q`). The
pre-registered bound with its `2^-20` slack holds.

Inferences (argued, not proven): since every finite `q_f32` is a binary32 `q`, the exhaustive
sweep in `q` gives CF's reflectance step at most 3 ULP for every `(k, s)` with a finite `q_f32`;
with the rounding of `q` at most 1 ULP (itself measured and sketched, not proven), the end-to-end distance is at most 4 there. Nothing is
claimed for other GPUs or drivers. The Rust tests are ignored by default and read the vectors named by
`KM_LARGE_Q_VECTORS` (see the head of each test file). In the logs under `results/`, the absolute
scratch paths were replaced by `$SCRATCH`, and `$SCRATCH/vec/` reflects the layout used during the
run (`results/README.md`). Times measured: sweep 1,341 s (T 209, N 552,
V1 211, V2 21, V3 319, V4 29), every other numpy phase under one minute.
