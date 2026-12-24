# koukan (provisional name)

Graphics kernels generated from Lean models, with machine-checked lowering to Rust and WGSL,
checked against the original Rust they were ported from.

Eleven kernels are modelled in Lean 4 and emitted as Rust and WESL (plain WGSL) by `evidentc`, the
code generator of [takakazu](https://github.com/kamiazya/takakazu) (pinned to commit
`fee578cefa04ec2d875954e787448a3b29d0167f` in `lean/lakefile.toml`). evidentc proves that the
emitted Rust and WGSL syntax trees compute what the Lean program computes; this repository proves
that the Lean programs equal the models, and tests the generated code against the original
implementation (the original koukan sources, commit `7f08981e`) on the CPU and on the GPU
(Mesa lavapipe).

| Kernel | Generated files | Original |
|---|---|---|
| Random numbers: xoshiro128++ seeded by SplitMix64, `mix64`, `unit_of`, `mix32`, `xorshift32`, `xorshift64` | `src/lib.rs`, `src/rng.wesl` | `koukan_util::rng` |
| Sky: the Rayleigh scattering coefficient `K / λ⁴` per wavelength band | `src/sky.rs`, `src/sky.wesl` | `koukan_nature::sky::atmosphere` |
| Water: one step of the 128 × 128 height grid (Hugo Elias's 2-D water) | `src/water.rs`, `src/water.wesl` | `koukan_nature::water::grid::GridWater::tick` |
| Sumi ink absorption (Beer–Lambert), per channel | `src/sumi.rs`, `src/sumi.wesl` | the ink line of `fs_sumi` in the sumi medium shader |
| Colour and noise helpers: OKLab both ways, Rec. 709 luma, `hash21`, `value_noise` | `src/color.rs`, `src/color.wesl` | the five functions of koukan-art's `color.wgsl` (the original koukan-art sources, same commit) |
| Brush stroke: where it lifts off and its width factor along the stroke | `src/brush.rs`, `src/brush.wesl` | both functions of koukan-art's `brush.wgsl` |
| Colour grading: the white-balance matrices (CIECAT16 through linear Rec. 2020) and the vignette parameters | `src/grading.rs`, `src/grading.wesl` | koukan-art's `grading.rs`, derived from Google Filament (Apache License 2.0; see License) |
| Stroke marks: the bend of a stroke, its split bristle tips, the height of its paint layer (in parts, see below) and its outline | `src/marks.rs`, `src/marks.wesl` | four functions of koukan-art's `marks.wgsl` |
| Tone steps of a woodblock print: a lightness gathered into flat steps with soft borders | `src/print.rs`, `src/print.wesl` | one function of koukan-art's `shin_hanga.wgsl` |
| Pond reflection: the reflection of sky and cloud on still water seen from above, of the "envelope" technique | `src/pond.rs`, `src/pond.wesl` | the arithmetic of the reflection branch of one function of koukan-art's `impression.wgsl` (its texture reads stay with the caller) |
| Pigment mixing (Kubelka–Munk): the ratio of absorption to scattering of a reflectance, the mixture of two colours, the reflectance of a thick layer | `src/pigment.rs`, `src/pigment.wesl` | three functions of koukan-art's `pigment.wgsl` |

## Layout

- `lean/`: the Lean project. `KoukanEvident/*.lean` (models, programs, proofs), `Main.lean` (the
  generator, `lake exe generate ...`: the table of its commands), `KoukanEvident/Gen/*.lean` (what
  the commands print: helpers shared by several areas, and one module per area, the random numbers
  in `Rng.lean`), `Axioms.lean` (prints the axioms of the theorems),
  `gen.sh` (builds the proofs and writes the generated files into `crates/generated`; if a step
  fails, the old files stay; its header states what this does not cover).
- `lean/energy/`: a separate Lean package with mathlib: the energy stability of the exact
  real-number water step.
- `lean/km-real/`: a separate Lean package with mathlib: the Kubelka–Munk reflectance of a thick
  layer over the real numbers.
- `crates/generated/`: the generated crate. `Cargo.toml`, `tests/*.rs`,
  `tests/common/color_reading.rs`, `tests/common/brush_reading.rs`,
  `tests/common/marks_reading.rs`, `tests/common/print_reading.rs`,
  `tests/common/pond_reading.rs` and `tests/common/pigment_reading.rs` (CPU readings of the
  original colour helpers, brush stroke, stroke marks, tone steps, pond reflection and pigment
  mixing), `tests/common/glam_shim.rs` (a
  stand-in for the three glam types the original grading uses), `tests/sumi_original.wgsl`,
  `tests/color_original.wgsl`, `tests/brush_original.wgsl`, `tests/marks_original.wgsl`,
  `tests/print_original.wgsl`, `tests/pond_original.wgsl`, `tests/pigment_original.wgsl` and
  `benches/speed.rs` are written by hand; `src/*`, the
  `*manifest.json` files (the list of claims and their status), `tests/*vectors.txt` (values of
  the Lean model) and `cost.json` (static operation counts) are generated; `wgsl-cost.json`
  (operation counts of the generated and the original WGSL) is written by `tests/wgsl_cost.rs`. The manifests name the
  tests by their paths under `crate/`, which is `crates/generated/` here.
- `crates/original/`: the parts of the original sources the tests use, copied verbatim or
  trimmed (see its README).
- `check.sh`: every check. `GAPS.md`: what evidentc lacked while porting these kernels.

## Running

```sh
bash lean/gen.sh            # build the proofs and regenerate crates/generated
bash check.sh               # every check (needs lavapipe)
bash check.sh --no-gpu      # without the GPU steps
bash check.sh cpu cpu-neg   # selected steps: lean energy km-real gen naga cpu cpu-neg gpu gpu-neg speed
```

The steps:

1. `lean`: builds the proofs and prints their axioms; fails on `sorryAx`, and on
   `Lean.ofReduceBool` in any theorem listed in `check.sh` as not using `bv_decide` or
   `native_decide`.
2. `energy`: builds `lean/energy` (fetching the mathlib build cache) and fails on any axiom other
   than `propext`, `Classical.choice` and `Quot.sound`. `km-real` does the same for
   `lean/km-real`, and also fails when a theorem that `lean/km-real/Axioms.lean` names prints no
   axioms line.
3. `gen`: regenerates every generated file, including `cost.json`, and fails on any difference.
   Negative control: a `cost.json` with one count changed must differ. The manifests record the
   evidentc commit that `lean/lake-manifest.json` resolves, read by the generator when it runs;
   negative controls: with another commit in that file the generator must record it, and without
   the file it must fail.
4. `naga`: validates the WESL modules and the hand copies of the original sumi line, colour
   helpers, brush stroke, stroke marks (after the two files they import), tone steps, pond
   reflection (after the colour helpers) and pigment mixing; then
   counts the operations of both (`wgsl-cost.json`, below) and fails on any difference. Negative
   control: a `wgsl-cost.json` with one count changed must differ.
5. `cpu`: `cargo test --release` with `-D warnings` (the sky and water tests also in the debug
   profile).
6. `cpu-neg`: copies of the crate, each with one change to a generated file (29 in total), must
   fail a test.
7. `gpu`: the GPU test on lavapipe.
8. `gpu-neg`: GPU negative controls on lavapipe (17 changed WESL modules) that must fail with
   mismatches only in the expected kernels; two of them must also fail the tests on further inputs.
9. `speed`: generated / original speed (below). A measurement; it fails only if it cannot run.

Needs: elan (Lean `v4.36.0`, from `lean/lean-toolchain`), Rust 1.97.1, naga-cli 30.0.2, the crates
of `crates/generated/Cargo.lock` in the cargo cache (`cargo fetch --locked`; the checks run cargo
with `--offline --locked`), network access for the mathlib cache, and for the GPU steps the
Vulkan loader and lavapipe (`mesa-vulkan-drivers`). CI (`.github/workflows/ci.yml`) runs the same
steps in six jobs: `lean` (`lean gen`), `energy`, `km-real`, `cpu` (`naga cpu cpu-neg speed`), `gpu`
(`gpu speed`) and `gpu-neg`, and writes the speed table to the job summary.

## What is proved, what is tested, what is assumed

"Proof" means a Lean theorem whose axioms `check.sh` prints. "Test" means a comparison run by
`check.sh` on the stated inputs and environment; a finite test is not a guarantee for other
inputs, compilers or GPUs. "Assumption" means a claim this repository relies on without proof.
"Disproved" means a counterexample was found and the claim is `refuted` in its manifest; with
"(observed, not asserted)" the counterexample was seen in one recorded run and `check.sh` does
not check it again. The exact lists are the eleven manifests in `crates/generated`, except the
real-number facts of `lean/km-real`, which only this file records. Below, u = 2^-24.

Theorems that use `bv_decide` or `native_decide` depend on `Lean.ofReduceBool` (they trust the
Lean compiler); `check.sh` fails if any theorem in its list does. None of the random-number
theorems does.

### Random numbers

| Claim | Status | Evidence |
|---|---|---|
| The seeding never takes the "all words zero" branch | proof | `seedState_eq_raw` (`mix64` maps only 0 to 0) |
| 64-bit add, multiply, xor and shifts on pairs of `u32` words | proof (evidentc) | `Evidentc.Ir.U64.Pair.eval_add`, `Pair.eval_mul`, ...; linked to the model by `mixBody_exec`, `mixLo_tail`, `mixHi_tail`, ... |
| The IR programs (state update, output, `mix32`, `xorshift32`, the seeding, `mix64`, `xorshift64`) equal the model | proof | `nextS0Program_eval`, `outputProgram_eval`, `mix32Program_eval`, `seedWordsSource_eval`, ... |
| The rewritten programs (constant folding, shared subexpressions) return the same words and pass the checks | proof (evidentc) | `Ir.ArrayProgram.rewrite_eval`, `rewrite_checked`, `seedWordsProgram_eval`, `arrayPrograms_checked` |
| Their Rust and WGSL syntax trees equal the model | proof | `Ir.Program.toRust_eval`, `toWgsl_eval`, `Ir.ArrayProgram.toRust_eval`, `toWgsl_eval`, `nextS0Rust_eval`, `mix32Wgsl_eval`, ... |
| WGSL `+` and `*` never form a const-expression | proof | `Ir.Program.toWgsl_noConstArith`, `arrayWgsl_noConstArith` |
| The f32 programs equal the f32 reading (one rounding per operation), also as Rust and WGSL trees | proof | `unitProgram_evalWith`, `signedRust_evalF32`, `unitOfF32Wgsl_evalF32`, ... |
| Every f32 operation is exact, with values `(u >> 8) · 2^-24`, `2 (u >> 8) 2^-24 - 1`, `n · 2^-16` | proof (except the subtraction of `signed` at `u >> 8 = 2^23`) | `unit_exact`, `signed_exact`, `signed_value`, `signed_half`, `unitOf_exact`, ... |
| Any rounding that keeps representable values gives the same bits | proof | `f32Asts_rounding` (excludes `1.0 - 1.0` giving -0 under rounding toward negative, and implementations that ignore the sign of zero) |
| The syntax trees mean what rustc and WGSL implementations do, and the printer prints the trees | assumption (tested) | the Rust and WGSL semantics recorded by evidentc; no proof that the printed text parses back to the tree |
| rustc rounds to nearest even; WGSL `*`, `-` and conversion round up or down | assumption (tested) | the Rust reference, WGSL § 15.7.4 |
| The assembly around the programs (the `Rng` type and other fixed text of the generator) | assumption (tested) | no proof |
| Equal to the original on the CPU | test | `tests/original.rs`, rustc 1.97.1, x86_64: over 100,000 seeds × 1000 calls; the f32 parts on all 2^24 inputs |
| Equal to the original on the GPU | test | `tests/gpu.rs`, lavapipe (Mesa 25.2.8), wgpu 30.0.2: every word equal |
| Other GPUs and drivers | unknown | |

Not ported: `next_bool`, `next_int`, `index`, `next_f64`. `mix64` and `mix32` are `const fn` in the
original and plain functions here.

### Sky: Rayleigh coefficient

`rayleigh_band(k)` computes the original's band `λ = (415 + 30 k) / 1000`, `k = 0..9`, in the
original's order of operations (two squarings instead of `powi(4)`); `rayleigh_nm` takes any
wavelength.

| Claim | Status | Evidence |
|---|---|---|
| The IR program and its Rust and WGSL trees return the model's f32 expression (one rounding per operation) | proof | `bandProgram_eval`, `bandRust_evalF32`, `nmWgsl_evalF32`, ... (for every binary32 implementation) |
| On the 10 bands, generated vs real `K / λ⁴` within 4u relative (3u fails for band 8) | proof (`native_decide`) | `band_error_bound`, `band_error_bound_tight`; assumes Rust rounds binary32 to nearest |
| For every f32 in 1 to 10^6 nm, CPU `rayleigh_nm` vs the real value below 9.0001u relative | assumption (argument) | the standard floating-point model |
| Measured on every f32 in 360 to 830 nm | test | at most 7.9534u relative, 6.9529 ULP (the measured maxima, rounded up) |
| CPU vs GPU within 42 ULP on any WGSL implementation that meets the accuracy rules, does not fuse or reassociate so as to change the operation count, and keeps intermediates normal | assumption (argument) | from the WGSL accuracy rules; no theorem |
| CPU vs GPU on lavapipe | test | within 42 ULP on all 10,190,849 f32 in 360 to 830 nm and the 10 bands; the bands also at 0 ULP (measured distances below) |
| Generated vs original, original built without optimization | test | all 10 bands bit-identical |
| Generated vs original, original built with optimization | test | at most 1 ULP apart on every band (which bands differ: below); the generated code gives the model's bits in both profiles |
| The AST read over the reals is `K / λ⁴` | unknown | not proved here |

### Water: one grid step

The original's device step computes, for every inner cell,
`before[k] = ((((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]) * 0.5 - before[k]) * keep[k]`
and swaps the arrays; border cells are never written. The generated `water_tick` does the same
for a 128 × 128 grid; the caller swaps.

| Claim | Status | Evidence |
|---|---|---|
| The loop computes the original expression on every inner cell and writes no border cell; the Rust and WGSL trees do the same | proof | `program_runWith`, `stepRust_next`, `stepWgsl_next` (for any side from 3 to 2048) |
| Real-number energy stability: `E_d(a, b) = d · E_d(b, c)` per step; bounds for `d = q²`, `0 ≤ q ≤ 1`; decay for `0 ≤ d < 1` | proof (mathlib) | `lean/energy`: `energy_step`, `energy_lower`, `energy_nonneg`, `energy_decay`, `energy_decay_sqrt`; axioms `propext`, `Classical.choice`, `Quot.sound` only. Covers one damping factor for every updated cell and zero borders only; the heights are not shown to shrink at every step |
| Per-cell damping (leaves, stones), f32 rounding error, and that the program read over the reals is the stepped equation | unknown | not proved |
| Generated vs the original type itself (`GridWater::new(0.99)` with leaves and a stone, `GridWater::physical(1.0, Ripples::new(0.225), 128)`) | test | 1200 steps each with drops: 2 × 19,660,800 heights bit-identical (release and debug) |
| Generated vs the copy of the private `tick` | test | 1000 grids and 4 runs of 200 steps (58,982,400 cells): equal on every result that is not NaN in both; on finite inputs equal everywhere; where both are NaN the payload or sign may differ (counts below) |
| Generated Rust vs the Lean model | test | hashes equal on 4 grids |
| GPU (lavapipe) vs generated Rust | test | 10 finite grids (163,840 cells) bit-identical; about 5 minutes on lavapipe |
| `water_flush` keeps every value with a nonzero exponent field (normal numbers, infinities, NaNs) bit for bit, and turns every zero or subnormal value into the zero of its sign; the Rust and WGSL trees apply it to every cell | proof | `flushValue_of_normal`, `flushValue_of_small` (under `Binary32.rne`), `flushRust_map`, `flushWgsl_map` |
| Generated `water_flush` vs the Lean model and vs the rule on the bits | test | 4 arrays of model vectors; all 2^32 bit patterns (release); 20 boundary patterns one by one |
| With `water_flush` on both arrays every N steps, the damped field reaches zero | test | one start (a unit spike in the middle, `keep = 0.97`): all zero from step 5505, 5504, 5568, 5632 for N = 1, 16, 64, 256; without the flush not zero, all subnormal, at step 6000 |
| The original's 1200-step runs with `water_flush` after every step | test | 2 × 19,660,800 heights still bit-identical: no height of those runs is subnormal |
| A GPU that flushes subnormals | unknown | not run; a CPU emulation (koukan PR 44) keeps a normal residual up to 9.0e-38, which `water_flush` does not remove |

In f32 the damped field does not reach zero by itself: below about 16 · 2^-149, `x * 0.97`
rounds back to `x`, and the heights stay at subnormal values (koukan #30). `water_tick` keeps the
original's expression; the caller runs `water_flush(now)` and `water_flush(before)` after every
N-th step. On one machine (a KVM guest, Xeon @ 2.10 GHz, rustc 1.97.1, release; 1000-step blocks,
9 interleaved rounds, three processes, the ratio per round against the same call path without the
flush), the median cost per step on an all-normal field changed by -4.5% to +1.7% for N = 256,
-3.8% to +6.8% for N = 64, +1.0% to +9.8% for N = 16 and +90% to +106% for N = 1; flushing the
result inside the step instead (`|r| < 2^-126` to the zero of its sign) cost +44% to +54%. Steps
11,001 to 12,000 from the spike cost about 50 times an early step without the flush (318,793 ns
against about 6,300 ns) and 6,659 ns with N = 256, where the field is zero. These are
measurements on one machine, not claims.

Not ported: `GridWater::tick_fine` (other Courant numbers, viscous damping, 9-point stencil),
`poke`, `advance`, `slopes`.

### Sumi ink absorption

The original line is `color = paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK))` with
`SUMI_PAPER = (0.90, 0.87, 0.80)`, `SUMI_INK = (0.035, 0.037, 0.045)`. The generated code has one
function per channel; `K_c` is a decimal literal (Rust's `f32::ln` of the f32 quotient), and `exp`
is evidentc's `Evidentc.Ir.Exp.program`. That `exp` is claimed on `|x| ≤ 87` only, and outside it
its bit construction of `2^k` wraps, so the generated code clamps the exponent `a = (-v) · K_c` to
`[-87, 87]` and returns `+0` unless `-87 < a` (GAPS.md 39). On the original's `v ∈ [0, 1]`
(`a ∈ [-3.25, 0]`) this changes no bit. Outside it the values are chosen, not the original's:

- `v` from about 26.79, 27.55, 30.23 up (r, g, b; `a ≤ -87`), and `+inf`: `+0`. The real value is
  below `e^-87 · paper · wash`.
- `v` from about -26.79, -27.55, -30.23 down (`a ≥ 87`, a negative density), and `-inf`: the
  transmittance stays at `exp_ir(87)` (about 6.08e37), the original's direction without its
  `+inf`, so `paper · wash = 0` gives `+0` and not the NaN of `0 · inf`.
- A NaN `v`: `+0`, as for the stroke-mark heaps (the original gives a NaN).

| Claim | Status | Evidence |
|---|---|---|
| The IR program and its Rust and WGSL trees return the model's f32 reading | proof | `program_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` |
| The literal `K_c` rounds to the recorded bits | proof (`native_decide`) | `k_bits` |
| Those bits are Rust's `f32::ln` of the quotient | test | `tests/sumi.rs` (rustc 1.97.1, x86_64, glibc libm); the original uses WGSL `log`, whose value depends on the implementation |
| Transmittance exactly 1 at `v = ±0` | proof (`native_decide`) | `transmit_zero` |
| At `v = 1`, transmittance within 1u of `INK_c / PAPER_c`, relative | proof (`native_decide`) | `transmit_one` |
| Transmittance does not increase with `v` | disproved | `transmit_not_monotone`: on [0, 1], 667, 787 and 1124 places where it rises by 1 ULP |
| Transmittance in (0, 1] for every f32 `v` in [0, 1] | test (exhaustive) | `tests/sumi.rs` |
| The clamp changes nothing where `-87 < a < 87`, which holds on all of [0, 1] | proof; the premise on [0, 1] by test (exhaustive) | `ink_of_within`; `ink_every_f32_v` |
| `+0` wherever `-87 < a` is false, and for a NaN `v`, whatever `paper` and `wash` are | proof | `ink_zero_below`, `ink_of_nan` |
| No NaN and no sign bit (no `-0`) for every `v`, with `paper`, `wash` finite and sign bit clear | proof, given that `exp_ir` is finite and positive on the clamped exponent | `ink_not_negative` |
| That premise, and `T = exp_ir(87)` from `a = 87` on | test (exhaustive over all 2^32 `v`) | `ink_every_f32_v`, `ink_edge_points` (also `paper = wash = f32::MAX` and `0`) |
| Relative error against the real value below 10.33u | assumption (argument) | an error bound for `exp` from takakazu's binary32-real (mathlib, not built here) combined by hand; no composed theorem |
| Measured relative error against the real value | test (exhaustive over v) | at most 3.3644u, 4.4392u, 3.3352u (r, g, b; the measured maxima, rounded up) |
| Generated transmittance vs the CPU reading of the original (`(-v * k).exp()` in Rust f32) | test | all 1,065,353,217 f32 `v` in [0, 1] × 3 channels: at most 1 ULP apart (how many differ: below) |
| GPU (lavapipe) vs generated Rust | test | 15,630,339 values bit-identical |
| The original line on lavapipe gives the bits of its CPU reading | disproved (observed, not asserted) | most of the 15,630,339 values differ (below); WGSL leaves `exp` and `log` to the driver, so no count is asserted |
| Other GPUs; the rest of `fs_sumi` | unknown | not ported |

### Colour and noise helpers

The original WESL module has five functions on `vec2<f32>` and `vec3<f32>`. The generated code
has one function per output component: `oklab_l`, `oklab_a`, `oklab_b` (linear sRGB to OKLab),
`from_oklab_r`, `_g`, `_b`, `luma`, `hash21(px, py)`, `value_noise(px, py)`, and `oklab_cbrt`, the
cube root that `oklab` inlines, exported for its tests. The IR lacks vectors (GAPS.md 25, 31)
and `pow` (GAPS.md 30), so the model:

* computes `fract(x)` as `x - floor(x)` (WGSL's definition of `fract`), with the IR's `floor`
  (GAPS.md 29);
* replaces `pow(max(x, 0), 1.0 / 3.0)` by a cube root: an exact scaling into `[1, 8)` by
  powers of two in seven stages, a cubic, two Newton steps without division and one correction. It
  approximates the real cube root of Ottosson's definition to within 0.9502 ULP (tested on every
  `f32`, not proven) and is not exact, while the original raises to the `f32` `0.33333334`, so
  `oklab` differs from the original by design;
* writes `dot` left to right, `mix(a, b, t)` as `a (1 - t) + b t` (WGSL's definition), and a
  product with a negative coefficient as a subtraction (GAPS.md 32);
* recomputes the shared parts in every component function (`oklab` computes nine cube roots per
  colour).

The CPU reading of the original (`tests/common/color_reading.rs`) makes the same choices for
`dot`, `max`, `fract` and `mix`, and uses Rust's `powf` for `pow`.

In the recorded run the cube root did not make `oklab` more accurate on the CPU than the
original's reading with Rust's `powf`, and made it about 4.4 times slower; on lavapipe it was more
accurate than the original there (measurements below).

| Claim | Status | Evidence |
|---|---|---|
| The IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `oklabLProgram_evalWith`, ..., `cbrtProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` (for every binary32 implementation) |
| `from_oklab` is never below 0; the cube root is `+0` for `x <= 0` and NaN | proof | `fromOklab_not_negative`, `cbrt_of_not_pos` |
| The cube root is exact on every `f32` power of eight and on `n³`, `n < 256`; the literals of its scaling stages are the `f32` powers of two they stand for | proof (`native_decide`) | `cbrt_powers_of_eight`, `cbrt_cubes`, `stage_literals` |
| `luma(1, 1, 1) = 1`; `oklab(1, 1, 1) = (1, +0, 2^-24)`; black maps to `+0`; `value_noise = hash21` on the integers of `[-16, 16]²` | proof (`native_decide`) | `luma_white`, `oklab_white`, `black`, `noise_at_lattice` |
| Rust's `f32::floor` and WGSL's `floor` compute `Binary32.floor` (roundToIntegralTowardNegative) | assumption (evidentc's target semantics; tested by the rows below) | GAPS.md 29 |
| A product with a negated coefficient equals the subtraction, up to the sign of a zero | assumption (argument, tested) | GAPS.md 32; tested bit for bit through `from_oklab` and the next but one row |
| Cube root against the real cube root, every finite `x > 0` | test (exhaustive) | within 0.951 ULP (the measured maximum, rounded up); `+0` on every other pattern but `+inf`, NaN at `+inf` |
| `oklab` on the sRGB grid `k / 255` (2^24 colours) | test | within 3.9e-7 of the original's CPU reading and within 4.8e-7 of the real numbers, per component (the measured maxima, rounded up; per component: below) |
| `oklab` against the original's CPU reading with its cube root line replaced by `oklab_cbrt`, on the sRGB grid | test | bit for bit on every colour and component: the subtractions for negative coefficients change no bit there |
| `from_oklab` on a 256³ grid of the Lab box of the sRGB cube; `luma` on the sRGB grid | test | bit for bit equal to the original's CPU reading; within 2.8e-6 and 9.8e-8 of the real numbers (the measured maxima, rounded up) |
| `hash21`, `value_noise` on 2^26 points, and `value_noise(x, 0.5)` on every `f32` `x` | test | bit for bit equal to the original's CPU reading; every result in [0, 1] |
| lavapipe evaluates the generated WGSL as written, with round to nearest even | disproved (observed, not asserted) | `from_oklab` differs from the generated Rust, while `wgsl_evalF32` and `rust_evalF32` give the two ASTs one value under round to nearest even (with the assumption that rustc computes that, tested by the model vectors); the cause (reassociation, GAPS.md 33) is an observation not in this repository |
| Generated WESL on lavapipe vs generated Rust | test | `hash21`, `value_noise`, `luma` bit for bit; `oklab` within 2.4e-7, `from_oklab` within 9.6e-7, the cube root within 1 ULP and of the same sign (the measured maxima on the tested inputs, rounded up; not a bound; how many differ: below) |
| Other GPUs and drivers | unknown | |

### Brush stroke

`cv_stroke_lift(speed) = mix(0.5, 0.05, speed)` and `cv_stroke_width(t, speed, wide, half_len)`,
the product of a swelling at the entry, a thinning towards the exit and a rounded corner at the
entry. The model writes `mix` and `smoothstep` by their WGSL definitions with one rounding per
operation (GAPS.md 35), `t - (-1)` as `t + 1` (GAPS.md 32), and `pow(w, 2.0)` as `w * w`, the
one place where the arithmetic of the original is not kept (GAPS.md 30). The CPU reading of the
original (`tests/common/brush_reading.rs`) makes the same choices for `mix` and `smoothstep` and
uses Rust's `powf` for `pow`.

| Claim | Status | Evidence |
|---|---|---|
| The IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `liftProgram_evalWith`, `widthProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` (for every binary32 implementation) |
| Each clamp returns 1, 0 or its argument when that is in range | proof | `clamp01_cases` |
| `cv_stroke_lift(0) = 0.5`, `cv_stroke_lift(1) = 0.05`; `cv_stroke_width(-1, ...) = 0x3F25E355` on 9216 grid points | proof (`native_decide`) | `lift_ends`, `width_at_entry` |
| `t - (-1)` as `t + 1` | assumption (argument, tested) | IEEE 754 defines `a - b` as `a + (-b)` |
| Generated vs the CPU reading with `pow` read as `w * w` | test | bit for bit: `cv_stroke_lift` on every f32, `cv_stroke_width` on a grid, 10^7 random inputs and every f32 `t` at one setting |
| Generated vs the CPU reading with `pow` as Rust's `powf` | test | within 4 ULP on the grid and 10^7 random inputs (the measured maximum; not a bound); it differs on 484 of these 10,732,088 inputs (printed, not asserted) |
| Rust's `powf(w, 2)` is `w * w` for every f32 `w` in [0, 1] with this libm | disproved (observed, not asserted) | correction: this file stated it as tested, and the row above as bit for bit (0 ULP). The compiler had replaced `powf(w, 2.0)` by `w * w`, so the test compared `w * w` with itself. With the call kept, 386,499 of the 1,065,353,217 `w` differ, each by 1 ULP |
| GPU (lavapipe) vs generated Rust | test | bit for bit on 5,286,305 inputs, both functions |
| The original WGSL on lavapipe gives the bits of its CPU reading | observed false (printed, not asserted; under `cpu_gpu_measured`) | it differs (below): lavapipe's `mix` and `smoothstep` are not the formula |
| Other GPUs | unknown | |

### Colour grading

`grading_in(temperature)` (sRGB to Rec. 2020 and the CIECAT16 white balance), `grading_out()`
(back to sRGB) and `white_balance(temperature) = grading_out() grading_in(temperature)`, entry by
entry (`grading_in_ij`, `grading_out_ij`, `white_balance_ij`, GAPS.md 31), and the three computed
vignette parameters `vignette_mid_point`, `vignette_radius`, `vignette_aspect` (the fourth is the
feather itself). The model keeps glam 0.33's order of the matrix products (read from glam's
source; an assumption about the glam the original builds with), writes each negative literal
`-c` as the IR's negation of `c`, as Rust reads it (GAPS.md 32), and `f32::max` / `f32::min`
with a literal as one comparison that returns the literal on a NaN (GAPS.md 37). The tests
compile the copy of the original (`crates/original/koukan-art/src/grading.rs`) on a stand-in for
glam (`tests/common/glam_shim.rs`), which computes in glam's order. `vignette_at` (real powers)
and `LUMINANCE_REC2020` are not ported.

One value differs from the original on purpose (koukan #33). The original states no range for
`roundness`, and for every `roundness < 0` its radius is a NaN (the `sqrt` of a negative `oval`),
which as the exponent of a `powf` would make the whole frame NaN. Upstream Filament documents
`roundness` on [0, 1] and clamps it (`saturate` in `FView::setVignetteOptions`); the port's
source, `getVignetteParameters`, has no clamp. `vignette_radius` now takes a negative roundness
as `+0`, the lower end of that clamp:

- `roundness` in [0, 1], `-0` included (and every `0 ≤ roundness`): no bit changes.
- `roundness < 0`, `-inf` included: the radius at `+0`, `6 (1 + 4 (1 - feather))` rounded as the
  formula does, where the original gives a NaN.
- `roundness > 1` and a NaN: the radius at 1, as before and as the original gives (its `min(·,
  0.5)` already does what the upper end of the clamp would). Whether upstream's `saturate` maps a
  NaN to 0 or to 1 is not checked here.

`vignette_mid_point` and `vignette_aspect` still use the roundness as given, as the original does,
so outside [0, 1] they extrapolate; they are finite there and are not changed.

| Claim | Status | Evidence |
|---|---|---|
| The 30 IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `gradingInProgram_evalWith`, `gradingOutProgram_evalWith`, `whiteBalanceProgram_evalWith`, `vMidProgram_evalWith`, `vRadiusProgram_evalWith`, `vAspectProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` |
| A NaN or `-0` temperature gives `grading_in(+0)`; above 1 `grading_in(1)`, below -1 `grading_in(-1)` | proof (the NaN cases on four bit patterns by `decide`); test on the 257 NaN temperatures of `tests/grading.rs` | `gradingK_of_unordered`, `gradingIn_of_above`, `gradingIn_of_below`, `gradingIn_unordered`; `matrices_against_original` |
| `0 - c` equals the negation `-c` that the programs use, for every negative literal | proof (`native_decide`) | `neg_literals_exact` |
| `white_balance(0)` is not the identity (diagonal 1 + 1.55e-4, 1 - 5.2e-7, 1 + 5.4e-4) | proof (`native_decide`) | `white_balance_zero` |
| The original computes in glam 0.33's order, without fused multiply-add | assumption | glam's source, read by hand |
| `grading_in`, `white_balance`, `grading_out` vs the original | test | bit for bit on 133,234,698 temperatures (every 16th f32 in [-1, 1], every 2^16-th bit pattern, the edges) |
| Vignette parameters vs the original | test | bit for bit on 10,004,096 inputs, including NaN, sizes 0 and `u32::MAX`; the radius where `roundness < 0` against the original at roundness `+0` (the original gives a NaN there, asserted) |
| The radius: unchanged where `0 ≤ roundness`; that at `+0` where `roundness < 0`; that at 1 above 1 and for every NaN | proof | `vRadius_of_not_neg`, `vRadius_of_neg`, `vRadius_of_not_lt_half` (every binary32 implementation); `vRadius_of_nonneg`, `vRadius_of_lt_zero`, `vRadius_of_above_one`, `vRadius_of_nan` (`Binary32.rne`) |
| The same on every `f32` roundness, and no NaN | test (exhaustive over the roundness) | `radius_every_roundness`: all 2^32 bit patterns with feather 0, 0.5 and 1 |
| GPU (lavapipe) vs generated Rust | test | `grading_out` bit for bit, `vignette_mid_point` and `vignette_radius` bit for bit on 2^20 random inputs on the grid 2^-15, not tested on every `f32` (asserted: no mismatch); on 2^20 random inputs on the grid 2^-24, `vignette_radius` within 4 ULP (the measured maximum; not a bound); matrix entries within 1.7e-6, `vignette_aspect` within 2.0e-3 (the measured maxima, rounded up; not a bound) |
| Other GPUs | unknown | |

### Stroke marks

Four functions of koukan-art's `marks.wgsl`: `cv_stroke_bend` (the cross coordinate of a curving
stroke), `cv_stroke_split` (how much paint is left where a fast stroke breaks up into its
bristles), `cv_stroke_paint` (the height of the paint layer across and along the stroke) and
`cv_stroke_outline` (the softened coverage of a rounded rectangle whose half width wobbles by the
argument `ragged`). `cv_stroke_lift` and `value_noise`, which the original imports, are those of
the brush and colour kernels. The model writes `mix`, `smoothstep`, `clamp`, `max` and `min` as for
the brush stroke, `abs(x)` as `x < 0 ? -x : x` (it differs from `abs` only on `-0`), `step(e, 0.5)`
as `e < 0.50000006 ? 1 : 0` (exact on every `f32`, GAPS.md 40), `length` of a pair as
`sqrt(x * x + y * y)`, `pow(w, 2.0)` as `w * w`, and `exp` as evidentc's `exp` program, clamped at
`87` (GAPS.md 39).

`cv_stroke_paint` is not generated as one function: the IR has no `sin` and no `pow` with a
non-integer exponent (GAPS.md 38). Six generated parts (`cv_stroke_paint_along`, `_exponent`,
`_phase`, `_start_heap`, `_end_heap`, `_compose`) are composed by the caller with its own `pow` and
`sin`; `tests/marks.rs` shows the composition (`paint_generated`).

| Claim | Status | Evidence |
|---|---|---|
| The nine IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `bendProgram_evalWith`, ..., `composeProgram_evalWith`, `startHeapProgram_evalWith`, `endHeapProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` |
| `abs` as written is `-x` below 0 and `x` otherwise | proof | `absR_cases` |
| `0.50000006` is the `f32` after `0.5` | proof (`decide +kernel`) | `step_edge_bits` |
| `e < 0.50000006` is `step(e, 0.5)` on every `f32` `e` | test (exhaustive) | `step_matches_wgsl_step` |
| `x - (-s)` as `x + s` | assumption (argument, tested) | IEEE 754 defines `a - b` as `a + (-b)` |
| `cv_stroke_bend`, `cv_stroke_split`, `cv_stroke_outline` vs the CPU reading of the original | test | bit for bit on 10^7 random inputs each (every argument random) and every combination of seven edge values for every argument but `ragged` |
| The composed `cv_stroke_paint` vs the CPU reading with the model's `pow(w, 2.0)` and `exp` | test | bit for bit on 15,764,801 inputs |
| The composed `cv_stroke_paint` vs the CPU reading with Rust's `powf` and `exp` | test | never NaN in only one; within 32768 ULP, and within 1.2e-7 on the inputs in the test's ranges (the measured maxima, rounded up; not a bound) |
| GPU (lavapipe) vs generated Rust | test | on 2^20 random inputs: `cv_stroke_bend` and the six paint parts bit for bit; `cv_stroke_split` within 571 ULP, `cv_stroke_outline` within 65536 ULP (the measured maxima; not a bound) |
| Other GPUs | unknown | |

### Tone steps of a woodblock print

`print_steps(l, steps, soft) = (floor(s) + smoothstep(0.5 - soft, 0.5 + soft, fract(s))) / steps`
with `s = l · steps`: the lightness `l` (0 to 1) gathered into `steps` flat tones, the border
between two tones softened over a width set by `soft`. In the original, `steps` and `soft` are
fields of a parameter struct that the library does not set; here they are arguments, and no values
of the original's callers are used. The tests choose their own ranges: `steps` in {3, 4, 5, 6, 8},
`soft` in [0, 0.5), `l` in [0, 1] (and every `f32` bit pattern of `l` at one setting). The model
writes `floor` and `fract` as the colour helpers do (GAPS.md 29) and `smoothstep` and `clamp` as
the brush stroke does (GAPS.md 35). WGSL leaves the built-in `smoothstep` indeterminate for
`soft <= 0`; the formula is defined there and gives NaN where `fract(s) = 1/2` (GAPS.md 42). The
CPU reading of the original (`tests/common/print_reading.rs`) uses Rust's `f32::floor`.

| Claim | Status | Evidence |
|---|---|---|
| The IR program and its Rust and WGSL trees return the model's f32 reading | proof | `program_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` (for every binary32 implementation) |
| `print_steps(0, n, soft) = +0` and `print_steps(1, n, soft) = 1` for `n` in 1 to 16 and `soft` in `{0, 1/64, ..., 1/2}` | proof (`native_decide`) | `ends` |
| `print_steps(1/8, 4, 0)` is NaN | proof (`native_decide`) | `nan_at_half` |
| Rust's `f32::floor` and WGSL's `floor` compute `Binary32.floor` | assumption (evidentc's target semantics; tested by the next rows) | GAPS.md 29 |
| Generated vs the CPU reading of the original | test | bit for bit on 20,404,480 inputs in the ranges above and on every `f32` `l` at (5, 1/8); NaN only at `soft = 0`; every result with `soft > 0` in [0, 1] |
| GPU (lavapipe) vs generated Rust | test | bit for bit on 5,406,880 inputs |
| The original WGSL on lavapipe gives the bits of its CPU reading | observed false (printed, not asserted; under `cpu_gpu_measured`) | it differs (below) |
| An error bound against the same formula over the real numbers; other GPUs | unknown | measured only (below) |

### Pond reflection

The "envelope" technique of the impressionist painting styles paints still water seen from above
with the colours of the sky and the clouds it reflects. The original (the pond function of
koukan-art's `impression.wgsl`) first reads a texture to decide whether to apply the reflection,
then computes, with `lab = oklab(max(c, 0))`:

```
cloud = smoothstep(0.45, 0.75, value_noise(p / (pond.y, 0.45 pond.y) + 911))
refl  = mix((clamp(lab.L + 0.12, 0.35, 0.7), 0.012, -0.07), (0.86, 0.025, 0.012), cloud)
out   = max(from_oklab(mix(lab, refl, pond.x (1 - 0.6 night))), 0)
```

Only this arithmetic is ported, as `envelope_pond_r`, `_g`, `_b(c.r, c.g, c.b, p.x, p.y, pond.x,
pond.y, night)`. The texture reads (`textureDimensions`, `bundle_at`, `kind_of`, `sb_base`,
`sb_under`), the decision they feed and the computation of the reference-scaled position `p` stay
with the caller, which calls these functions only where the original applies the reflection.
`pond.x` (the weight of the reflection) and `pond.y` (the size of the clouds) are fields of a
parameter struct that the library does not set, and `night` is a uniform in the original; all are
arguments, and no values of the original's callers are used. The tests choose their own ranges:
colour components in [-0.25, 1.25], `p` in [0, 4096)², `pond.x` in [0, 1], `pond.y` in [0.5, 64],
`night` in [0, 1]. The original divides by `pond.y`, so `pond.y = ±0` and tiny positive values
(`1e-38`) give a NaN in every component, even with `pond.x = 0`, and nothing in the original or
here bounds `pond.y` (koukan #33). The port floors it: where `0 ≤ pond.y < 0.001` (`-0` included)
or `pond.y` is a NaN, `pond.y` becomes `0.001`, like the brush's `max(half_len, 0.001)`. Every
other `pond.y` is used as given, so on [0.5, 64] (every `pond.y` from `0.5` up) no bit changes,
and a negative `pond.y` keeps its earlier value, a NaN where it gave one (`-1e-38` with `p ≠ 0`);
no claim is made for negative `pond.y`. The floor makes the components finite at the tests'
positions; a `p` large enough that `p / 0.001` overflows is not tested. `oklab`, `from_oklab` and `value_noise` are spliced from the colour helpers'
programs (so `pow(x, 1/3)` is their cube root and negative coefficients are subtractions),
`smoothstep` and `clamp(x, 0, 1)` are the brush stroke's, `-0.07` is the IR's negation of `0.07`.
Each component function recomputes the whole colour (three cube roots and the noise; GAPS.md 31).
The kernel check of the three programs (`programs_checked`) took about 10 GB of memory on Lean
v4.19.0, and the whole module 2.80 GiB at the pin `6c33f2d`, each measured once by hand (GAPS.md 43);
`check.sh` still builds this module alone.

| Claim | Status | Evidence |
|---|---|---|
| The three IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `rProgram_evalWith`, `gProgram_evalWith`, `bProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` (for every binary32 implementation) |
| No component is below 0 | proof | `not_negative` (every interface on which `0 < 0` is false) |
| With `pond.x = 0` the result is `from_oklab(oklab(c))`, on 1000 points | proof (`native_decide`) | `zero_weight` |
| The floor of `pond.y` changes nothing where `0.001 < pond.y` or `pond.y < 0`; so from `0.5` on and for every negative `pond.y` the result is the reading without the floor | proof | `floorY_of_kept` (every binary32 implementation); `pond_kept_of_le_half`, `pond_kept_of_neg` (`Binary32.rne`) |
| Where `0 ≤ pond.y < 0.001` and for a NaN, the result is that at `pond.y = 0.001` | proof | `floorY_of_low` (every binary32 implementation); `pond_floor_of_low`, `pond_floor_of_nan` (`Binary32.rne`) |
| At those `pond.y` the result is not NaN, and the original's is NaN at `±0` | test | `floor_boundary`: 10 floored and 6 kept `pond.y` on 1,500 colour, position, weight and night combinations |
| Negative coefficients as subtractions | assumption (argument, tested) | GAPS.md 32; tested through the whole function by the next row |
| Generated vs the CPU reading of the original with its cube root line replaced by the generated cube root | test | bit for bit on 10,065,536 inputs in the ranges above (a grid of 65,536 and 10^7 random) |
| Generated vs the CPU reading of the original (`pow` as Rust's `powf`) | test | no NaN; within 6.0e-6 per component on the same inputs (the measured maximum, rounded up; not a bound) |
| GPU (lavapipe) vs generated Rust | test | within 1.5e-6 per component on 1,114,112 inputs, no NaN on one side alone (the measured maximum, rounded up; not a bound) |
| The texture decision, other GPUs, an error bound against the real numbers | unknown | not ported, not tested, not proved |

### Pigment mixing

Three functions of koukan-art's `pigment.wgsl`, on reflectances in linear RGB:

```
pg_ks(r)       = (1 - c) (1 - c) / (2 c)        c = clamp(r, 0.005, 0.995), per channel
pg_km(a, b, t) = (1 + k - sqrt(k k + 2 k)) w    w = max(1, the six channels of a and b),
                                                k = mix(pg_ks(a / w), pg_ks(b / w), t)
pg_body(k, s)  = 1 + q - sqrt(q q + 2 q)        q = k / max(s, 1e-4), per channel
```

`pg_ks` and `pg_body` compute each channel from that channel alone, so one scalar function each
(`pg_ks(r)`, `pg_body(k, s)`, the latter for one channel of the original's `Pigment`) is the whole
function, called once per channel. Each channel of `pg_km` depends on all six input channels
through `w`, so it is one function per output channel (`pg_km_r`, `_g`, `_b`, GAPS.md 31). `max`
is WGSL's definition `(a < b) ? b : a`, also for two variables, which on a NaN is not IEEE 754
`maxNum` (GAPS.md 44); `mix` and `clamp` are written by their definitions (GAPS.md 35). `pg_film`
(it needs `tanh`), `pg_lay` and the rest of the file are not ported. The original's callers are
not part of the library; the tests choose their own ranges: for `pg_km` colour channels in [0, 4]
(values above 1 are lit colours; the bound 4 is a choice) and `t` in [0, 1], for `pg_ks` every
`f32`, for `pg_body` `k` in [0, 10] and `s` from 1e-5 to 10 with the bit patterns next to 1e-4,
and NaN, ±0 and ±inf in separate edge sets.

| Claim | Status | Evidence |
|---|---|---|
| The five IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `ksProgram_evalWith`, `kmRProgram_evalWith`, `kmGProgram_evalWith`, `kmBProgram_evalWith`, `bodyProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` (for every binary32 implementation) |
| A NaN in `a.r` makes `w = 1`; a NaN in `b.b` is skipped | proof | `scale_of_unordered_first`, `scale_of_unordered_last` (every interface on which the NaN compares false) |
| The original's vector operations act per channel, so per-channel functions are the whole function | assumption (argument, tested) | WGSL's componentwise operations; tested by the next rows |
| Generated vs the CPU reading of the original | test | bit for bit on every `f32` (`pg_ks`), on 12,657,205 in-range and 423,296 edge inputs (`pg_km`) and on 13,447,171 in-range and 41,009 edge inputs (`pg_body`); no NaN in range |
| GPU (lavapipe) vs generated Rust, in range | test | `pg_ks` bit for bit on 6,417,483 values; `pg_km` and `pg_body` within 2.1 and 2.0 ULP of `1 + k` (times `w`) on 1,095,451 and 1,481,253 results, no NaN on one side alone (the measured maxima, rounded up; not a bound) |
| The original WGSL on lavapipe gives the bits of its CPU reading | observed false (printed, not asserted; under `cpu_gpu_measured`) | it equals the generated WESL in range, and both differ from the CPU (below) |
| Real-number Kubelka–Munk reflectance `R(q) = 1 + q - √(q q + 2 q)`, `q ≥ 0`: equal to `1 / ((1 + q) + √(q q + 2 q))` and its two other spellings; `0 < R(q) ≤ 1`; `R(q) ≤ 1 / (1 + q)`; strictly decreasing | proof (mathlib) | `lean/km-real`: `refl_eq_reflB`, `reflC_eq_reflB`, `reflD_eq_reflB`, `refl_pos`, `refl_le_one`, `refl_le_inv`, `refl_strictAntiOn`; axioms `propext`, `Classical.choice`, `Quot.sound` only. About the real numbers only; says nothing about how `f32` rounds any of the forms |
| An error bound against the real numbers; other GPUs | unknown | measured only (below) |

#### Stable reflectance (not in the original)

`1 + q - sqrt(q q + 2 q)` cancels at large `q`: `pg_body(9.350367546081543, 2.733606015681289e-05)`
is `-0.0078125`, where the real value is about `5.347e-06`. Four more functions,
`pg_km_stable_r`, `_g`, `_b` and `pg_body_stable`, are the same with the reflectance written

```
R(q) = q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q (q + 2)))
```

so `+inf` gives `+0`, `±0` give 1, a NaN gives a NaN, and every `q < 0` gives `sqrt(q)`, a NaN in
IEEE 754. Above about `q = 1.84e19`, `q (q + 2)` overflows to `+inf` and the result is `+0`
rather than the real value (about `1/(2q)`); the vectors pin `q = 2^100` to `+0`. For `q ≥ 0` it is the same real number as the original's expression (`((1 + q) - sqrt(q q + 2 q)) ((1 + q) + sqrt(q q + 2 q)) = 1`), proven over the real numbers in `lean/km-real` (`refl_eq_reflB`, `reflC_eq_reflB`).
The existing functions are unchanged and stay the default.

| Claim | Status | Evidence |
|---|---|---|
| The four IR programs and their Rust and WGSL trees return the model's f32 reading | proof | `kmStableRProgram_evalWith`, `kmStableGProgram_evalWith`, `kmStableBProgram_evalWith`, `bodyStableProgram_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` |
| The guard's values at `±inf`, `±0`, a NaN, `-1`, the smallest negative subnormal and `-inf`; the counterexample (`-0.0078125` against `0x36B36D2E`) | proof (`Binary32.rne`) | `stable_edges`, `stable_counterexample` (`decide +kernel`) |
| Generated vs the hand-written candidate with its guard | test | bit for bit on every `f32` `q` (`pg_body_stable(q, 1)`) and on the in-range and edge inputs of `pg_km` and `pg_body` |
| Positive, at most 1, never increasing, at most 4 ULP from the real `R(q)` | test | every 64th `f32` `q` in [0, 2^17] (`f64` oracle; measured maximum 2 ULP; not a bound) |
| GPU (lavapipe) vs generated Rust | test | bit for bit on 6,199,848 in-range results of `pg_body_stable` and 1,095,451 in-range inputs of `pg_km_stable_*`; the 2,089,011 and 279,936 edge results are printed, not compared |
| On other GPUs: `sqrt` of a negative value is a NaN, `+inf` gives `+0`, a NaN gives a NaN | unknown | WGSL lets an implementation assume no NaN or infinity |
| Accuracy for `q` in (2^17, 1.84e19] | unknown | not measured in this repository |
| The real value for `q` above about `1.84e19` | unknown | the result is `+0` there (overflow of `q (q + 2)`), where the real value is about `1 / (2 q)`; the vectors pin `q = 2^100` only |

## Measurements (printed, not asserted)

The tests print these numbers; `check.sh` does not compare them with anything. They come from one
run of `bash check.sh cpu gpu` (rustc 1.97.1, x86_64-unknown-linux-gnu, glibc; Mesa lavapipe
25.2.8, llvmpipe with LLVM 20.1.2) and may differ on another compiler, libm or driver without
anything being wrong: several depend on the compiler, the libm or the driver, and an assert of
them would fail on a correct one. The tables above state only what the tests assert.

- Sky, `rayleigh_nm` on every f32 in 360 to 830 nm: the largest relative error, 7.9533u, is at
  504.44666 nm, the largest error in ULP, 6.9528, at 531.59454 nm; 2,628,476 results (25.79%) are
  the f32 nearest to `K / λ⁴`.
- Sky, the original built with optimization: it differs from the generated code by 1 ULP on 5 of
  the 10 bands (k = 0, 1, 2, 5, 9) and equals it on the others, because LLVM folds `powi(x, 4)` of
  the constant `x` to one rounding of `x⁴` computed in f64. The largest relative error against
  `K / λ⁴` is 3.7414u for both (band 8, where they agree); where they differ, the original is
  closer on bands 1, 2, 5 and 9, the generated code on band 0.
- Sky on lavapipe: `rayleigh_nm` equals the generated Rust bit for bit on all 10,190,849 inputs
  (largest distance 0 ULP, against the asserted 42).
- Water, the copy of the private `tick`: where both results are NaN, 4,006,366 cells differ in NaN
  payload or sign in the release build, 0 in the debug build. When `before[k]` and `keep[k]` are
  both NaN, in the release build the original returns the payload of `keep[k]` and the generated
  function that of `before[k]`; in the debug build both return that of `before[k]`.
- Water, a drop on the border row: the lift is 1e-2; after 1200 steps the energy is 1.58e-4,
  against 4.6e-20 for the same drop in the middle after 1201 steps.
- Sumi, every f32 `v` in [0, 1]: the CPU reading of the original has a largest relative error of
  3.0874u, 4.0099u, 2.9856u (r, g, b) and no place where the transmittance increases with `v`.
  The result is the f32 nearest to the real value for 98.83%, 98.72%, 98.93% of `v` (generated)
  and 99.03%, 98.89%, 99.13% (original). The generated transmittance differs from the original's
  on 5,423,195 (0.509%), 5,375,705 (0.505%) and 5,218,264 (0.490%) of the `v`; the whole line on
  10^7 uniform random inputs per channel on 9.22%, 9.10% and 8.63% (larger because uniform `v`
  are mostly near 1, where the bit patterns of [0, 1] are few).
- Sumi on lavapipe: the original line differs from its CPU reading on 13,601,436 of 15,630,339
  values, by at most 11 ULP, and from the generated code by at most 11 ULP. On the `v` sweep its
  relative error against the real value reaches 8.8537u, that of the generated code 4.1553u.
  At two `v` outside those inputs, with the bit patterns `0x3F0C7E05` and `0x3DF6A13E` (paper and
  wash 1), the generated WESL differs from the generated Rust by 1 ULP, in g and in b; there it
  equals the CPU reading that multiplies the two literals `K` and `log2 e` first (GAPS.md 33).
- Colour, the cube root on every finite `x > 0`: the largest error against the real cube root is
  0.9502 ULP (at x = 6.37039e-39, a subnormal), and the result is the f32 nearest to it for
  88.41% of `x`. The original's `pow(x, 1.0 / 3.0)`, read as Rust's `powf` with the f32 exponent
  0.33333334, is within 16.61 ULP and nearest for 4.83%; the two differ on 95.17% of `x`, by at
  most 17 ULP.
- Colour, `oklab` on the sRGB grid `k / 255`: it differs from the original's CPU reading on
  13.35% (L), 34.92% (a), 22.16% (b) of the colours, by at most 1.79e-7, 3.87e-7, 1.79e-7. The
  largest error against the real numbers is 1.550e-7, 4.720e-7, 1.814e-7 for the generated code
  and 1.506e-7, 4.125e-7, 1.814e-7 for the original's reading, so the generated `oklab` is not
  more accurate on the CPU. The round trip `from_oklab(oklab(c))` is within 2.98e-6 of `c` for
  both. `from_oklab` and `luma` are at most 2.77e-6 and 9.77e-8 from the real numbers.
- Colour on lavapipe: the generated WESL differs from the generated Rust on 22, 79, 53 of
  2,097,152 colours for `oklab` L, a, b, on 825,834, 846,316, 706,508 of 2,097,152 points for
  `from_oklab` r, g, b (by up to 9.54e-7), and on 85 of 8,355,844 cube roots, by 1 ULP. The
  original there: `hash21` and `value_noise` equal the generated code; `oklab` and `luma` reach
  6.41e-7 from the real numbers on the sRGB grid `k / 127` (generated: 4.47e-7; on the CPU, same
  grid, 4.47e-7 and 4.15e-7), and its cube root line 45 ULP on normal and 2.0e8 ULP on subnormal
  inputs (generated: 0.946 ULP).
- Colour speed (`benches/speed.rs`, CPU, x86_64, rustc 1.97.1; three runs, medians of 31
  alternating batches): the three `oklab` functions take 140 ns per colour against 32 ns for the
  original's reading (4.4 times); three generated cube roots 47 ns against 15 ns for three `powf`
  (3.2 times); the original's reading with its cube root line replaced by `oklab_cbrt`, which
  computes three cube roots per colour instead of nine, 51 ns (1.6 times). So of the factor 4.4,
  about 2.8 is the recomputation of GAPS.md 31 and about 1.6 the cube root. With the previous
  scaling of 15 stages (same results: the cube root was equal bit for bit on all 2^32 inputs,
  measured once), the same rows were 279, 92 and 99 ns (8.7, 6.2 and 3.1 times).
- Colour speed, the target of 2 times the original's `oklab`: not reached. 2 times is 64 ns per
  colour for nine cube roots, and the three-root reading above already takes 51 ns. Tried and
  rejected: two Newton steps instead of three (the cube root stays within 0.9502 ULP on every
  finite `x > 0`, and `oklab` took 121 ns, 3.8 times, but the error of `oklab` a against the real
  numbers on the sRGB grid rose from 4.720e-7 to 4.807e-7, above the asserted 4.8e-7); a minimax
  polynomial with one Newton step (on every `f32` of `[1, 8)`: 2.08 ULP for degree 4, 0.996 ULP for
  degree 5, above the asserted 0.951; degree 6, 0.947 ULP, was neither timed nor checked against the
  `oklab` bounds); evaluating the cubic by Estrin's scheme or the Newton step
  as `(x z)(z z)` (within 3% of the speed of the code above). Fewer stages of this kind cannot
  cover the exponents (`KoukanEvident.Color.stages`). What would reach it: several results per
  program (in evidentc at the pin, not used here; GAPS.md 31), measured by the 51 ns reading above
  (1.6 times), and a cube root or a bit cast from `f32` to `u32` in the IR (takakazu #440), which
  would replace the seven stages.
- Brush: on the grid and 10^7 random inputs, the largest relative error of `cv_stroke_width`
  against the same formula over the real numbers is 383.66u for the generated code and for the
  original's reading with `powf`; the error comes from the rounded corner near `w = 1`, where
  `sqrt(1 - w²)` amplifies the rounding of `w`. The two differ on 484 of the 10,732,088 inputs: by
  1 ULP on 369, 2 on 93, 3 on 19 and 4 on 3, the last with `w` between 0.995 and 0.999.
- Brush on lavapipe: the hand copy of the original differs from its CPU reading on 316,991 of
  5,286,305 results of `cv_stroke_lift` (at most 6 ULP) and on 143,136 of `cv_stroke_width`;
  16,382 of these are a NaN `t`, where lavapipe gives 0.648 and the formula NaN.
- Grading: the largest absolute error of an entry against the same formulas over the real
  numbers is 1.457e-6 (`grading_in`) and 1.693e-6 (`white_balance`), for the generated code and
  the original alike (they are equal).
- Grading on lavapipe: the entries of `grading_in` and `white_balance` differ from the generated
  Rust on 8% to 99% of 524,295 temperatures, by at most 1.606e-6; entries near 0 change sign.
  `vignette_aspect` differs on 118,378 of 2^20 inputs, at most 1.953e-3 (one ULP of a quotient
  near 16384, after a cancellation). Whether lavapipe fuses or reassociates is not isolated
  (GAPS.md 33). `vignette_radius` differs on 108,917 of 2^20 random (roundness, feather) in
  [0, 1)² on the grid 2^-24, by at most 4 ULP (3.815e-6); on these inputs it equals the CPU
  reading with the two literals of `1 - (1 + 4 (1 - feather))` cancelled.
- Brush speed (CPU, three runs): the brush stroke takes 0.92 to 0.94 times as long as the
  original's reading, which here calls the libm's `powf`. An ordinary build compiles
  `powf(w, 2.0)` to `w * w`, and the generated code then takes 1.36 to 1.41 times as long as the
  reading. The 1.27 stated here before was measured that way. The generated code did not get faster.
- Grading speed (CPU, one run): the nine `white_balance` entries take 6.7 times as long as the
  original's `Mat3` (each entry recomputes the product, GAPS.md 31); the three vignette parameters
  0.86 times.
- Stroke marks, CPU: `cv_stroke_paint` composed from the generated parts with Rust's `powf` and
  `sin` differs from the original's reading (which uses libm `powf` and `exp`) on 58,181 of
  15,764,801 inputs (57,769 with `pow(w, 2.0)` compiled to `w * w`, as stated here before), by at
  most 32768 ULP and, on in-range inputs, at most 1.192e-7. Against a real-number evaluation both
  have the same largest error, 3.243e-6.
- Stroke marks on lavapipe (2^20 inputs per kernel): the generated `bend` and paint parts equal
  the generated Rust bit for bit; `split` differs on 3,142 inputs (at most 571 ULP, 1.07e-6) and
  `outline` on 3,959 (at most 65536 ULP, 7.73e-5). The original WGSL on lavapipe differs from its
  own CPU reading on 0 (`bend`), 31,405 (`split`), 14,410 (`outline`) and 356,860 (`paint`)
  inputs. Paint composed with the GPU's `pow` and `sin` differs from the original on the GPU on
  222,624 inputs. Fusion or reassociation is not isolated.
- Stroke marks speed (one run; `paint` on the CPU three runs): on the CPU the generated code takes
  1.01 (`bend`), 0.87 (`split`), 1.43 (`outline`) and 0.84 to 0.85 (`paint`) times as long as the
  original's reading. The reading of `paint` calls the libm's `powf` here too; with `powf(w, 2.0)`
  compiled to `w * w` the ratio is 0.99 to 1.04 (0.87 was stated here before). On lavapipe 0.94, 1.23, 1.10 and 1.11 times as long as the original WGSL.
- Tone steps, CPU: on the 20,404,480 grid and random inputs with `soft > 0` among them, the
  largest absolute difference of the generated code (equal to the original's reading) from the
  same formula over the real numbers is 2.370e-5 (where it occurs is not printed).
- Tone steps on lavapipe: the hand copy of the original differs from its CPU reading on 118,755 of
  5,406,880 inputs: 77,397 with `l` in [0, 1] (16 of them at `soft = 0` with a NaN on one side; the
  rest by at most 1.2e-7), and 41,358 with `l` outside [0, 1] (39,322 of them with a NaN on one
  side; in the cases inspected, `l · steps` overflows and lavapipe gives inf, the formula NaN). The
  generated WESL equals the generated Rust on all of them.
- Pond reflection, CPU, on the 10,065,536 inputs of `tests/pond.rs`: the generated code differs
  from the original's reading on 25.97%, 26.89%, 22.19% of the results (r, g, b), by at most
  5.96e-6, 3.22e-6, 2.50e-6, and by at most 1280, 424, 480 ULP where both results are at least
  1/64 (near 0 the cancellation in `from_oklab` makes the ULP distance meaningless). The cause is
  the cube root alone: with the reading's cube root line replaced by the generated one, no result
  differs. Against the same formula over the real numbers (the real cube root; the noise is the
  `f32` reading's, since its hash depends on `f32` rounding by design) the largest absolute errors
  are 5.137e-6, 2.774e-6, 1.917e-6 (generated) and 5.137e-6, 2.582e-6, 1.796e-6 (the reading).
- Pond reflection on lavapipe (1,114,112 inputs): the generated WESL differs from the generated Rust
  on 681,758, 668,845, 542,516 results (r, g, b), by at most 1.43e-6, 8.94e-7, 7.75e-7. The hand
  copy of the original differs from its CPU reading on 963,359, 964,243, 891,131 results, by at
  most 6.91e-6, 3.58e-6, 2.62e-6, and from the generated WESL by at most 6.68e-6, 3.34e-6,
  2.74e-6. Whether lavapipe fuses or reassociates is not isolated (GAPS.md 33).
- Pigment, CPU, against the same formulas over the real numbers (`f64`, the literals as decimals;
  `1 + k - sqrt(k k + 2 k)` evaluated as `1 / (1 + k + sqrt(k k + 2 k))`, the same real number
  without the cancellation): `pg_ks` on every `f32` in [0.005, 0.995] is within 31.76u
  (relative; the clamp bound 0.995 is itself rounded to `f32`, which alone moves `pg_ks(0.995)` by
  about 32u); `pg_km` on its 12,657,205 in-range inputs is within 3.862e-5, 3.828e-5, 3.794e-5
  (r, g, b, absolute); `pg_body` on its 13,447,171 in-range inputs within 7.818e-3 (absolute).
  The subtraction `1 + k - sqrt(k k + 2 k)` alone (`pg_body(k, 1)`), on every `f32` `k` in
  [0, 1e5], by range of `k`: the largest absolute and relative errors are 8.94e-8 and 1.5u below
  2^-20, 1.02e-7 and 2.0u in [2^-20, 1/64), 1.71e-7 and 10.1u in [1/64, 1), 2.55e-6 and 1428u in
  [1, 16), 1.04e-5 and 2.9e4u in [16, 99) (`pg_km` reaches `k` of about 99 at the clamp bound
  0.005), and 7.82e-3 and 2.6e10u in [99, 1e5] (`pg_body` with `s` at its floor 1e-4). So the
  cancellation is at large `k`, where the result is small, not at small `k`.
- Pigment on lavapipe: the generated WESL differs from the generated Rust on 136,357, 136,107,
  136,041 of 1,095,451 in-range results of `pg_km_r`, `_g`, `_b` (by at most 3.05e-5, 2.03 ULP of
  `1 + k` times `w`) and on 128,719 of 1,481,253 of `pg_body` (by at most 7.81e-3, 2.00 ULP of
  `1 + q`; some with the other sign), and on 22,360, 26,016, 26,056 of 279,936 `pg_km` edge
  results; `pg_ks` equals it on all 8,506,449 values. Every one of these differences disappears
  against the CPU reading with `q * q + 2.0 * q` written `q * (q + 2.0)` (GAPS.md 33). The hand
  copy of the original equals the generated WESL on every in-range result and differs on 92,526,
  94,848, 94,308 of the `pg_km` edge results, 1 `pg_ks` edge value and 5 `pg_body` edge results,
  where its built-in `max` and `clamp` return the operand that is not a NaN in the cases inspected
  (GAPS.md 44).

## Speed

`bash check.sh speed` prints a Markdown table: the median over 31 runs of the time per call of
the generated code and of the original on the same inputs, and the ratio generated / original
(`crates/generated/benches/speed.rs`). On the GPU the sumi ink, the colour helpers, the brush stroke and the stroke marks have an
original to compare with (the original WGSL); they are timed on lavapipe. The colour grading
has no GPU original, and the tone steps, the pond reflection and the pigment mixing are not timed. These are measurements on one machine,
not claims. The static operation counts of the integer functions are `cost.json`, checked by the
`gen` step.

## Operation counts of the WGSL

`crates/generated/wgsl-cost.json` counts the operations of the generated WESL modules and of the
hand copies of the original WGSL with one counter, `crates/generated/tests/wgsl_cost.rs` (naga
30.0.2 as a library, feature `wgsl-cost`; the `naga` step regenerates it and compares). Per
function: the static occurrences of each kind of naga IR expression (binary and unary operators,
comparisons, `select`, math built-ins, conversions; named by type, e.g. `f32.mul`,
`vec3<f32>.pow`), the calls, and `lanes` (each occurrence times the components of its type). Per
kernel of `tests/gpu.rs` that runs a generated module and the original on the same inputs: the
totals over the functions the kernel calls and the functions they call, and the kinds each side
has more of. The cube root of the colour `cbrt` kernel and the paint composition with the GPU's
`pow` and `sin` are expressions of `tests/gpu.rs`; the counter wraps them into a function and
checks the text against `tests/gpu.rs`. The generated rng, sky, water and grading modules have
no original WGSL and are listed as unpaired.

It is a static count, not a benchmark, and not a count of instructions: loops are not expanded,
a built-in counts as one operation however the driver implements it, and naga's frontend folds an
operation on constant expressions on both sides alike (a `let` binding of a literal is not one,
so `(1.) - (e06)` with `let e06: f32 = 0.6` is counted). Most of the difference below is the
generated code spelling out what the original calls as a built-in: `exp` as evidentc's
polynomial program, the cube root of `pow(x, 1/3)` as scaling steps, a polynomial and Newton steps, `clamp`,
`max` and `smoothstep` as `select`s and arithmetic, and
`oklab_l`, `_a`, `_b` each recomputing the three cube roots that the original's `oklab` computes
once.

| kernel | original lanes | generated lanes | generated / original | kinds generated has more of |
|---|---:|---:|---:|---|
| sumi ink | 13 | 108 | 8.308 | f32 add, mul, sub, neg, lt, select, trunc; u32 shl; conversions (`exp` spelled out, and the clamp of its argument; original: `vec3<f32>` `exp`, mul) |
| colour rgb (oklab, luma) | 27 | 812 | 30.074 | f32 add, mul, sub, lt, select (original: `vec3<f32>` `dot`, `max`, `pow`) |
| colour lab (from_oklab) | 30 | 75 | 2.500 | f32 add, mul, sub, lt, select |
| colour p (hash21, value_noise) | 34 | 115 | 3.382 | f32 add, mul, sub, floor (original: `vec2<f32>` `floor`, `fract`) |
| colour cbrt | 6 | 81 | 13.500 | f32 add, mul, sub, lt, select (original: `pow`, `max`) |
| brush stroke | 22 | 63 | 2.864 | f32 add, mul, sub, div, lt, select |
| marks bend | 5 | 5 | 1.000 | none |
| marks split | 58 | 256 | 4.414 | f32 add, mul, sub, div, lt, select, floor |
| marks outline | 64 | 154 | 2.406 | f32 add, mul, sub, div, lt, select, sqrt, floor, neg |
| marks paint (parts with the GPU's `pow`, `sin`) | 95 | 285 | 3.000 | f32 add, mul, sub, div, lt, select, floor, trunc; u32 shl; conversions |
| print steps | 8 | 18 | 2.250 | f32 mul, sub, div, lt, select (original: `fract`, `smoothstep`) |
| pond reflection (the three components) | 111 | 1392 | 12.541 | f32 add, mul, sub, div, lt, select, floor (original: `vec3<f32>` `pow`, `dot`, `max`, `mix`; `vec2<f32>` `floor`, `fract`; `smoothstep`, `clamp`) |
| pigment km (the three channels) | 54 | 123 | 2.278 | f32 add, mul, sub, div, lt, select, sqrt (original: `vec3<f32>` `clamp`, `mix`, `sqrt`; f32 `max`) |
| pigment ks (one channel; the original computes three) | 18 | 8 | 0.444 | f32 mul, sub, div, lt, select (original: `vec3<f32>` `clamp`, mul, sub, div) |
| pigment body (one channel; the original computes three) | 24 | 9 | 0.375 | f32 add, mul, sub, div, lt, select, sqrt (original: `vec3<f32>` `max`, add, mul, sub, div, sqrt) |

`expressions_generated_over_original` in the file is the same ratio without the lane weights.
Whether the extra arithmetic costs time is what `bash check.sh speed` measures.

## License

AGPL-3.0-only (`LICENSE`), including the copied original sources in `crates/original`, except
for the parts derived from Google Filament:

- `crates/original/koukan-art/src/grading.rs` and the colour grading generated from it
  (`lean/KoukanEvident/Grading.lean`, `crates/generated/src/grading.rs`,
  `crates/generated/src/grading.wesl`) are derived from Filament's
  `filament/src/details/ColorGrading.cpp` and `filament/src/ColorSpaceUtils.h` (Copyright (C) 2020
  The Android Open Source Project), `filament/src/PostProcessManager.cpp` (Copyright (C) 2016 The
  Android Open Source Project) and `shaders/src/inline_vignette.fs` (no copyright line), of
  Filament 1.77, licensed under the Apache License, Version 2.0 (`crates/original/koukan-art/LICENSE-Apache-2.0`). The changes
  are stated in the header of each file. The project as a whole is distributed under AGPL-3.0-only,
  which the Apache License 2.0 permits.
