# koukan

Parts for drawing nature and paintings with a program: where the sun and the moon are, the colour of the sky, waves on
water, plants and the motion of animals, brush strokes, paint and ink. The calculations are in Rust, and some of them also
in WGSL, for shaders. koukan calculates; it does not open a window or draw a scene for you.

```rust
use koukan_nature::sky::{Place, sun};
use koukan_util::units::EpochMillis;

let tokyo = Place { latitude: 35.68, longitude: 139.77 };
let noon = EpochMillis(1_782_010_800_000); // 2026-06-21 12:00 in Tokyo
assert!(sun::elevation(tokyo, noon).0 > 70.0); // degrees above the horizon
```

The API is young and can still change, so depend on a fixed commit. The name can change too.

## Choose the parts

| Crate | What it is for | Features |
|---|---|---|
| [`koukan-nature`](crates/koukan-nature/README.md) | Sky, water, wind, seasons, the shapes of plants, the motion of animals | `sky`, `water`, `wind`, `season`, `plant`, `motion`, and more in its README |
| [`koukan-art`](crates/koukan-art/src/lib.rs) | Brush strokes, mixing of pigments (Kubelka–Munk), sumi ink, tone steps, the reflection in a pond | `grading` (white balance and vignette), `framing` (composition and crops), `painting` (the order and pace of a painting made stroke by stroke), `wesl` |
| [`koukan-util`](crates/koukan-util/README.md) | Random numbers from a seed, types for units | `rng`, `units`, `digest`, `density` |

No feature is on by default. The example above needs:

```toml
[dependencies]
koukan-nature = { git = "https://github.com/kamiazya/koukan", rev = "<commit>", features = ["sky"] }
koukan-util = { git = "https://github.com/kamiazya/koukan", rev = "<commit>", features = ["units"] }
```

Replace `<commit>` with the full hash of a commit from the [history of `main`](https://github.com/kamiazya/koukan/commits/main),
the same one in each line. koukan needs Rust 1.97.1 or later.

For the colours of a screen (OKLCH, contrast, the main hues of a picture), koukan uses
[kasane](https://github.com/kamiazya/kasane). If you use both, take the commit of kasane that is in the `Cargo.toml` of
koukan at your commit: with another one, kasane is built into your program twice.

## Kotlin

There are Kotlin bindings, so far for one part: sunrise, sunset and the moon of each day. The files of a release are for
Android 8 and later (arm64-v8a and x86_64) and for Linux on x86-64; a program that uses them needs neither Rust nor the NDK.
For another system, you build them yourself, with Rust.

```kotlin
import java.time.LocalDate
import java.time.ZoneId
import koukan.sky.Place
import koukan.sky.almanac

fun main() {
    val zone = ZoneId.of("America/New_York")
    val day = Place(latitude = 40.71, longitude = -74.01).almanac(LocalDate.of(2026, 6, 21), zone)
    println(day.sunrise ?: "The sun does not rise on this day")
    println(day.moonIllumination) // from 0 (new moon) to 1 (full moon)
}
```

[Use koukan from Kotlin](docs/how-to-guides/use-from-kotlin.md) has the steps. Gradle takes the files from the
[releases](https://github.com/kamiazya/koukan/releases). To check that a file comes from the sources that you see,
[build it again and compare](docs/how-to-guides/rebuild-the-kotlin-files.md).

An app that already has a Rust library of its own can have koukan inside it, instead of in a second library: its crate depends
on `kotlin/native`, which needs Rust 1.99.1 or later, and has the line `pub use koukan_kt as _koukan_kt;` so that the functions
stay. The app loads its library before the first call, and needs only the JAR of the Kotlin API, of the same version as
`kotlin/native`. A call with a library of another version fails, and names both versions.

## In a shader

The shader parts are plain WGSL: functions and constants, no entry points, no bindings, no `import`. Those of `koukan-art` are
in `koukan_art::wgsl`, the random numbers in `koukan_util::rng::WGSL`, and of `koukan-nature` the clear sky in
`koukan_nature::sky::RAYLEIGH_WGSL` and a step of the water in `koukan_nature::water::grid::TICK_WGSL`. With the feature `wesl`
there are more, as WESL packages. Put a text in front of your shader:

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

## How far it is tested

- The formulas have tests on x86-64 and ARM Linux. Many values of `koukan-nature` are recorded from the code itself: they show
  that a value changed, not that it is right.
- The shaders that have a Rust counterpart are compared with it on Mesa lavapipe, a GPU in software, and the light on the
  bottom of water with formulas from optics. **No other GPU is tested**, and WGSL lets each GPU round differently. For
  the other shaders, the tests only show that they are valid.
- The Kotlin bindings are tested on a PC, in an Android emulator, and once by hand on an arm64 phone with Android 16.

[How koukan is tested](docs/contributing/testing.md) has the details for each part, and what is not covered.

## Contributing

Pull requests from outside are not accepted for now. Reports of problems are welcome as issues.

## License

AGPL-3.0-only (`LICENSE`). Parts that come from others are listed in `THIRD_PARTY_NOTICES.md`. The files that
[`test-vectors/README.md`](test-vectors/README.md) lists are under CC0-1.0, so you can copy them into a project of your own.
