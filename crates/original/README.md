# Original sources (reference implementation)

Copies of the parts of the original koukan sources (commit
`7f08981e83693d7d9cef3687ff104f9676429bce`) that the tests in `crates/generated` compare
against. They are dev-dependencies of `crates/generated` only. Comments are in Japanese, as in
the original.

The code of every file below is the same as in the commit; some comments are rewritten as
general explanations, so the files are not byte-identical to it.

Copied with the code verbatim:

- `koukan-util/src/lib.rs`, `src/rng.rs`, `src/units.rs`
- `koukan-nature/src/lib.rs`
- `koukan-nature/src/sky/atmosphere.rs` (the Rayleigh coefficients of `Atmosphere`)
- `koukan-nature/src/water/grid.rs` (`GridWater`), `koukan-nature/src/water/ripple.rs`
- `koukan-nature/src/wind.rs`, `koukan-nature/src/wind/*.rs` (the feature `water` turns on `wind`)

Trimmed (code lines only removed, nothing added or changed; comments as above):

- `koukan-util/Cargo.toml`, `koukan-nature/Cargo.toml`: the comment line above
  `allow_attributes` in `[lints.clippy]`, which pointed at a file outside these sources, is removed.
- `koukan-nature/src/sky.rs`: the `pub mod` lines of the sky submodules other than
  `atmosphere` are removed.
- `koukan-nature/src/water.rs`: the `pub mod` lines of the water submodules other than `grid` and
  `ripple` are removed (including the `gpu` module behind the feature `gpu`).
- `koukan-nature/src/math.rs`: the four items under `#[cfg(feature = "sky")]` at the end
  (`unit_of` re-export, `small`, `count`, `wrap_angle`) are removed; only the removed
  submodules used them, and with them the crate does not build under `-D warnings`.

Not copied: the other source files of both crates, their READMEs, `koukan-nature/build.rs` and
`shaders/` (used only by the features `wesl` and `gpu`, which the tests do not turn on), and
every data or binary file. `lib.rs` still declares the modules of the other features and the
README doctest, all behind `cfg` attributes that the tests leave off, so they are not compiled.

New, not from the original: `Cargo.toml` in this directory, the workspace that supplies the
`edition` and `license` fields the two manifests inherit.

Three further pieces of the original are copied by hand into the tests, each saying so in a
comment: the `C² = 1/2` cross-stencil branch of the private `GridWater::tick` (`original_tick` in
`crates/generated/tests/water.rs`), the ink line of
`koukan-art/shaders/sumi.wgsl`, `fs_sumi` (`crates/generated/tests/sumi_original.wgsl`), and the
colour and noise helpers `koukan-art/shaders/color.wgsl` (`crates/generated/tests/color_original.wgsl`:
the function bodies verbatim, the WESL keyword `public` removed, the comment translated into
English). `crates/generated/tests/common/color_reading.rs` is not a copy: it is a CPU reading of
that WGSL in Rust, written for the tests.

`koukan-art/shaders/brush.wgsl` (the original koukan-art sources, git blob
`bb3bef853ab110349114935d0cd362b42cf100f5`) is copied by hand into
`crates/generated/tests/brush_original.wgsl` in the same way (function bodies verbatim, `public`
removed, comments translated). `crates/generated/tests/common/brush_reading.rs` is a CPU reading
of it, written for the tests.

Four functions of `koukan-art/shaders/marks.wgsl` (`cv_stroke_bend`, `cv_stroke_split`,
`cv_stroke_paint` and `cv_stroke_outline`) are copied by hand into
`crates/generated/tests/marks_original.wgsl` in the same way. `cv_stroke_outline` reads the edge
wobble from the argument `ragged` instead of a constant; the other bodies are verbatim, and the rest
of the file is not copied. `crates/generated/tests/common/marks_reading.rs` is a CPU reading of it,
written for the tests.

The tone-step function of `koukan-art/shaders/shin_hanga.wgsl` (the original koukan-art sources,
git blob `c9d92f4cd0ba1820fdcb565fb320e35ef71c51cc`) is copied by hand into
`crates/generated/tests/print_original.wgsl` as `print_steps`: the two fields of the parameter
struct it reads (`steps` and `soft`, which the library does not set) become arguments, the
comment is translated, and the body is otherwise verbatim; the rest of the file is not copied.
`crates/generated/tests/common/print_reading.rs` is a CPU reading of it, written for the tests.

The reflection branch of the pond function in `koukan-art/shaders/impression.wgsl` (the original
koukan-art sources, git blob `ec1883573f2cfb8efbf79edce6a994f7e19b2e7b`) is copied by hand into
`crates/generated/tests/pond_original.wgsl` as `envelope_pond`: the lines that read the source
texture and return the colour unchanged are left out, the reference-scaled position `p`, the two
fields `pond_x` and `pond_y` of the parameter struct it reads (which the library does not set)
and the night weight become arguments, the comment is translated, and the remaining lines are
otherwise verbatim; the rest of the file is not copied. It calls the colour helpers of
`crates/generated/tests/color_original.wgsl`. `crates/generated/tests/common/pond_reading.rs` is
a CPU reading of it, written for the tests.

Three functions of `koukan-art/shaders/pigment.wgsl` (the original koukan-art sources, git blob
`9b0534832b7e92f18e8a851b2ee6b4fd1e00fb33`), `pg_body`, `pg_ks` and `pg_km`, and the struct
`Pigment` that `pg_body` reads, are copied by hand into
`crates/generated/tests/pigment_original.wgsl`: the struct and the function bodies verbatim,
`public` removed, the two imports (which these functions do not use) left out, the comments
translated and the comment of the struct shortened where it names other files; the rest of the
file is not copied. `crates/generated/tests/common/pigment_reading.rs` is a CPU reading of it,
written for the tests.

## koukan-art/src/grading.rs (Apache License 2.0)

`koukan-art/src/grading.rs` (the original koukan-art sources, git blob
`6aeb96daddacfbb636fc8019f988ea77155244e9`) is copied with its code verbatim; its comments, doc
comments and the `reason` string of its one `#[expect]` attribute are translated from Japanese
into English, and a header is added. It is not a crate: `crates/generated/tests/grading.rs` and
`crates/generated/benches/speed.rs` include it with `#[path]` and supply its `use glam::{Mat3,
Vec3, Vec4}` with `crates/generated/tests/common/glam_shim.rs`, a stand-in written for the tests
that computes in glam 0.33's order (read from glam's source; glam is not a dependency).

That file is derived from Google Filament 1.77 (`filament/src/details/ColorGrading.cpp` and
`filament/src/ColorSpaceUtils.h`, Copyright (C) 2020 The Android Open Source Project;
`filament/src/PostProcessManager.cpp`, Copyright (C) 2016 The Android Open Source Project;
`shaders/src/inline_vignette.fs`), licensed under the Apache License, Version 2.0, whose text is
`koukan-art/LICENSE-Apache-2.0` (Filament's `LICENSE`; Filament has no `NOTICE` file). It is
the one file in this directory that is not under AGPL-3.0-only alone: it keeps the Apache License
2.0, and is distributed as part of this AGPL-3.0-only project, which the Apache License 2.0
permits. The comment at the top of this README ("Comments are in Japanese") does not apply to it.
