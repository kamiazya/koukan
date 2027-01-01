# How koukan is tested

`bash check.sh` (or one step: `cpu`, `neg-cpu`, `gpu`, `neg-gpu`, `kotlin`). What the tests compare with
differs by part:

- Random numbers, the Rayleigh bands, one step of the water grid, and the formulas of
  `koukan-art`: values recorded from an independent model of each (`tests/*vectors*.txt` and
  [`test-vectors/`](../../test-vectors/README.md), recorded at commit `edc6370` from the Lean models
  this repository had until then).
- One step of the water grid, also: a model with a proof that the waves stay bounded ([formal/](../../formal/README.md), in Lean).
  It wrote `tests/water-model.txt`, so the tests need no Lean. `bash formal/check.sh` checks the proof and that file, and
  does need it. A workflow of its own runs it when `formal/` or that file changes; it is not a required check.
- xoshiro128++, SplitMix64 and FNV-1a: published reference values.
- The Rayleigh coefficient, the paint height of a stroke and the stable pigment reflectance: the
  same formula over the real numbers.
- The sky has [a page with its limits](../reference/accuracy.md), and the tests take them from there.
  A larger number on that page is a weaker test: say so in the pull request, and why.
- The sun, the moon and the turn of the stars: places and times from another program, PyEphem, for 2026 to 2030 (`tests/almanac.rs`).
- The WGSL that has a Rust counterpart: the GPU against the CPU.
- The passes of the feature `gpu` of `koukan-nature`, on the GPU: the water grid against the CPU; the light that waves
  gather on the bottom against the laws of Snell and Fresnel, a thin lens, and light traced through the same waves. The
  wakes of swimmers, and the copy of the slopes into the caller's texture, are not compared.
- Of the sky in WESL, on the GPU: the Earth's shadow and the Belt of Venus, how the air dims stars, the place in a corona and
  the lit part of the moon, how rain dims light, the rows of the rainbow, and a few constants against the Rust; the reflection of water against the laws of Fresnel, from above and below; and that
  each star of the map is one of the catalogue.
- The distance to a layer of clouds, the path through ozone, the light through a cloud and four directions of the clear sky,
  on the GPU: values and formulas from outside the shaders.
- The other WGSL and WESL of `koukan-nature` (among them the shapes of clouds, rain, and what stars look like): only that
  every module links and passes naga's validation.
- The WESL of `koukan-art`: that every module links and passes naga's validation. The brush, marks, colour
  and pigment mixing of `koukan_art::wgsl` are the same files, compared with the Rust as above.
- Colour: kasane has its own tests. Here, OKLab and luminance of kasane are compared with the matrices of CSS Color 4,
  and the colour of `koukan-art` with kasane, on the CPU and on the GPU.
- `framing` and `painting` of `koukan-art`: properties (the crop holds the subject, a short picture keeps time
  for its strokes). Many limits are named constants
  that the tests read too, so a change of such a value goes unnoticed.
- Schools of fish: every fish of a school turns along an arc (`motion::turning::check`), at every step of 34 runs of a minute.
- Some formulas of the sky, the water and the wind, against laws and published values: ripples and wind waves (`tests/waves.rs`), where
  rainbows are brightest (`tests/sky.rs`), and vortices, haze, fog, humidity, falling drops, rain that evaporates, the lit part of the moon, the
  calendar, faint stars, the current of a pond, the spread of gusts, heat shimmer in a calm and the rays of a mirage
  (`tests/laws.rs`).
- The other formulas of `koukan-nature` (sky, water, wind, season, plants, motion): values of a few
  inputs per formula recorded from the code itself (`tests/values.txt`). They show that a value
  changed, not that it is right, and formulas and inputs outside that file can change unnoticed.
- The Kotlin bindings: that the numbers come through in their places, what a call allocates, and that
  the public API is the recorded one (`kotlin/api`), on a desktop JVM. For Android, a small app
  (`kotlin/android/app`, not a part of a release) uses the files of a release: shrunk with R8, it checks a
  few answers and an error in an emulator (x86_64), and names both versions if the Kotlin API is of another one. The
  emulator also runs the library for arm64, translated for x86_64. The app shows the report on the screen, to check a
  device by hand ([how to get it](../how-to-guides/check-an-android-phone.md)). It passed on one arm64 phone with
  Android 16; no other device is tested yet. CI runs the tests of the crates (without the GPU) and of the bindings
  also on Linux on an ARM processor.

The recorded values are fixed data: a change of a formula that changes them must say so and
record new ones.

The two `neg-` steps check the tests themselves: `negative-controls.sh` lists small wrong changes
to the formulas, makes each in a copy, runs one named test file (CPU) or
one named test (GPU), and requires the expected failure. When you add a formula, add such a line.

The `cpu` step runs the tests with all features, and those of each crate of `public-crates.txt` without features, which
is what a user gets who turns none on. On a pull request, CI also compares the crates with the base
(`.github/scripts/compat.py`): a removed crate, feature or default feature, or a crate made `publish = false`, fails the
check unless `public-crates.txt` has a `removed` line that says why. The api-diff report (not required) lists the public
items that the base has without features and the head lacks: an item moved behind a new feature is one of them.

## How the GPU and the CPU agree

- Integer and exactly rounded code (the random numbers, the Rayleigh bands, the water step): bit
  for bit on Mesa lavapipe.
- Code with WGSL built-ins (`exp`, `pow`, `mix`, `smoothstep`, ...): WGSL bounds their accuracy
  but does not fix their bits, and lets an implementation assume no NaN or infinity. The Rust
  writes each built-in by the WGSL specification's definition; `koukan-gpu-check` compares within
  the largest differences measured on lavapipe. Other GPUs are not tested.
