# koukan (provisional name)

Small parts for computing natural phenomena and pictures, in Rust for the CPU and WGSL for the
GPU. No proof assistant and no code generator: the Rust and the WGSL are the source.

| Crate | Features | Contents | WGSL |
|---|---|---|---|
| `koukan-util` | `rng`, `units`, `digest`, `density` | Seeded random numbers (xoshiro128++, SplitMix64), unit types, digests of state (FNV-1a), input-distribution checks for property-based tests | `koukan_util::rng::WGSL` |
| `koukan-nature` | `sky`, `water`, `wind`, `season`, `plant`, `motion`, `watch`, `wesl`, `gpu` | Sky, water, wind, seasons, plant shapes and animal motion ([README](crates/koukan-nature/README.md)) | `koukan_nature::sky::RAYLEIGH_WGSL`, `koukan_nature::water::grid::TICK_WGSL`, and WESL packages with the feature `wesl` |
| `koukan-art` | `grading`, `framing`, `painting`, `wesl` | OKLab and value noise, brush strokes and stroke marks, tone steps, pond reflection, Kubelka–Munk pigment mixing, sumi ink; with `grading`, white balance and vignette (CPU only); with `framing`, composition and crops; with `painting`, the plan, pace and detail of a painting made stroke by stroke | `koukan_art::wgsl::{Shader, compose}`, and a WESL package with the feature `wesl` |
| `koukan-color` | `wesl` | Colours of the screen: on the CPU, in `f32` and `f64`, sRGB, OKLab and OKLCH, gamut mapping, luminance and contrast, the main hues of a picture; in shaders, OKLab, luminance and the curve of sRGB ([README](crates/koukan-color/README.md)) | `koukan_color::wgsl`, and a WESL package with the feature `wesl` |
| `koukan-gpu-check` | | Not a library: runs the WGSL on a GPU and compares it with the Rust | |

Depend on a crate by its git commit and choose features; no feature is on by default:

```toml
[dependencies]
koukan-util = { git = "https://github.com/kamiazya/koukan", rev = "<commit>", features = ["rng"] }
```

## Using it from Kotlin

`kotlin/` has Kotlin bindings, so far for one part: sunrise, sunset and the moon of each day.

```kotlin
import koukan.sky.AlmanacDay
import koukan.sky.Place
import koukan.sky.almanac // for a java.time.LocalDate

val here = Place(latitude = 40.71, longitude = -74.01)
val today: AlmanacDay = here.almanac(midnight, nextMidnight) // two kotlin.time.Instant
val sunrise: Instant? = today.sunrise // null if the sun does not rise that day

// With java.time, the day can be a date in a time zone
val zone = ZoneId.of("America/New_York")
val same: AlmanacDay = here.almanac(LocalDate.now(zone), zone)
val clock: LocalTime? = same.sunrise?.toJavaInstant()?.atZone(zone)?.toLocalTime()
```

`./gradlew release -PsourceCommit=<commit>` in `kotlin/` (with Rust and a JDK) writes the files of a release into
`kotlin/build/release`: the Kotlin API (`koukan-kt`, a JAR), the compiled library for the computer that
builds it (a JAR with the classifier `natives-linux-amd64` or similar, for tests on a PC), and, if
`ANDROID_NDK_HOME` is set, the one for Android 8 and later (`koukan-kt-android`, an AAR for arm64-v8a and
x86_64). With them come the licenses, a description of each module for the `ivy` repositories of Gradle,
and `SHA256SUMS`. A program that uses these files needs neither Rust nor the NDK. The files are in the
[releases](https://github.com/kamiazya/koukan/releases), with the library for Linux on x86-64 as the one for a PC.
[Use koukan from Kotlin](docs/how-to-guides/use-from-kotlin.md) has the steps for a PC and for Android, and
[Rebuild the files](docs/how-to-guides/rebuild-the-kotlin-files.md) says how to get the same bytes again.

An app that has a Rust library of its own can have koukan in it instead of in a second library: its crate
depends on `kotlin/native`, which needs Rust 1.99.1 or later, has the line
`pub use koukan_kt as _koukan_kt;` so that the functions stay, and is loaded before the first call. The app
then needs only the JAR of the Kotlin API, of the same version as `kotlin/native`: a call with a library of another version fails, and names both versions.

The crates know nothing of the bindings: `kotlin/native` depends on them, and is not a member of the
workspace.

## Using the WGSL

The texts named above are plain WGSL: functions and constants, no entry points, no bindings, no
`import`. Put it in front of your shader:

```rust,ignore
use koukan_art::wgsl::{Shader, compose};

// The colour helpers once, then the stroke marks and the pond (which call them)
let source = format!("{}\n{}", compose(&[Shader::Marks, Shader::Pond]), include_str!("my_shader.wgsl"));
let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
    label: Some("my shader"),
    source: wgpu::ShaderSource::Wgsl(source.into()),
});
```

`compose` puts each module once, after the modules it uses. The function names are those of
the formulas (`oklab`, `value_noise`, `cv_stroke_width`, ...); a shader that defines the same
names cannot use them. For a WESL or naga_oil toolchain, the texts can be registered as modules
under any name.

## How the GPU and the CPU agree

- Integer and exactly rounded code (the random numbers, the Rayleigh bands, the water step): bit
  for bit on Mesa lavapipe.
- Code with WGSL built-ins (`exp`, `pow`, `mix`, `smoothstep`, ...): WGSL bounds their accuracy
  but does not fix their bits, and lets an implementation assume no NaN or infinity. The Rust
  writes each built-in by the WGSL specification's definition; `koukan-gpu-check` compares within
  the largest differences measured on lavapipe. Other GPUs are not tested.

## Tests

`bash check.sh` (or one step: `cpu`, `neg-cpu`, `gpu`, `neg-gpu`, `kotlin`). What the tests compare with
differs by part:

- Random numbers, the Rayleigh bands, one step of the water grid, and the formulas of
  `koukan-art`: values recorded from an independent model of each (`tests/*vectors*.txt`,
  recorded at commit `edc6370` from the Lean models this repository had until then).
- xoshiro128++, SplitMix64 and FNV-1a: published reference values.
- The Rayleigh coefficient, the paint height of a stroke and the stable pigment reflectance: the
  same formula over the real numbers.
- The WGSL that has a Rust counterpart: the GPU against the CPU.
- The other WGSL and WESL of `koukan-nature`: only that every module links and passes naga's
  validation.
- The WESL of `koukan-art`: that every module links and passes naga's validation. The brush, marks, colour
  and pigment mixing of `koukan_art::wgsl` are the same files, compared with the Rust as above.
- `koukan-color`: the matrices of CSS Color 4, the contrasts that WCAG names and pictures counted by hand; and values
  recorded from the code itself (`vectors/color.txt`), for other implementations to compare with. The colour of
  `koukan-art` is compared with it on the CPU, and the WGSL of both on the GPU.
- `framing` and `painting` of `koukan-art`: properties (the crop holds the subject, a short picture keeps time
  for its strokes). Many limits are named constants
  that the tests read too, so a change of such a value goes unnoticed.
- The other formulas of `koukan-nature` (sky, water, wind, season, plants, motion): values of a few
  inputs per formula recorded from the code itself (`tests/values.txt`). They show that a value
  changed, not that it is right, and formulas and inputs outside that file can change unnoticed.
- The Kotlin bindings: that the numbers come through in their places, what a call allocates, and that
  the public API is the recorded one (`kotlin/api`), on a desktop JVM. For Android, a small app
  (`kotlin/android/app`, not a part of a release) uses the files of a release: shrunk with R8, it checks a
  few answers and an error in an emulator (x86_64), and names both versions if the Kotlin API is of another one. The
  emulator also runs the library for arm64, translated for x86_64. The app shows the report on the screen, to check a
  device by hand ([how to get it](docs/how-to-guides/check-an-android-phone.md)). It passed on one arm64 phone with
  Android 16; no other device is tested yet. CI runs the tests of the crates (without the GPU) and of the bindings
  also on Linux on an ARM processor.

The recorded values are fixed data: a change of a formula that changes them must say so and
record new ones.

The two `neg-` steps check the tests themselves: `negative-controls.sh` lists small wrong changes
to the formulas (73 on the CPU, 21 on the GPU), makes each in a copy, runs one named test file (CPU) or
one named test (GPU), and requires the expected failure. When you add a formula, add such a line.

## Contributing

Pull requests from outside are not accepted for now. Reports of problems are welcome as issues.

## License

AGPL-3.0-only (`LICENSE`). Parts that come from others are listed in `THIRD_PARTY_NOTICES.md`.
