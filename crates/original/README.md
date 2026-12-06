# Original sources (reference implementation)

Copies of the parts of the original koukan sources (commit
`7f08981e83693d7d9cef3687ff104f9676429bce`) that the tests in `crates/generated` compare
against. They are dev-dependencies of `crates/generated` only. Comments are in Japanese, as in
the original.

Copied verbatim (byte-identical to the commit):

- `koukan-util/src/lib.rs`, `src/rng.rs`, `src/units.rs`
- `koukan-nature/src/lib.rs`
- `koukan-nature/src/sky/atmosphere.rs` (the Rayleigh coefficients of `Atmosphere`)
- `koukan-nature/src/water/grid.rs` (`GridWater`), `koukan-nature/src/water/ripple.rs`
- `koukan-nature/src/wind.rs`, `koukan-nature/src/wind/*.rs` (the feature `water` turns on `wind`)

Trimmed (only lines removed, nothing added or changed):

- `koukan-util/Cargo.toml`, `koukan-nature/Cargo.toml`: the comment line above
  `allow_attributes` in `[lints.clippy]`, which pointed at a file outside these sources, is removed.
- `koukan-nature/src/sky.rs`: the `pub mod` lines of the 28 sky submodules other than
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
comment: the device branch of the private `GridWater::tick` (`original_tick` in
`crates/generated/tests/water.rs`), the ink line of the sumi medium shader
`koukan-art/shaders/sumi.wgsl`, `fs_sumi` (`crates/generated/tests/sumi_original.wgsl`), and the
colour and noise helpers `koukan-art/shaders/color.wgsl` (`crates/generated/tests/color_original.wgsl`:
the function bodies verbatim, the WESL keyword `public` removed, the comment translated into
English). `crates/generated/tests/common/color_reading.rs` is not a copy: it is a CPU reading of
that WGSL in Rust, written for the tests.
