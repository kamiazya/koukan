# Research: the subnormal floor of the damped water step

Status: research draft. No production code, default or generated file is changed. The
measurements live in `crates/generated/tests/water_floor.rs`; every test there is `#[ignore]`
and runs only on request.

Subject: the generated `water_tick` (`crates/generated/src/water.rs`), 128 × 128 binary32 cells,
`before[k] = ((((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]) * 0.5 - before[k]) * keep[k]` at
every interior cell, border cells not written, the caller swaps `now` and `before`. The original
`GridWater::tick` computes the same expression in the same order (claim
`program_matches_original_step`), so everything below is about the original too.

The reported behaviour: with `keep = 0.97`, a field started from a unit spike does not reach zero
in binary32; it stays at subnormal values, and a step on such a field was observed to be much
slower than an early step (one run, one CPU: about 75× per step).

## 1. Pre-registration

Written before any measurement in this document was taken. Changes made after the first
measurement are listed in section 6, not edited in here. This section was committed together with
the results, so its order cannot be checked from git.

### Definitions

- A *step* is one call of the step function followed by the caller's swap. The *state* after
  step t is the pair (`now`, `before`) after the swap; step 0 is the start.
- *Start "spike(n, a)"*: an n × n grid, `now[(n/2)·n + n/2] = a`, everything else 0, `keep = 0.97`
  (binary32) on every interior cell and 0 on the border (the border is never written, so its
  factor does not matter).
- *Floor reached at step μ*: the rounded map, iterated on the state, is periodic from step μ on:
  the state at μ + λ equals the state at μ bit for bit, λ ≥ 1 the least such period. Found with
  Brent's algorithm comparing the full state bit for bit (no hashes), then μ by two cursors λ
  steps apart.
- *Subnormal entry t_sub*: the first step at which every height of `now` and `before` is zero or
  subnormal (|h| < 2^-126).
- *Changed heights*: over the harness of `generated_follows_original_grid` (both grids, 1200
  steps each, the same drops), the number of (step, cell) heights of `now` whose bits differ from
  the original `GridWater`'s. This is the compatibility number: 0 means the existing test still
  passes unchanged.
- *FTZ emulation*: every input of every operation, and every result, that is nonzero with
  |x| < 2^-126 is replaced by a zero of the same sign (DAZ and FTZ). An emulation, not a GPU.

### Hypotheses and refutation conditions

H1. Fixed points of the damping. For a positive subnormal x = k·2^-149 (1 ≤ k < 2^23),
`x * 0.97f32 == x` exactly when k ≤ 16; no normal x satisfies it. The same set for negative x.
For the original's leaf factor `0.97 * 0.6` (binary32) the set is k = 1 only.
Refuted if the exhaustive scan over all 2^32 bit patterns finds any other set.

H2. Slowdown. Per-step time of `water_tick` (release, rustc 1.97.1):
- H2a: the issue's comparison (steps 1–1000 from spike(128, 1) against steps 11001–12000) gives a
  median ratio within a factor 2 of 75, i.e. in [37.5, 150]. Refuted outside.
- H2b: the controlled comparison (the step-11000 state against the same state multiplied by 2^120,
  so the same nonzero pattern with normal values) gives a median ratio of at least 10. Refuted
  below 10.
- H2c: a zero field and the normal control cost the same within 25 % (zeros are not slow).
  Refuted outside.

H3. Floor of the rounded map.
- H3a: spike(128, 1) under `water_tick` is periodic from some μ ≤ 10^6 with a nonzero state on the
  cycle, every value of which is subnormal; λ > 1. Refuted if the state becomes all zero, or if
  a cycle value is normal. Undecided if no period is found within 10^6 steps.
- H3b: for n ∈ {8, 16, 32, 64, 128} and a ∈ {1, 2^-64, 2^-120, 2^-140}, the same holds (a
  nonzero subnormal cycle) within 2^18 steps (the same expression, run by a copy of the original
  with side n; for n = 128 it must agree with `water_tick`). Refuted per configuration that
  reaches zero or cycles at a normal value. No prediction is made about how λ or μ depend on n or a.
- H3c: under FTZ emulation, spike(128, 1) also ends in a nonzero cycle (the issue reported about
  4,900 cells near 9e-38), and its cycle differs from the IEEE cycle. Refuted if it reaches zero.

H4. Cut-off alternatives, as variants of the step written in the test file (not in `src/`):
`r = (around * 0.5 - old) * keep`, then
- V-eps(ε): `r = ±0` (sign of r) if |r| < ε, for ε ∈ {2^-126, 2^-100, 1e-20};
- V-damp: `r = ±0` if r == (around * 0.5 - old) and keep < 1 and r ≠ 0, i.e. exactly where the
  rounded damping did not move the value;
- V-none: the expression as it is (the current code).
- H4a: every variant except V-none reaches all zero from spike(128, 1), and the step at which it
  does is non-increasing in ε (V-damp not ordered). Refuted if one does not reach zero within 10^6
  steps.
- H4b: changed heights over the 1200-step harness. Prediction: V-none 0; each other variant > 0,
  because a drop's wave front passes through the subnormal range within the horizon. Refuted for
  any variant that gives 0 (that variant would be bit-compatible with the existing test).
- H4c: the largest absolute height difference of any variant against the original over the
  horizon is at most 1e-15 (invisible). Refuted above.
- H4d: per-step cost of each variant on a normal field is within 20 % of an identically compiled
  copy of the current expression. Refuted above 20 %.

### Measurement protocol

- `cargo +1.97.1 test --release --test water_floor -- --ignored --nocapture --test-threads=1`.
- Timing only when `pgrep -fa 'lake|cargo|lean'` shows no other build or test. One machine;
  `lscpu` is recorded; no CPU pinning or frequency control is available (a KVM guest).
- A block is B = 1000 steps started from a saved state (cloned before each block, so every
  repetition does the same work). All blocks of one comparison are interleaved: 1 discarded
  warm-up round, then R = 9 rounds, the block order rotated by one every round. Reported: median,
  minimum and maximum of ns per step; ratios are computed per round and their median, minimum and
  maximum reported.
- Exact-state cycle detection, no hashing; step limits as stated above.
- Negative controls, each must pass or the measurement it guards is void:
  - NC1 (cycle detector): on a synthetic map with a planted tail μ and cycle λ (several pairs,
    including λ = 1 and μ = 0) the detector returns exactly (μ, λ); on the grid with `keep = 0`
    it reports a zero fixed point.
  - NC2 (timing): a block that runs the step twice per step reads as a median ratio in
    [1.6, 2.4] against the plain block.
  - NC3 (changed heights): a variant identical to the current expression gives 0; a variant that
    moves one height by 1 ULP at one step gives ≥ 1.
- GPU: only if `--features gpu-test` builds and runs here on lavapipe; otherwise not attempted, and
  nothing is claimed for any GPU.

## 2. Environment

- One machine: a KVM guest, 4 vCPUs, `lscpu` model name "Intel(R) Xeon(R) Processor @ 2.10GHz",
  family 6, model 207, stepping 2 (AVX-512 present), L2 8 MiB in total (4 instances). No pinning, no frequency
  control. Linux 6.18, x86_64-unknown-linux-gnu.
- rustc 1.97.1, `cargo +1.97.1 test --release --locked --offline` (the crate's release profile).
- Base commit: main at `092d1b1`.
- Every timing run started with no other `cargo`, `lake` or `lean` process (checked with `pgrep`);
  load average 0.24 to 0.52 during them.
- No GPU was run (section 6).

## 3. Results

All numbers below are from `crates/generated/tests/water_floor.rs`, run as stated in section 1.
Section 4 compares them with the pre-registration.

### 3.1 Reproduction of the issue's run (`reproduce_issue_table`)

spike(128, 1) under `water_tick`. Heights are of `now`; the spike only ever reaches the 7,938
interior cells of one parity per step.

| step | largest \|h\| | nonzero | of which subnormal |
|---|---|---|---|
| 1000 | 1.03e-8 | 7938 | 0 |
| 3000 | 8.71e-22 | 7938 | 0 |
| 5000 | 5.17e-35 | 7938 | 4 |
| 5500 | 1.97e-38 | 7938 | 7845 |
| 6000 | 8.45e-42 (6033 × 2^-149) | 7935 | 7935 |
| 6500 | 25 × 2^-149 | 7477 | 7477 |
| 8000 | 26 × 2^-149 | 7428 | 7428 |
| 10000 | 24 × 2^-149 | 7453 | 7453 |
| 12000 | 21 × 2^-149 | 7431 | 7431 |
| 1,000,000 | 21 × 2^-149 | 7428 | 7428 |

This agrees with the issue's table (21–26 × 2^-149, about 7,430–7,477 nonzero cells).

### 3.2 Fixed points of the damping (H1, `h1_fixed_points_of_the_damping`)

Exhaustive over all 2^32 bit patterns, `(x * d).to_bits() == x.to_bits()`, zeros and NaNs excluded:

| factor d (binary32) | positive subnormal k·2^-149 fixed | negative set | normal x fixed |
|---|---|---|---|
| 0.97 (`DAMP`, bits 3f7851ec) | k = 1..16, contiguous | the same | none |
| 0.97 · 0.6 = 0.582 (under a leaf, bits 3f14fdf4) | k = 1 | the same | none |
| 0.97585744 (`GridWater::physical(1.0, Ripples::new(0.225), 128)`, bits 3f79d1cb) | k = 1..20, contiguous | the same | none |

(Both infinities are also fixed, trivially.)

### 3.3 Per-step cost (H2, NC2, `h2_step_cost`)

`water_tick`, blocks of 1000 steps (NC2: 2000) from a saved state, 9 interleaved rounds after one
warm-up round. ns per step:

| block | median | min | max | subnormal heights at start → end |
|---|---|---|---|---|
| early: steps 1–1000 from spike(128, 1) | 5,597 | 5,551 | 5,732 | 0 → 0 |
| late: steps 11001–12000 | 373,500 | 370,929 | 383,708 | 7453 → 7431 |
| control: late state × 2^120 | 5,616 | 5,439 | 5,826 | 0 → 0 |
| control: late state × 2^140 | 5,663 | 5,510 | 6,743 | 0 → 0 |
| control: zero field | 5,711 | 5,524 | 6,018 | 0 → 0 |
| NC2: late state × 2^120, 2000 steps | 5,574 | 5,528 | 5,904 | 0 → 0 |

Ratios, computed per round (median, min–max of the 9 rounds), in three separate processes:

| ratio | run 1 | run 2 | run 3 |
|---|---|---|---|
| H2a late / early | 66.5 (65.2–69.1) | 68.0 (49.0–74.1) | 68.2 (60.4–77.8) |
| H2b late / (late × 2^120) | 66.7 (64.1–68.8) | 66.8 (49.9–69.0) | 68.5 (64.3–74.6) |
| late / (late × 2^140) | 66.0 (56.6–68.8) | 67.3 (53.8–73.5) | 68.3 (60.8–77.2) |
| H2c zero / (late × 2^120) | 1.00 (0.96–1.07) | 0.99 (0.76–1.04) | 1.00 (0.93–1.13) |
| NC2 2000-step block / 1000-step block | 1.98 (1.91–2.11) | 1.99 (1.52–2.49) | 1.99 (1.86–2.10) |

### 3.4 The floor of the rounded map (H3, `h3a_floor_of_the_issue_case`, `h3b_*`)

Exact-state cycle search (Brent). "No period" means none was found within the limit; by Brent's
schedule that implies μ ≥ p or λ > p, p the largest power of two with 2p ≤ limit (p = 2^18 for the
limit 10^6, p = 2^17 for 2^18).

spike(128, 1), limit 10^6:

| step | result | state after 10^6 steps |
|---|---|---|
| `water_tick` | no period | 7428 nonzero, all subnormal, largest 21 × 2^-149 |
| FTZ emulation | no period | 4953 nonzero, all normal, largest 9.02e-38 |

By side n and amplitude a, the same expression (a copy with side n), limit 2^18; the cell gives
the outcome and the state at the limit (nonzero cells, largest |h|):

| n | a = 1 | a = 2^-64 | a = 2^-120 | a = 2^-140 |
|---|---|---|---|---|
| 8 | no period; 18, 12 × 2^-149 | no period; 17, 8 × 2^-149 | no period; 18, 15 × 2^-149 | no period; 18, 13 × 2^-149 |
| 16 | no period; 88, 16 × 2^-149 | no period; 91, 12 × 2^-149 | no period; 92, 16 × 2^-149 | no period; 94, 19 × 2^-149 |
| 32 | no period; 424, 16 × 2^-149 | no period; 413, 18 × 2^-149 | no period; 418, 16 × 2^-149 | no period; 436, 14 × 2^-149 |
| 64 | no period; 1801, 24 × 2^-149 | no period; 1797, 19 × 2^-149 | no period; 1799, 21 × 2^-149 | no period; 1812, 19 × 2^-149 |
| 128 | no period; 7436, 23 × 2^-149 | no period; 7448, 25 × 2^-149 | no period; 7425, 24 × 2^-149 | no period; 7470, 20 × 2^-149 |

Every height of `now` at every limit above is subnormal (`before` is not counted). The same table under FTZ emulation:

| n | a = 1 | a = 2^-64 | a = 2^-120 | a = 2^-140 |
|---|---|---|---|---|
| 8 | all zero from step 53812 | all zero from step 18552 | all zero from step 12327 | all zero from step 2 (the start is flushed) |
| 16 | no period; 59 normal, ≤ 5.71e-38 | no period; 63, ≤ 5.65e-38 | no period; 55, ≤ 5.07e-38 | all zero from step 2 |
| 32 | no period; 267, ≤ 6.82e-38 | no period; 272, ≤ 6.78e-38 | no period; 274, ≤ 5.92e-38 | all zero from step 2 |
| 64 | no period; 1218, ≤ 6.58e-38 | no period; 1196, ≤ 9.51e-38 | no period; 1164, ≤ 8.49e-38 | all zero from step 2 |
| 128 | no period; 4867, ≤ 8.81e-38 | no period; 4858, ≤ 8.88e-38 | no period; 4893, ≤ 9.20e-38 | all zero from step 2 |

First step at which every height is zero or subnormal (t_sub, `h3b_subnormal_entry`):

| n | a = 1 | a = 2^-64 | a = 2^-120 | a = 2^-140 |
|---|---|---|---|---|
| 8 | 5676 | 2764 | 217 | 0 |
| 16 | 5646 | 2738 | 178 | 0 |
| 32 | 5614 | 2700 | 140 | 0 |
| 64 | 5574 | 2658 | 112 | 0 |
| 128 | 5540 | 2620 | 90 | 0 |

### 3.5 Cut-off alternatives (H4)

Steps until the whole state (`now` and `before`) is zero, spike(128, 1), limit 10^6
(`h4a_steps_to_zero`):

| variant | all zero at step |
|---|---|
| current expression | not within 10^6 |
| flush \|r\| < 2^-126 | 5505 |
| flush \|r\| < 2^-100 | 4323 |
| flush \|r\| < 1e-20 | 2795 |
| damping-aware flush | 9950 |
| FTZ emulation (for comparison) | not within 10^6 |

Changed heights (`h4b_changed_heights`). "Harness": the harness of `generated_follows_original_grid`
with the variant in place of `water_tick`, 2 × 1200 steps, 39,321,600 heights compared against
the unmodified original `GridWater`. "Spike": spike(128, 1), 1200 steps, against `water_tick`,
1200 × 16384 heights.

| variant | harness: changed heights | first changed step (new / physical) | largest \|diff\| (new / physical) | spike: changed |
|---|---|---|---|---|
| generated `water_tick` | 0 | – | 0 | 0 |
| current expression, copy | 0 | – | 0 | 0 |
| flush \|r\| < 2^-126 | 0 | – | 0 | 0 |
| flush \|r\| < 2^-100 | 0 | – | 0 | 0 |
| flush \|r\| < 1e-20 | 12,939,870 | 40 / 46 | 28.9 / 5.7e-14 | 0 |
| damping-aware flush | 0 | – | 0 | 0 |
| FTZ emulation | 0 | – | 0 | 0 |

The largest original height in the harness is 0.080 (new) and 0.051 (physical); the 28.9 is
explained in 3.6.

Per-step cost against the plain copy (the current expression compiled in the test file like the
variants), blocks of 1000 steps on the late state × 2^140 (all normal), 9 interleaved rounds
(`h4d_variant_cost`):

| variant | median ns/step (min–max) | / plain copy, median (min–max) |
|---|---|---|
| generated `water_tick` | 5,505 (5,427–5,641) | 0.858 (0.850–0.878) |
| plain copy | 6,399 (6,291–6,633) | 1 |
| flush \|r\| < 2^-126 | 8,769 (8,408–9,285) | 1.385 (1.337–1.413) |
| flush \|r\| < 2^-100 | 8,697 (8,600–9,340) | 1.363 (1.352–1.408) |
| flush \|r\| < 1e-20 | 8,746 (8,662–9,533) | 1.370 (1.331–1.483) |
| damping-aware flush | 10,473 (10,202–10,883) | 1.644 (1.576–1.718) |
| FTZ emulation | 60,857 (60,255–64,163) | 9.55 (9.12–10.09) |
| plain copy on steps 11001–12000 | 368,511 (365,041–371,120) | 57.6 (55.0–58.9) |
| damping-aware flush on steps 11001–12000 | 11,099 (10,804–11,185) | 1.73 (1.66–1.76) |

On steps 11001–12000 the damping-aware flush zeroes the field within the block (0 nonzero at
its end).

### 3.6 Why the 1e-20 flush moves a height by 28.9 (`h4c_*`, a diagnosis, not pre-registered)

- With the plain copy and one height moved by 1 ULP at step 40, the harness reports 6,935,895
  changed heights and a largest difference of 39.0 on the `new` grid. At step 600 the numbers are
  6,688,944 and 7.9e-5 / 1.8e-4. So the size does not depend on the flush.
- The harness re-reads `now` from the original at every drop (every 37 or 41 steps) but keeps the
  variant's own `before`. The difference of two runs therefore follows the same linear step,
  with `now` of the difference set to 0 at every drop. A unit spike iterated that way grows
  from 1 to 1.4e11–1.9e12 in 1200 steps on all four factor fields tried (new with and without leaves
  and stone, physical, uniform 0.97). Iterated without the zeroing, it falls to 5e-10–3e-8 on the
  same four fields.
- So, in this harness, a difference that survives a drop grows by about 10× per 100 steps. The
  harness can only report 0 or not 0, which is how `generated_follows_original_grid` uses it. Its
  largest difference is not a measure of how far a variant departs from the original.

## 4. Verdicts against the pre-registration

| | verdict | evidence |
|---|---|---|
| H1 | not refuted | k = 1..16 for 0.97, k = 1 for 0.582, both signs, no normal fixed point (exhaustive) |
| H2a | not refuted | late / early median 66.5, 68.0, 68.2 in three runs, inside [37.5, 150]. The issue's 75× is the right order; the median here is about 67× |
| H2b | not refuted | median 66.7–68.5 ≥ 10. The same nonzero pattern at normal magnitude costs the same as an early step, so the slowdown comes from the subnormal operands |
| H2c | not refuted | 0.99–1.00 |
| H3a | undecided | no period within 10^6 steps (μ ≥ 2^18 or λ > 2^18); the state is nonzero and all subnormal (≤ 21 × 2^-149) at 10^6 |
| H3b | undecided (the period); not refuted (never zero, never normal) | no configuration found a period within 2^18; every one stays nonzero and all subnormal (≤ 25 × 2^-149) |
| H3c | undecided for spike(128, 1) as to a cycle (none found, as in H3a); not refuted that it stays nonzero and normal; refuted for n = 8 and for a = 2^-140 | at 10^6: 4953 normal cells ≤ 9.02e-38, against 7428 subnormal cells under IEEE. n = 8 reaches zero under FTZ; a = 2^-140 is flushed at the start |
| H4a | not refuted | every cut-off reaches zero; 5505 > 4323 > 2795 steps for ε = 2^-126 < 2^-100 < 1e-20; damping-aware 9950 |
| H4b | refuted for 2^-126, 2^-100 and damping-aware | 0 changed heights for each; only 1e-20 changes heights (12,939,870, from step 40) |
| H4c | refuted for 1e-20 | 28.9 (new) and 5.7e-14 (physical) > 1e-15. The 28.9 is the harness's amplification (3.6) |
| H4d | refuted | +36 % to +39 % for the ε flushes, +64 % for damping-aware, against an identically compiled copy |
| NC1 | passed | 8 planted (μ, λ) found exactly; a λ = 2^21 cycle under a 2^20 limit reported as not found; keep = 0 gives a zero fixed point (μ 4, λ 1) |
| NC2 | passed | 1.98, 1.99, 1.99 in [1.6, 2.4] |
| NC3 | passed | copy: 0; 1 ULP at step 40: 6,935,895; at step 600: 6,688,944 |

## 5. Inferences

These are readings of the results above. None of them is proven or separately tested.

- **The floor.** The state is a tuple of binary32 values, a finite set, and the step is
  deterministic, so the iteration must eventually be periodic. This is a counting argument, not a
  measurement. The measurements show only that the period or the transient exceeds 2^17 steps on
  every tried grid, including 8 × 8 (2^18 for spike(128, 1) under `water_tick`). The issue's
  "limit cycle" is therefore correct in principle but was not observed; "bounded non-decaying
  subnormal regime" describes what was observed. Its height, 8 to 26 × 2^-149, is close to the
  16 below which `x * 0.97` is the identity (H1). The undamped leapfrog part, `around * 0.5 - old`,
  can lift values a little above 16, and the damping then moves them back.
- **FTZ is not just "the same thing, smaller".** Under FTZ emulation the large grids stay at
  normal values about 5–8 × 2^-126. That is above the IEEE floor, not below it. A plausible
  mechanism, consistent with 3.6 but not isolated: flushing `before[k]` to zero is the same kind of
  operation as the harness's re-sync, which removes a term of the leapfrog and can feed energy in.
  So a GPU that flushes subnormals would not just reach zero sooner. It may hold a different and
  larger residual field. This rests on an emulation; no GPU was run.
- **Compatibility.** Three cut-offs (2^-126, 2^-100, damping-aware) leave every height of both
  1200-step checks unchanged. `generated_follows_original_grid` would therefore pass unchanged with
  any of them on these inputs. That is a test on these inputs, not a guarantee: any drop pattern
  whose field goes below the threshold within the horizon would show changes. The 1e-20 cut-off
  changes heights from step 40, so it is not compatible with the existing test.
- **The proven statements.** `program_matches_original_step`, `rust_ast_denotes_model` and
  `wgsl_ast_denotes_model` are about the expression of `GridWater::tick`, operation for operation.
  A cut-off in the generated step would make the port a different function from the original
  `GridWater::tick`. The equality "the port equals the original" would then hold only where no cut
  fires, unless the original changes too. The proofs could be redone for a model with the cut-off,
  since a compare and a select are in the IR (GAPS item 9). They would then prove the new
  function, not the original's. `stability_exact_uniform` is over ℝ and says nothing about f32
  either way. A cut-off does not make it apply to the f32 step. It does make a separate f32
  statement, "the state is zero after finitely many steps", plausible to state. Its truth for the
  ε flushes and damping-aware rests on this one start and was not proven. For a flush with
  ε ≥ 2^-126 it would be an f32 statement about underflow of the kind the open `f32_error` claim
  asks for.
- **Cost of a cut-off.** On normal fields the cut-offs written here cost +36 % to +64 % per step.
  On the subnormal regime the damping-aware cut-off is 33× cheaper than the current step (11,099
  against 368,511 ns), because it zeroes the field. These variants are scalar closures with bounds
  checks. Even the plain copy is 17 % slower than the generated `water_tick`. A select written for
  vectorisation could cost a different amount; that was not measured.

## 6. Deviations from the pre-registration

- NC2 was implemented as a block of 2000 steps against a block of 1000 steps from the same normal
  state, instead of "the step twice per step". The number of step calls doubles either way.
- Added after the first measurements and not pre-registered: the × 2^140 control in H2; the
  physical factor in H1; `h3b_subnormal_entry` (t_sub per configuration, because no period was
  found and μ could not be reported); the first changed step and the largest original height in
  H4b; the 1 ULP injection at step 40 in NC3; and the two diagnosis tests `h4c_*` after H4c gave
  28.9.
- A defect in the first version of the test file: `2f32.powi(-140)` evaluates to 0 and
  `2f32.powi(140)` to infinity, so the first H3b run started the a = 2^-140 rows from a zero field.
  The first run's output also lost the first line of each test. That run was discarded. The
  amplitudes now come from an exact bit construction (`pow2`), and all H3 results above are from
  the rerun. The timing tests ran only after the fix.
- Brent's detector was changed between those runs to return the state at the limit instead of
  nothing. The limit test changed from `>` to `≥` (one step).
- H2 was run in three processes, not one; all three are reported.
- GPU: not attempted. The free disk was about 2 GB, and the files in scope have no GPU harness for
  the subnormal state. Running the existing `gpu-test` suite would not exercise that state.
  Nothing is claimed for any GPU, lavapipe included.

## 7. Limits

- One machine, one CPU model, inside a VM, one compiler version. The subnormal penalty depends on
  the microarchitecture (other x86 cores, ARM cores with or without FZ), so 67× is a number for
  this machine only.
- One start (a centred unit spike) and powers of two as amplitudes. Uniform factor 0.97 for the
  floor; the leaf factor 0.582 and stones (0) were exercised only through the 1200-step harness.
- No period was found, so cycle lengths and cycle starts are unknown beyond the lower bounds above.
- The FTZ emulation flushes inputs and results of every operation below 2^-126 after rounding.
  Hardware detects tininess before or after rounding depending on the architecture, and a GPU may
  flush only some operations. The emulation is one model of FTZ, not of any device.
- The cut-off variants are written in the test file, not generated, so their cost reflects
  this compilation only.
- Compatibility is measured on the existing 1200-step harness and one spike run; other inputs may
  differ.
