# Results: the full `pg_body` path `(k, s)` for A, C and CF at τ = 2^24

Pre-registration: [`full-path-prereg.md`](full-path-prereg.md), SHA-256
`28f77529b4c4d94d0585c4fcb694004cd8531d19b81f870e51a3efca9b66b52a`, recorded at 2026-12-18 02:36 UTC
before any harness code ran; not edited afterwards. Departures are under [Deviations](#deviations).
Nothing in `crates/generated/src`, the manifests, the vectors, the Lean models, `check.sh` or any
default changed. A stays the default; this is research code only.

How each statement is established:

* **exhaustive**: every input of the stated walk was evaluated and compared with the reference;
* **sampled**: a stated sample; nothing is claimed beyond it;
* **argued**: a short mathematical argument, not machine-checked;
* **measured here**: a timing or a target behaviour on this machine and driver only.

No error bound is proven.

## Environment

| Item | Value |
|---|---|
| Baseline | branch `research/km-large-q` at `7e5fb7c` |
| Rust | rustc 1.97.1 (8bab26f4f 2026-07-14), `--release`, x86_64, default target features, 3 threads |
| Python, numpy | 3.13.18, 2.5.3 (`python3 -I`, `MALLOC_ARENA_MAX=2`) |
| wgpu | 30.0.2 (the crate's `gpu-test` feature) |
| Vulkan | libvulkan1 1.3.275.0-1build1; mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5; `LP_NUM_THREADS=3` |
| Adapter | `llvmpipe (LLVM 20.1.2, 256 bits)`, driver `llvmpipe`, driver info `Mesa 25.2.8-0ubuntu0.24.04.5 (LLVM 20.1.2)`, backend Vulkan |
| CPU | `Intel(R) Xeon(R) Processor @ 2.10GHz` (virtual machine, 4 vCPU), Linux 6.18 |

The GPU result covers this lavapipe only. No hardware GPU and no other driver was run.

## Files

* `crates/generated/tests/km_full_path.rs`: reference, sweeps, controls, edge table, compatibility.
* `crates/generated/tests/km_full_path_gpu.rs`: the GPU comparison (`--features gpu-test`).
* `crates/generated/tests/km_full_path_time.rs`: the CPU timing.
* `research/km-large-q/full_path.py`: the independent decimal check of the reference.
* `research/km-large-q/full_path_time.py`: applies the timing rule of H8.
* `research/km-large-q/results/full-path/`: `sweeps.md` (every set, every candidate, with the
  locations of the maxima), `decimal.json`, `edge-compat-floor.log`, `gpu.log`, `cpu-time.tsv`,
  `cpu-time-run2.log`, `cpu-time-verdicts.md`.

Reproduction (from `crates/generated`, `CARGO_TARGET_DIR` anywhere; `$SCRATCH` any directory):

```sh
KM_FULL_PATH_OUT=$SCRATCH/sweeps.md KM_FULL_PATH_SAMPLE=$SCRATCH/sample.txt \
  cargo +1.97.1 test --release --locked --offline --test km_full_path full_path_sweeps -- --ignored --nocapture  # 29 min, 3 threads
python3 -I ../../research/km-large-q/full_path.py $SCRATCH/sample.txt OUT.json
(cd ../../research/km-large-q && python3 -I measure.py $SCRATCH/m vectors $SCRATCH/v e)
KM_FULL_PATH_E=$SCRATCH/v.e cargo +1.97.1 test --release --locked --offline --test km_full_path -- --ignored --nocapture floor_classes edge_table compatibility_e
KM_FULL_PATH_TIMING=$SCRATCH/time.tsv cargo +1.97.1 test --release --locked --offline --test km_full_path_time -- --ignored --nocapture --test-threads 1
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json cargo +1.97.1 test --release --locked --offline \
  --features gpu-test --test km_full_path_gpu -- --ignored --nocapture
```

## Checks of the reference and negative controls

| Check | Expected | Result |
|---|---|---|
| Decimal oracle (measure.py's `decimal_rn`, original form, 110 + 2 ceil(log10 q) digits, exact rational `q`) on 100,000 sampled inputs (seed 21), all 324 printed maxima, and 49,440 inputs that Rust decided exactly | 0 disagreements | **0 of 149,764** (139,169 through the decimal value, 10,595 special: `k = 0`, `s' = +inf` or `k = +inf`) |
| Planted change in the decimal check (one Rust value moved one ULP) | detected | detected |
| Exact comparison: `R(1/4) = 1/2` compares equal, below the upper and above the lower neighbour and midpoint | as stated | holds (`exact_comparison_known_values`, not ignored) |
| Reference as a candidate, every set | distance 0 everywhere, 0 monotonicity violations | 0 and 0 in every set |
| Planted 1-ULP error (reference moved toward zero at `k = 1`, `s = 3`, L_k) | exactly one input at distance 1 | 2,139,095,041 at 0, 1 at 1 |
| Planted reversal (reference of `k = 2` and its successor swapped, `s = 3`) | exactly 1 violation | 1, at `k = 0x40000001` (the pair's second element) |
| Known counterexample `pg_body(9.350367546081543, 2.733606015681289e-5)` | `-0.0078125` | holds (existing test `counterexample`) |
| A against the generated `pg_body` | equal on every input | 0 differences in every set |
| Rust `q` and A against numpy on E1, E2 | equal | 0 differences |
| GPU planted column (`q + 2.0001` in C) | differs | 4,422,509 differences |

Exactly decided in Rust (binary64 within a relative `2^-44` of a midpoint): 68,728 inputs over all
sets; per set in `sweeps.md`.

Every non-NaN binary32 `s` below `L = 0x38d1b717` (3,092,363,032 values, `-inf`, `-0`, `+0` and
subnormals included) gives `s' = L`, and every `s >= L` is unchanged (**exhaustive**,
`floor_classes`). So the line `s = 1e-5` stands for every `s < L`; its results equal those of
`s = L` input by input (identical counts in `sweeps.md`).

## H1: q alone (L_k at s = 1: every binary32 q from +0 to +inf, and -0; exhaustive)

| cand | max d (finite q) | hist 0, 1, 2, 3, 4, >4 | NaN | negative | zero at finite q | monotonicity violations | in ±2^20 ULPs of 2^24 |
|---|---|---|---|---|---|---|---|
| A | 2,659,188,736 | 947777404, 113130881, 6426617, 3578436, 2270420, 1065911283 | 1 (`+inf`) | 540,762,615 | 430,652,341 | 25,338,280 | 458,888 |
| C | 520,093,696 | 1328006480, 259524460, 14685101, 8089, 0, 536870912 | 0 | 0 | 536,870,912 | 0 | 0 |
| CF (if = select) | **3** | 1859528480, 264978955, 14579518, 8089, 0, 0 | 0 | 0 | 0 | **0** | **0** |

* **Confirmed.** CF is within 3 ULP of `RN(R(q))` on every non-negative binary32 `q` (subnormal ULPs
  where the reference is subnormal), never NaN, never negative, `+0` only at `q = +inf` (where
  `RN(R) = +0`), and non-increasing over every consecutive pair, the switch included.
* C's 536,870,912 results above 4 ULP are exactly its zeros at the finite `q >= 2^64`; its
  histogram has 0 at distance 4, so C is within 3 ULP on `[0, 2^64)`.
* A's monotonicity count equals the earlier study's union count (25,338,280), an independent
  reproduction.

## H2–H6: the full path

Sets of the pre-registration, every one **exhaustive over its walk** (L_k, L_s, G) or **sampled**
(R1, R2). `d_e` end to end, `d_r` reflectance step, `d_q` the rounding of `q` alone (see the
pre-registration). "C (q < 2^64)" is C's maximum over the inputs with `q_f32 < 2^64`, read from the
histograms: in every set C's count above 4 ULP equals its count of `q_f32 >= 2^64` with `k` finite,
and its count at 4 is 0.

| set | inputs | q = +inf | q >= 2^24 | CF d_e max (finite q) | CF d_r max | C d_e max (q < 2^64) | A d_e max | d_q max (normal q) | A mono |
|---|---|---|---|---|---|---|---|---|---|
| L_k s = 1e-5 (= every s < L) | 2,139,095,042 | 112,085,226 | 984,500,458 | 3 | 3 | 3 | 2,659,188,736 | 1 | 21,363,437 |
| L_k s = L | 2,139,095,042 | 112,085,226 | 984,500,458 | 3 | 3 | 3 | 2,659,188,736 | 1 | 21,363,437 |
| L_k s = nextup(L) | 2,139,095,042 | 112,085,225 | 984,500,457 | 3 | 3 | 3 | 2,659,188,736 | 1 | 21,363,365 |
| L_k s = 1e-3 | 2,139,095,042 | 83,684,754 | 956,099,986 | 3 | 3 | 3 | 2,659,188,736 | 1 | 24,780,741 |
| L_k s = 0.1 | 2,139,095,042 | 28,521,268 | 900,936,500 | 3 | 3 | 3 | 2,659,188,736 | 1 | 21,114,623 |
| L_k s = 1 | 2,139,095,042 | 1 | 872,415,233 | 3 | 3 | 3 | 2,659,188,736 | 0 | 25,338,280 |
| L_k s = 3 | 2,139,095,042 | 1 | 859,832,321 | 3 | 3 | 3 | 2,659,188,736 | 1 | 21,002,020 |
| L_k s = 10 | 2,139,095,042 | 1 | 845,152,257 | 3 | 3 | 3 | 2,659,188,736 | 1 | 22,057,374 |
| L_k s = 2^20 | 2,139,095,042 | 1 | 704,643,073 | 3 | 3 | 3 | 2,659,188,736 | 0 | 25,338,280 |
| L_k s = 2^64 | 2,139,095,042 | 1 | 335,544,321 | 3 | 3 | 3 | 1,929,375,743 | 0 | 25,338,280 |
| L_k s = max | 2,139,095,042 | 1 | 1 | 3 | 2 | 3 | 6 | 1 | 5,557,919 |
| L_k s = +inf | 2,139,095,041 (+1 NaN `q`) | 0 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| L_s k = +0 | 1,234,209,737 | 0 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| L_s k = 2^-149 | 1,234,209,737 | 0 | 0 | 0 | 0 | 0 | 0 | — | 0 |
| L_s k = 1e-30 | 1,234,209,737 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| L_s k = 1e-3 | 1,234,209,737 | 0 | 0 | 3 | 3 | 3 | 336 | 1 | 9,622,105 |
| L_s k = 0.5 | 1,234,209,737 | 0 | 0 | 3 | 3 | 3 | 964,685,825 | 1 | 16,390,562 |
| L_s k = 1 | 1,234,209,737 | 0 | 0 | 3 | 3 | 3 | 1,924,463,059 | 1 | 16,699,657 |
| L_s k = 9.350367546081543 | 1,234,209,737 | 0 | 0 | 3 | 3 | 3 | 1,924,465,896 | 1 | 18,287,193 |
| L_s k = 10 | 1,234,209,737 | 0 | 0 | 3 | 3 | 3 | 1,924,465,897 | 1 | 18,585,674 |
| L_s k = 1e20 | 1,234,209,737 | 0 | 515,769,525 | 3 | 3 | 3 | 2,659,188,736 | 1 | 23,427,658 |
| L_s k = 3.4e34 | 1,234,209,737 | 0 | 920,786,516 | 3 | 3 | 3 | 2,659,188,736 | 1 | 21,863,760 |
| L_s k = max | 1,234,209,737 | 160,467,912 | 1,032,883,144 | 3 | 3 | 3 | 2,659,188,736 | 1 | 16,262,399 |
| L_s k = +inf | 1,234,209,736 (+1 NaN `q`) | all | all | — | 0 | — | (all NaN) | — | 0 |
| G (documented range) | 1,498,290,885 | 0 | 0 | 3 | 3 | 3 | 1,924,462,021 | 1 | (no order) |
| R1 (10^9, physical) | 1,000,000,000 | 0 | 0 | 3 | 3 | 3 | 1,924,465,897 | 1 | (no order) |
| R2 (10^9, everything) | 1,000,000,000 | 38,563,222 | 385,635,662 | 3 | 3 | 3 | 2,659,188,734 | 1 | (no order) |

Over every set: CF (both forms, bitwise equal on every input) has 0 NaN, 0 negative results, 0 zeros
at a finite `q_f32`, and 0 monotonicity violations; C has 0 NaN, 0 negative results and 0
monotonicity violations; CF's `if` and select forms differ on 0 inputs.

### H2 (end to end, finite q_f32)

**Confirmed, with a smaller maximum than predicted:** CF's `d_e` is at most 3 on every input with a
finite `q_f32` (predicted at most 4), and `d_r` at most 3. C is the same wherever `q_f32 < 2^64`. In
the documented range (G, R1) C and CF coincide (`q < 10^5 < 2^24`), with `d_e` at most 3.

Argued, for every input of the domain (not only the swept ones): every finite `q_f32` is a
non-negative binary32, so H1's exhaustive sweep gives `d_r <= 3` for CF on every `(k, s)` with a
finite `q_f32`. With `d_q <= 1` (H3, argued below and measured), the ordered-index distance gives
`d_e <= d_r + d_q <= 4`. The measured maximum is 3; whether 4 is reachable was not determined.

### H3 (the rounding of q)

* `d_q <= 1` on every input with a normal finite `q_f32` in every set; `d_q = 0` on every input with
  a zero or subnormal `q_f32` (**exhaustive** on L_k, L_s, G; **sampled** on R1, R2). Argued for
  the latter: both `q_f32` and `q_real` are then below `2^-126`, where `RN(R) = 1`.
* The pre-registered bound `|ρ_R| <= κ_max |ρ_q| (1 + 2^-20)` holds on every one of about
  2.77·10^10 inputs where it was evaluated (27,740,009,114) (0 violations in every set). The largest ratio
  `|ρ_R| / (κ_max |ρ_q|)` is 1.000000060 (for example at `k = 0x41200000`, `s = 0x391ffb89`).
* **Refuted as written:** the pre-registration's consequence "`|ρ_R| < |ρ_q|`". The largest
  `|ρ_R| / |ρ_q|` is **1.000000060** (L_k at `s = 1e-3`, 0.1, `nextup(L)`; L_s at `k = 1e20`, 3.4e34,
  max; R2), not below 1. Argued cause: `κ` bounds the ratio of *logarithmic* changes; the ratio of
  relative changes is `κ (1 + O(|ρ_q|))`, and with `κ → 1` at large `q` the second-order term
  (about `2^-24`) shows. The largest `|ρ_q|` printed is `5.960465e-8` (L_k at `s = 2^20` and
  `2^64`, one input each, where the real quotient lies just below `2^-126` and rounds up to it);
  `2^-24 = 5.9604645e-8`, so the printed precision does not separate the two.
* The step `d_q <= 1` itself is argued from `|ρ_R| <= 2^-24 (1 + O(2^-24))`: two reals that close
  round to the same or adjacent binary32 values, including across a binade boundary and for
  subnormal results. The argument is a sketch at the `2^-48` level, not a proof; the measured
  maximum is 1.

### H4 (overflow)

**Confirmed.** In every set, `q_f32 = +inf` exactly when `k >= (2^128 - 2^103) s'` or `k = +inf`
(0 mismatches; the threshold is exact in binary64). There C and CF return `+0` on every input, and A
returns NaN on every input (`(1 + inf) - sqrt(inf)`). With `k` finite the largest real reflectance
at those inputs is `1.4693679e-39` (`R(max)`), which is C's and CF's largest absolute error there;
in ULP it is 1,048,576 subnormal ULPs (`d_e` "all" of CF in L_k `s < L`, L_s `k = max`, R2). The
earlier study's E2 maximum (1,048,546) is of the same kind.

### H5 (NaN-freedom)

**Confirmed** on every input of every set: C, CF `if` and CF select never return NaN (A: NaN exactly
at `q_f32 = +inf`). In the select form the unselected F arm is NaN exactly when
`|q_f32| <= 2^-128` (bits `<= 0x00200000`, `±0` included; 0 NaN outside that set on the domain;
negative `q` in `(-2, -2^-128)`, outside the domain, also gives NaN), and the C arm is
never NaN. On the full path that F-arm NaN occurs whenever `k` is small against `s'`, e.g. on every
input of L_s at `k = +0` and `k = 2^-149`, and on all of L_k at `s = +inf` (`q = 0`).

Outside the domain (edge table, `edge-compat-floor.log`): a NaN `k` or `s` gives NaN in every form;
`k = s = +inf` gives NaN in every form (`q = inf/inf`); `k < 0` gives NaN for `q` in `(-2, 0)` and,
for C and CF, `+inf` for `q = -10^4` (`1 / (-9999 + 9999)`), not NaN. The guarded forms of the
earlier study cover `q < 0`; they were not part of this study.

### H6 (monotonicity)

**Confirmed.** C and CF: 0 violations over every consecutive pair of every L_k walk (in `k`,
non-increasing) and every L_s walk (in `s`, non-decreasing), including the 2^21 pairs around
`q = 2^24` at `s = 1` and the pairs where `q_f32` reaches `+inf`. A has violations on every walk
except those where `q_f32` stays at or below `10^-26` (L_s at `k = +0`, `2^-149`, `1e-30`) or is
constant (L_k at `s = +inf`, L_s at `k = +inf`); on L_k at `s = 3` the first is at `k = 0x34400001`
(`q` about `6.0e-8`); 458,888 lie within `2^20` ULPs of `2^24` at `s = 1`.
The L_s walks take every 64th bit pattern below `L - 2^16`, where `s'` is constant; the claim there
is about the walk, and the floor check shows that the skipped `s` give the same `q`.

## H7: CPU and lavapipe (the GPU set: 22,372,385 pairs; this driver only)

| column | G thinned (21,282,745) | near `2^24 s'` (32,772) | near overflow (8,193) | R2's distribution (1,048,576) | edge (99) |
|---|---|---|---|---|---|
| `q` | 0 | 0 | 0 | 0 | 0 |
| A (generated WGSL `pg_body`) | 284,966 | 9 | 0 | 12,807 | 9 |
| C | 0 | 0 | 0 | 0 | 0 |
| CF `if` | 0 | 0 | 0 | 0 | 0 |
| CF `select` | 0 | 0 | 0 | 0 | 0 |
| arm C, arm F (both evaluated) | 0 | 0 | 0 | 0 | 0 |
| C planted (control) | 4,305,867 | 0 | 0 | 116,640 | 2 |

Differences in bits from Rust (NaN compared as NaN; 0 NaN-payload differences in every cell).
**Confirmed:** lavapipe's quotient `k / select(s, 0.0001, s < 0.0001)` and C and CF in both forms
equal Rust bit for bit on every pair, and the NaN arms occur on the same inputs (C arm 32, F arm
98,050, CPU and GPU alike; on lavapipe the NaN of the unselected arm changed no selected result).
All 297,791 differences of A equal the factored form `(1 + q) - sqrt(q*(q + 2))` evaluated on the
same `q`, as in the earlier study. Nothing here says what another driver or a hardware GPU does:
WGSL permits a flush to zero, a non-correctly-rounded division (2.5 ULP) and the assumption that no
value is NaN or infinite, under which the select form's NaN arm may be used.

## H8: cost

Static operation counts per input, the `q` step included (`q`: 1 compare, 1 select, 1 division):

| form | `+`/`-` | `*` | `/` | `sqrt` | compare | select |
|---|---|---|---|---|---|---|
| A | 3 | 2 | 1 | 1 | 1 | 1 |
| C | 3 | 1 | 2 | 1 | 1 | 1 |
| CF `if`, `q < 2^24` (C side) | 3 | 1 | 2 | 1 | 2 | 1 + branch |
| CF `if`, `q >= 2^24` (F side) | 3 | 0 | 4 | 1 | 2 | 1 + branch |
| CF select (both sides) | 6 | 1 | 5 | 2 | 2 | 2 |

Rust release timing, ns per pair, median of 11 interleaved runs (min–max), measured here; the whole
measurement ran twice in each of two processes (`cpu-time.tsv`, `cpu-time-run2.log`). Shown: the
first process, repetition 0 and 1.

| form | R1 | R2 | q >= 2^24 | R1 sorted by q |
|---|---|---|---|---|
| A (`pg_body`) | 1.42 (1.28–3.73); 1.31 (1.23–1.57) | 6.12 (5.99–7.39); 6.15 (5.98–6.53) | 1.35 (1.31–1.60); 1.34 (1.28–1.64) | 1.39 (1.29–1.61); 1.33 (1.27–1.55) |
| C | 1.41 (1.29–1.73); 1.34 (1.28–1.61) | 4.35 (4.28–5.17); 4.39 (4.31–4.98) | 1.40 (1.31–2.24); 1.39 (1.32–1.62) | 1.37 (1.27–1.67); 1.41 (1.28–1.64) |
| CF `if` | 1.83 (1.70–2.04); 1.77 (1.65–1.96) | 7.88 (7.82–9.06); 7.97 (7.81–8.66) | 1.81 (1.71–2.12); 1.80 (1.68–1.94) | 1.82 (1.71–1.95); 1.78 (1.69–1.93) |
| CF select | 2.07 (1.99–2.34); 2.03 (1.96–2.18) | 8.39 (8.24–9.43); 8.43 (8.24–10.31) | 2.07 (2.00–2.31); 2.06 (2.00–2.21) | 2.06 (2.00–2.30); 2.04 (1.98–2.18) |

Under the pre-registered rule (`cpu-time-verdicts.md`, 16 cells per comparison over both processes):

* C against A: not distinguished on R1, `q >= 2^24` and sorted R1 (every cell; medians within
  0.081 ns); on R2 C's median is 1.67–1.77 ns lower in every cell, distinguished in 2 of 4.
* CF `if` against C: medians 0.37–0.46 ns higher (about 30 %) outside R2 and 3.5 ns higher on R2;
  distinguished in 12 of 16 cells.
* CF select against CF `if`: medians 0.23–0.51 ns higher; distinguished in 7 of 16 cells.
* Sorted and unsorted R1 give medians within 0.07 ns of each other for every form (no sign of branch
  misprediction on this CPU; R1's `q` never reaches `2^24`, so CF's branch goes one way there; the
  machine code was not inspected).
* R2 (random bit patterns: subnormal operands and results, infinities) is slower for every form;
  CF's extra time there is consistent with the F side's subnormal `r = 1/q` at large `q` seen in the
  earlier study (an inference).

## H9: compatibility with A (E1, E2 of the earlier study)

| sample | candidate | outputs changed vs A | of those, dist to A: 1, 2, 3, 4, >4 ULP | max dist to A | max abs change | closer to `E` / equal / farther |
|---|---|---|---|---|---|---|
| E1 (10^6) | C = CF | **977,259** (97.7 %) | 40617, 26731, 17812, 13366, 878733 | 1,924,461,594 | 7.818e-3 | 959,606 / 7,649 / 10,004 |
| E2 (1,000,004) | C | 544,457 (26,620 where A is NaN) | 101939, 24294, 5925, 1273, 384406 | 2,139,095,040 | inf (A = -inf) | 415,372 / 19,792 / 82,673 |
| E2 | CF | 544,457 (26,620 where A is NaN) | 101939, 24294, 5925, 1273, 384406 | 2,659,177,404 | inf (A = -inf) | 415,372 / 19,792 / 82,673 |

* CF equals C on every E1 pair (its `q` stays below `2^24`); on E2 they differ on 167,303 pairs.
* **Confirmed:** no changed output is farther from `E` than A's where A's `d_e > 4` (0 in E1 and E2).
  The farther ones (10,004 in E1) are all inputs where A was within 4 ULP and the candidate is
  within 3.
* In E1 the `[2^29, 2^30)` and `[2^30, 2^31)` bins (323,642 and 1,714 changes) have the sizes of
  A's zero and negative results on E1 in the earlier study (323,642 and 1,714); that they are the
  same inputs is an inference from the counts.

## Deviations

Dated 2026-12-18, all after the pre-registration was fixed.

1. **Harness fix before the first measurement.** The unit test first expected `R(1/4) = 1/2` to need
   an exact decision; it lies on the grid, not near a midpoint, so the expectation was wrong and was
   changed to the midpoint comparisons. The reference code was not changed.
2. **Sampling for the decimal check in two stages.** The Rust sweep wrote every input whose hash
   (seed `21 + set`) is 0 modulo `2^18` (167,162 inputs), and `full_path.py` chose 100,000 of them
   with seed 21. The exactly decided inputs written were capped at 4,096 per chunk of `2^20`
   inputs: 49,440 of the 68,728 were checked with the decimal oracle, not all.
3. **"Printed inputs"** for the decimal check are the locations of the maxima of A, C, CF `if` and CF
   select in every set (324), the inputs printed in `sweeps.md`.
4. **H3's consequence "`|ρ_R| < |ρ_q|`"** was a wrong inference in the pre-registration (second order
   ignored); reported as refuted above, not reworded.
5. **Timing run twice.** The timing test was run a second time to capture its first output line
   (the count of `q >= 2^24`, 4,194,304 of 4,194,304), which the first run's log did not keep; both
   runs are reported.
6. **`LP_NUM_THREADS=3`** for lavapipe (the thread limit of this environment), not pre-registered.
7. **Concurrency.** The run of `floor_classes`, `edge_table` and `compatibility_e` (3 s, results do
   not depend on time) overlapped another session's cargo job. The timing and the GPU run started
   only when no other cargo, lake or lean process was visible. During the main sweep the kernel
   reported killing a process for lack of memory; the sweep completed and reported every set; which
   process was killed was not determined.
8. **Timing inputs.** Seeds 31, 32, 33 for the timing sets were not pre-registered. The set "R1
   sorted by q" was meant to expose CF's branch, but R1's `q` stays below `2^24`, so it does not.
9. **CPU.** This machine reports `@ 2.10GHz`; the earlier study's reported `@ 2.30GHz`. Times are not
   compared across the two studies.

## Limits

* No error bound is proven. "At most 3 ULP" is exhaustive over the binary32 `q` (H1) and over the
  stated walks, and sampled on R1, R2; the extension to every `(k, s)` is the argument under H2.
* The L_s walks skip 63 of 64 bit patterns below `L - 2^16`; G is a grid, R1 and R2 samples. The full
  2^64 input pairs were not enumerated.
* The reference is binary64 decided exactly near midpoints; it was cross-checked against the decimal
  oracle on 149,764 inputs, not on every input.
* GPU: one software driver (lavapipe, Mesa 25.2.8, LLVM 20.1.2) on 22,372,385 pairs. Nothing is
  claimed for hardware GPUs or other drivers.
* Timings: one virtual CPU, two processes, medians of 11 runs; the noise (min–max up to 4.0 ns in a
  cell, A on R2) is comparable to or larger than the differences between C and A and between the
  select and `if` forms of CF; CF `if` against C is distinguished in 12 of 16 cells.
* Compatibility is counted on E1 and E2 only. Changing the default would also change the vectors of
  the existing tests (`body_matches_reading`, the Lean model and its vectors); those were not run
  against a candidate.
