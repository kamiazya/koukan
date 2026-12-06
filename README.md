# koukan (provisional name)

Graphics kernels generated from Lean models, with machine-checked lowering to Rust and WGSL,
checked against the original Rust they were ported from.

Four kernels are modelled in Lean 4 and emitted as Rust and WESL (plain WGSL) by `evidentc`, the
code generator of [takakazu](https://github.com/kamiazya/takakazu) (pinned to commit
`cebfafab8a847fc747ea6c0793236c374a0444fc` in `lean/lakefile.toml`). evidentc proves that the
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

## Layout

- `lean/`: the Lean project. `KoukanEvident/*.lean` (models, programs, proofs), `Main.lean` (the
  generator, `lake exe generate ...`), `Axioms.lean` (prints the axioms of the theorems),
  `gen.sh` (builds the proofs and writes the generated files into `crates/generated`).
- `lean/energy/`: a separate Lean package with mathlib: the energy stability of the exact
  real-number water step.
- `crates/generated/`: the generated crate. `Cargo.toml`, `tests/*.rs`,
  `tests/sumi_original.wgsl` and `benches/speed.rs` are written by hand; `src/*`, the
  `*manifest.json` files (the list of claims and their status), `tests/*vectors.txt` (values of
  the Lean model) and `cost.json` (static operation counts) are generated. The manifests name the
  tests by their paths under `crate/`, which is `crates/generated/` here.
- `crates/original/`: the parts of the original sources the tests use, copied verbatim or
  trimmed (see its README).
- `check.sh`: every check. `GAPS.md`: what evidentc lacked while porting these kernels.

## Running

```sh
bash lean/gen.sh            # build the proofs and regenerate crates/generated
bash check.sh               # every check (needs lavapipe)
bash check.sh --no-gpu      # without the GPU steps
bash check.sh cpu cpu-neg   # selected steps: lean energy gen naga cpu cpu-neg gpu speed
```

The steps:

1. `lean`: builds the proofs and prints their axioms; fails on `sorryAx`, and on
   `Lean.ofReduceBool` in any theorem listed in `check.sh` as not using `bv_decide` or
   `native_decide`.
2. `energy`: builds `lean/energy` (fetching the mathlib build cache) and fails on any axiom other
   than `propext`, `Classical.choice` and `Quot.sound`.
3. `gen`: regenerates every generated file, including `cost.json`, and fails on any difference.
   Negative control: a `cost.json` with one count changed must differ.
4. `naga`: validates the WESL modules and the hand copy of the original sumi line.
5. `cpu`: `cargo test --release` with `-D warnings` (the sky and water tests also in the debug
   profile).
6. `cpu-neg`: copies of the crate, each with one change to a generated file (12 in total), must
   fail a test.
7. `gpu`: the GPU test on lavapipe, then GPU negative controls (6 changed WESL modules) that must
   fail with mismatches only in the expected kernels.
8. `speed`: generated / original speed (below). A measurement; it fails only if it cannot run.

Needs: elan (Lean `v4.19.0`, from `lean/lean-toolchain`), Rust 1.97.1, naga-cli 30.0.2, the crates
of `crates/generated/Cargo.lock` in the cargo cache (`cargo fetch --locked`; the checks run cargo
with `--offline --locked`), network access for the mathlib cache, and for the GPU steps the
Vulkan loader and lavapipe (`mesa-vulkan-drivers`). CI (`.github/workflows/ci.yml`) runs the same
steps in four jobs: `lean` (`lean gen`), `energy`, `cpu` (`naga cpu cpu-neg speed`) and `gpu`
(`gpu speed`), and writes the speed table to the job summary.

## What is proved, what is tested, what is assumed

"Proof" means a Lean theorem whose axioms `check.sh` prints. "Test" means a comparison run by
`check.sh` on the stated inputs and environment; a finite test is not a guarantee for other
inputs, compilers or GPUs. "Assumption" means a claim this repository relies on without proof.
The exact lists are the four manifests in `crates/generated`. Below, u = 2^-24.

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
| CPU vs GPU within 42 ULP on any conforming WGSL implementation | assumption (argument) | from the WGSL accuracy rules; no theorem |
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

Not ported: `GridWater::tick_fine` (other Courant numbers, viscous damping, 9-point stencil),
`poke`, `advance`, `slopes`.

### Sumi ink absorption

The original line is `color = paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK))` with
`SUMI_PAPER = (0.90, 0.87, 0.80)`, `SUMI_INK = (0.035, 0.037, 0.045)`. The generated code has one
function per channel; `K_c` is a decimal literal (Rust's `f32::ln` of the f32 quotient), and `exp`
is evidentc's `Evidentc.Ir.Exp.program`.

| Claim | Status | Evidence |
|---|---|---|
| The IR program and its Rust and WGSL trees return the model's f32 reading | proof | `program_evalWith`, `rust_evalF32`, `wgsl_evalF32`, `wgsl_noConstArith` |
| The literal `K_c` rounds to the recorded bits | proof (`native_decide`) | `k_bits` |
| Those bits are Rust's `f32::ln` of the quotient | test | `tests/sumi.rs` (rustc 1.97.1, x86_64, glibc libm); the original uses WGSL `log`, whose value depends on the implementation |
| Transmittance exactly 1 at `v = ±0` | proof (`native_decide`) | `transmit_zero` |
| At `v = 1`, transmittance within 1u of `INK_c / PAPER_c`, relative | proof (`native_decide`) | `transmit_one` |
| Transmittance does not increase with `v` | disproved | `transmit_not_monotone`: on [0, 1], 667, 787 and 1124 places where it rises by 1 ULP |
| Transmittance in (0, 1] for every f32 `v` in [0, 1] | test (exhaustive) | `tests/sumi.rs` |
| Relative error against the real value below 10.33u | assumption (argument) | an error bound for `exp` from takakazu's binary32-real (mathlib, not built here) combined by hand; no composed theorem |
| Measured relative error against the real value | test (exhaustive over v) | at most 3.3644u, 4.4392u, 3.3352u (r, g, b; the measured maxima, rounded up) |
| Generated transmittance vs the CPU reading of the original (`(-v * k).exp()` in Rust f32) | test | all 1,065,353,217 f32 `v` in [0, 1] × 3 channels: at most 1 ULP apart (how many differ: below) |
| GPU (lavapipe) vs generated Rust | test | 15,630,339 values bit-identical |
| The original line on lavapipe gives the bits of its CPU reading | disproved (observed, not asserted) | most of the 15,630,339 values differ (below); WGSL leaves `exp` and `log` to the driver, so no count is asserted |
| Other GPUs; the rest of `fs_sumi` | unknown | not ported |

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

## Speed

`bash check.sh speed` prints a Markdown table: the median over 31 runs of the time per call of
the generated code and of the original on the same inputs, and the ratio generated / original
(`crates/generated/benches/speed.rs`). On the GPU only the sumi ink has an original to compare
with (the original WGSL line); it is timed on lavapipe. These are measurements on one machine,
not claims. The static operation counts of the integer functions are `cost.json`, checked by the
`gen` step.

## License

AGPL-3.0-only (`LICENSE`), including the copied original sources in `crates/original`.
