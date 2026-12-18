# Smoothstep with edges that may round together: candidate realisations

Study for the issue "NaN where smoothstep's rounded edges coincide" (#32). It compares cheap
realisations of a `smoothstep` whose edges are computed in `f32` and may round to the same value.
Nothing in `crates/generated/src`, the Lean models or any default changes: the candidates are
research code in `crates/generated/tests/smoothstep_edges.rs` and, on the GPU, in
`print_edges_on_gpu` of `crates/generated/tests/gpu.rs`, each a copy of the generated expression
with one change. Both are ignored by default. Choosing one would change the numerical meaning on
some inputs, so it is left to a separate decision.

How each statement is established is marked:

* **exhaustive**: every binary32 input of the stated set was evaluated;
* **grid**: the stated grid only; nothing is claimed between its points;
* **argued**: a short argument, not machine-checked;
* **inferred**: about a target that was not run (a GPU other than lavapipe, or another rounding).

CPU: x86_64, Intel Xeon @ 2.10GHz, 4 CPUs, rustc 1.97.1, `cargo test --release`, 3 threads. Rust
does not contract `a * b + c` into a fused multiply-add, so every operation is one IEEE round to
nearest even. GPU: Mesa lavapipe, adapter llvmpipe (LLVM 20.1.2, 256 bits), mesa-vulkan-drivers
25.2.8-0ubuntu0.24.04.5, wgpu 30.0.2, on the same machine.

## Predictions, and what they were written after

Order of events, as far as it is recorded:

1. The CPU accuracy results under Results (the exhaustive and grid tables, the monotonicity table
   and the single points) were measured first, by an earlier pass. They are not predicted below.
   They were later re-run on the machine above and gave the same numbers; two entries of the
   tables had been copied wrongly and were corrected then (the `soft` 2^-31 of the monotonicity
   table, written 2^-30, and `c` at a NaN `soft`, written 0.25 at the third point).
2. This section was then written. No GPU result and no timing had been recorded in this study at
   that point; whether an unrecorded run of the GPU or timing code preceded it cannot be ruled out.
3. The GPU and timing results under Results were recorded afterwards, and the predictions were not
   changed after them. Only this heading and this list were rewritten, to state the order.

Predictions, each with the observation that would refute it:

* **G1.** On lavapipe the generated WESL gives, at `(l, steps) = (1/8, 4)`, NaN for exactly the
  `soft` bit patterns `0x00000000` to `0x32800000`, and equals the generated Rust bit for bit on
  every `soft` from `0x00000000` to `0x33000001`. Basis: `print_on_gpu` measured 0 ULP on
  5,406,880 inputs. Refuted by one differing bit pattern or a different NaN set. A subnormal
  flush cannot be told apart here: a flushed `soft` is 0 and gives NaN too.
* **G2.** The original's built-in `smoothstep` on lavapipe gives no NaN in that sweep. Basis
  (weak): at `soft = 0` the built-in was seen to give a number where the formula gives NaN.
  Refuted by any NaN. No prediction of its values.
* **G3.** On lavapipe the candidates `a2`, `b` and `c` give no NaN in the sweep and on the
  boundary inputs, and `b` and `c` equal the generated WESL bit for bit wherever the generated WESL
  is not NaN. Refuted by a NaN or a differing result.
* **C1.** On the CPU, the time per call of `c` is within 5% of `cur`, and that of `a1`, `a2` and
  `b` within 10%. Refuted by a median outside these bounds.
* **C2.** On lavapipe, every candidate is within 10% of `cur` per item. Refuted likewise.

No decision rule is attached: the study records, it does not choose (see Assessment).

## The two preconditions

WGSL's `smoothstep(low, high, x)` is indeterminate when `low >= high`. The port writes the formula
`u = clamp((x - low) / (high - low), 0, 1)`, `u * u * (3 - 2 * u)`, which divides by zero when the
edges as computed are equal.

* `print_steps` calls `smoothstep(0.5 - soft, 0.5 + soft, f)`. Over the real numbers the edges
  differ for `soft > 0`. In `f32` they differ exactly for `soft > 2^-26` on [0, 0.5] (exhaustive,
  print-manifest.json `edges_f32_precondition`): the spacing is 2^-25 below 0.5 and 2^-24 above, so
  for `0 < soft <= 2^-26` both round to 0.5. There, `f = 1/2` gives `0 / 0`.
* `cv_stroke_outline` calls `smoothstep(-soft, 0.0, sd)`. The edges differ by `0 + soft`, which is
  exact, so the two preconditions agree: `soft > 0` (exhaustive on [-1, 1], marks-manifest.json
  `outline_soft_precondition`). `soft = ±0` with `sd = 0` gives `0 / 0`.

## Candidates

Written as Rust over the generated expression; `clamp_cur(q)` is the generated
`if 1 < q { 1 } else if q < 0 { 0 } else { q }`, which lets a NaN through.

| | change | extra operations (IR `selectLt`, each one comparison and one select) |
|---|---|---|
| `cur` | the generated code | 0 |
| `a1` | `soft = if soft < m { m } else { soft }` first; print: `m` = the f32 after 2^-26 (`0x32800001`); outline: the f32 after 0 (2^-149) | 1 |
| `a2` | as `a1`; print: `m = 2^-25`; outline: `m = 2^-126`, the smallest normal | 1 |
| `b` | `d = hi - lo`; `if d <= 0 { x < lo ? 0 : 1 } else { clamp_cur((x - lo) / d) }`: WGSL's `step(lo, x)` where the edges coincide | 2 |
| `c` | the clamp's comparisons reordered: `if 0 < q { if q < 1 { q } else { 1 } } else { 0 }`, so a NaN quotient gives 0 | 0 |

`b`'s `hi - lo` is already computed by `cur`, so it adds no arithmetic. In the IR every operand of
`selectLt` is evaluated, so `b` as IR still divides by zero and discards the quotient (argued).

## Results

### `print_steps`, every `soft` in [0, 2^-20] (exhaustive)

`soft` from `0x00000000` to `0x35800000` (897,581,057 values) at 9 points `(l, steps)`: the five
points with `fract(l * steps) = 1/2` `(1/8, 4)`, `(3/8, 4)`, `(0.3, 5)`, `(1/16, 8)`, `(1/4, 6)`;
the f32 on each side of `l = 1/8` at `steps = 4`; and `(0.2, 3)`, `(0.6, 5)`. 8,078,229,513 inputs.

| | NaN | differ from `cur` where `cur` is not NaN | value where `cur` is NaN |
|---|---|---|---|
| `cur` | 4,236,247,045 (= 5 points x 847,249,409, `soft` = 0 included) | — | — |
| `a1` | 0 | 0 | `(floor(s) + 1) / steps`, from 0.125 to 0.5 |
| `a2` | 0 | 0 | the same |
| `b` | 0 | 0 | the same |
| `c` | 0 | 0 | `floor(s) / steps`, from 0 to 0.25 |

The same formula over the real numbers tends to `(floor(s) + 1/2) / steps` as `soft -> 0+`; no
candidate gives it. `a1`, `a2` and `b` give what `cur` gives just above the threshold
(`soft = 0x32800001` gives 0.25 at `(1/8, 4)`), `c` the value just below `fract(s) = 1/2`.

### `print_steps`, grid over the normal range

`soft` every 4096th bit pattern in [2^-20, 0.5) (38,912 values) x `steps` in {3, 4, 5, 6, 8} x `l`
every f32 in [0, 1] whose low 20 bits are 0 (1017 values): 197,867,520 inputs. No candidate gives
a NaN, and every candidate equals `cur` bit for bit on every input (0 ULP) (grid). For `soft > 2^-26`
the candidates `a1`, `a2` and `b` compute the same operations as `cur` on the values that reach the
result, and `c` differs from `cur` only on a NaN quotient (argued).

### Monotonicity in `l` (exhaustive over every f32 `l` in [0, 1])

Decreases between consecutive non-NaN results, and NaN results, for 1,065,353,217 values of `l`:

| `(steps, soft)` | `cur` | `a1` | `a2` | `b` | `c` |
|---|---|---|---|---|---|
| (4, 0) | 0, 4 NaN | 0, 0 | 0, 0 | 0, 0 | 0, 0 |
| (4, 2^-31) | 0, 4 NaN | 0, 0 | 0, 0 | 0, 0 | 0, 0 |
| (4, 2^-26) | 0, 4 NaN | 0, 0 | 0, 0 | 0, 0 | 0, 0 |
| (4, `0x32800001`) | 0, 0 | 0, 0 | 0, 0 | 0, 0 | 0, 0 |
| (5, 1/8) | 5557, 0 | 5557, 0 | 5557, 0 | 5557, 0 | 5557, 0 |

No candidate adds or removes a decrease. The 5557 at (5, 1/8) are the cubic's own reversals in
`f32`, present in `cur` too. Monotonicity in `soft` was not measured: the real function is not
monotone in `soft`.

### `print_steps` outside the tested range (single points)

| `soft` | `(l, steps)` | `cur` | `a1`, `a2` | `b` | `c` |
|---|---|---|---|---|---|
| -0 | (1/8, 4) | NaN | 0.25 | 0.25 | 0 |
| -2^-26 | (1/8, 4) | NaN | 0.25 | 0.25 | 0 |
| -1/8 | (1/8, 4), (0.1, 4), (0.2, 4) | 0.125, 0.243, 0 | 0.25, 0, 0.25 | 0, 0, 0.25 | as `cur` |
| NaN | the three points | NaN | NaN | NaN | 0, 0, 0 |

With a negative `soft` the edges are reversed: `cur` and `c` give an inverted ramp, `a1`, `a2`
and `b` a hard step. `c` turns a NaN `soft` into a number; the others keep the NaN. In the IR,
which has only `selectLt`, `b`'s guard is written `0 < d`, which is false for a NaN `d`, so a NaN
`soft` would take the step branch and give 1 unless one more `selectLt` sends a NaN `d` to the
division (argued, not measured).

### The outline's tail, every `soft` in [0, 2^-20] (exhaustive)

`1 - smoothstep(-soft, 0, sd)` as generated (`(sd + soft) / (0 + soft)`), at `sd` in
{+0, -0, 1e-3, -1e-3, 2^-149, -2^-149, -1}: 6,283,067,399 inputs. The test first checks that this
tail equals `cv_stroke_outline` at five `u` and seven `soft`.

| | NaN | differ from `cur` where `cur` is not NaN | value where `cur` is NaN |
|---|---|---|---|
| `cur` | 2 (`soft = 0`, `sd = ±0`) | — | — |
| `a1` | 0 | 0 | 0 |
| `a2` | 0 | **11,583** (subnormal `soft` with `sd = -2^-149`, none at `+2^-149`; up to a flip between 0 and 1) | 0 |
| `b` | 0 | 0 | 0 |
| `c` | 0 | 0 | 1 |

The limit as `soft -> 0+` at `sd = 0` is 0 (`q = soft / soft = 1`); `a1`, `a2` and `b` give it,
`c` gives 1. On a grid (every 4096th `soft` in [2^-20, 1], `sd` in [-2, 2] by 1/512: 83,929,089
inputs) every candidate equals `cur` bit for bit and none is NaN (grid). At `soft = -1/8` `cur` and
`c` give an inverted ramp and `a1`, `a2`, `b` a hard step; at a NaN `soft` `c` gives 1 and the
others NaN.

### `print_steps` on lavapipe

`print_edges_on_gpu` in `tests/gpu.rs` runs the generated WESL (`cur`), the copy of the original
(`tests/print_original.wgsl`, the built-in `smoothstep`) and the WGSL forms of `a2`, `b` and `c`.
First, at `(l, steps) = (1/8, 4)` on every `soft` bit pattern from `0x00000000` to `0x33000001`
(855,638,018 values, exhaustive on lavapipe):

| | NaN at `soft <= 2^-26` | NaN above | differ from its CPU reading | differ from GPU `cur` where it is not NaN | value where GPU `cur` is NaN |
|---|---|---|---|---|---|
| `cur` | 847,249,409 (all) | 0 | 0 | — | — |
| original | 0 | 0 | 847,249,409 (the reading is NaN there) | 0 | 0 |
| `a2` | 0 | 0 | not run | 0 | 0.25 |
| `b` | 0 | 0 | not run | 0 | 0.25 |
| `c` | 0 | 0 | not run | 0 | 0 |

Second, the boundary inputs of `tests/print.rs` (`boundary`) and the same 340 inputs at `soft = +0`
(3400 inputs): `cur` gives 114 NaN and equals its CPU reading on every input; the original gives
no NaN and differs from its CPU reading on 114 inputs; `a2`, `b` and `c` give no NaN; every module
equals GPU `cur` wherever GPU `cur` is not NaN.

So on lavapipe the built-in `smoothstep` with coinciding edges gave 0 at every point of the sweep
where the formula gives NaN: the value of `c`, not the 0.25 of `a2` and `b`. This is one driver at
one `(l, steps)`; WGSL does not define the value there.

### Time per call

Measurements, nothing asserted; each run is noisy by a few percent, as the two rows that compute
the same function show.

* CPU (`candidate_speed`, one thread, 2^22 random inputs in the tested ranges, median of 21 runs,
  two rounds): `cur` 6.27 and 6.29 ns; the generated function itself 6.56 and 6.29 ns; relative to
  `cur`, `a1` 1.019 and 0.996, `a2` 0.996 and 1.006, `b` 1.077 and 1.082, `c` 1.029 and 1.007.
* lavapipe (`print_edges_on_gpu`, 2^20 random inputs in the tested ranges, median of 31 dispatches,
  two runs of the test): `cur` 1.884 and 1.937 ns per item; relative to `cur`, the original 1.000
  and 1.013, `a2` 0.980 and 0.966, `b` 1.050 and 0.999, `c` 1.003 and 0.984.

### The predictions against these results

* **G1**: not refuted (NaN exactly on `0x00000000` to `0x32800000`, no differing bit pattern).
* **G2**: not refuted (no NaN). Its values, which it did not predict, are 0 there.
* **G3**: not refuted (no NaN; `b` and `c`, and `a2` as well, equal `cur` wherever `cur` is not
  NaN).
* **C1**: not refuted in either round; `b` is the closest to its bound (1.082 against 1.10), and
  the difference between `cur` and the identical generated function (up to 1.046) shows that the 5%
  bound for `c` is near the noise.
* **C2**: not refuted (largest 1.050).

## Assessment (not a decision)

* **`b` (guarded)** is the only candidate that, on every measured input in the tested range, is
  bit-identical to `cur` where `cur` is finite, has no NaN, and does not rest on how the edges
  round: it tests the computed `hi - lo`, so a target that rounds `0.5 ± soft` either way (WGSL
  allows it, GAPS.md 16) or flushes a subnormal `soft` still takes the defined branch (inferred).
  It costs two `selectLt`. Its value where the edges coincide is WGSL's `step(lo, x)`, the limit
  of `cur` from above in `soft`.
* **`a2` (clamp at 2^-25)** for print: `0.5 - 2^-25` is exact, so the edges differ under either
  rounding of `0.5 + soft` (argued). `a1` (the f32 after 2^-26) is the smallest bound that works
  under round to nearest, but under rounding toward 0.5 of both operations its edges coincide
  again (inferred). For the outline a clamp has to be chosen per edge: `a1` (2^-149) changes
  nothing on the CPU and fails under a subnormal flush; `a2` (2^-126) survives a flush but changes
  11,583 results with subnormal `soft`. Both clamps change the meaning for a negative `soft`.
* **`c` (reordered clamp)** costs nothing and changes no finite result, but it turns a NaN `soft`
  into a number and picks the lower tone at `fract(s) = 1/2` (for the outline, the inside), the
  opposite of the limit from above. It still divides by zero. On lavapipe it is the one candidate
  that gave the original's value (0) at the sweep's points where `cur` is NaN; that is one driver,
  and WGSL leaves the value open.

Adopting any of them changes the model (`stepsR`, `outlineR`), so the generated code, the vectors
and the claims `ir_program_denotes_f32_reading` and `edges_f32_precondition`, and it would no
longer follow the original's formula where the original is indeterminate. Not done here.

## Not established

* The only GPU run is lavapipe, for `print_steps` only, at one `(l, steps)` exhaustively in `soft`
  and on the 3400 boundary inputs. The outline's candidates and `a1` were not run on a GPU.
  These runs cannot tell whether lavapipe flushes subnormals (a flushed `soft` gives the same
  results at these inputs), and every statement about a target that flushes or rounds `0.5 ± soft`
  another way is inferred.
* The exhaustive sets cover `soft` in [0, 2^-20] at 9 points of `(l, steps)` (print) and 7 values
  of `sd` (outline); other points were not run exhaustively. The normal range is a grid.
* The timings are medians on one machine, with noise of a few percent; the operation counts are by
  inspection.
* The IR form of `b` (with `selectLt` only) was not built or run.

## Reproduction

From `crates/generated`:

```sh
cargo +1.97.1 test --release --locked --offline --test smoothstep_edges candidates -- --ignored --exact --nocapture --test-threads=1
cargo +1.97.1 test --release --locked --offline --test smoothstep_edges candidate_speed -- --ignored --exact --nocapture --test-threads=1
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json cargo +1.97.1 test --release --locked --offline --features gpu-test --test gpu print_edges_on_gpu -- --ignored --exact --nocapture
```

They print one line per measurement (`edges ...`, `gpu edges ...`); `candidates` took 168 s here,
`candidate_speed` 7 s and `print_edges_on_gpu` 40 to 45 s. The tests that state the
preconditions as claims are `rounded_edges_threshold`, `boundary_matches_reading` and
`cpu_inputs_reach_threshold` in `tests/print.rs` and `outline_soft_boundary` in `tests/marks.rs`;
they run by default (`bash check.sh cpu`).
