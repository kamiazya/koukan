# koukan-color

Colours of the screen, on the CPU and in shaders: sRGB, OKLab and OKLCH, gamut mapping, luminance and contrast, and
the main hues of a picture. No `unsafe`, and no dependencies, not even for tests (`wesl-core` with the feature `wesl`).

```toml
[dependencies]
koukan-color = { git = "https://github.com/kamiazya/koukan", rev = "<commit>" }
```

## Examples

### A lighter colour of the same hue, and whether text can be read on it

```rust
use koukan_color::{Srgb8, f64::{LinearRgb, Oklch}};

let navy = Srgb8::from_argb(0xff1f_3a5f);
let white = Srgb8 { r: 255, g: 255, b: 255 };

// The chroma is lowered if the screen cannot show it
let light = Oklch { l: 0.8, ..Oklch::from(navy) }.to_srgb8();

let contrast = |a, b| LinearRgb::from(a).luminance().contrast_ratio(LinearRgb::from(b).luminance());
assert!(contrast(navy, white) > 4.5);
assert!(contrast(light, white) < 3.0);
```

### The main hues of a picture

```rust
use koukan_color::{Srgb8, f64::{Degrees, Oklch}, hue::{ChromaticRange, HueHistogram, MainHueOptions}};
use std::num::NonZeroU16;

let pixels = [0xff1f_3a5f, 0xff20_4a80, 0xffe0_7020, 0xff80_8080].map(Srgb8::from_argb);

// Grey and nearly black or white colours have no clear hue
let chromatic = ChromaticRange { min_chroma: 0.03, lightness: 0.15..=0.97 };
let bins = NonZeroU16::new(36).unwrap(); // 10 degrees each
let histogram = HueHistogram::new(pixels.map(Oklch::from), bins, &chromatic);

let main = histogram.main_hues(MainHueOptions { min_bins_apart: 3, bins_each_side: 1 });
assert_eq!(main[0].hue, Degrees(255.0)); // blue
assert_eq!(main[1].hue, Degrees(55.0)); // orange

// A picture without a clear hue is not an error
let grey = [Oklch::from(Srgb8::from_argb(0xff80_8080))];
assert!(HueHistogram::new(grey, bins, &chromatic).main_hues(MainHueOptions { min_bins_apart: 3, bins_each_side: 1 }).is_empty());
```

## Hues

The hue `h` of an OKLCH colour is a `Degrees`, which names the unit and does nothing else. Calculate with the number:

```rust
use koukan_color::{Srgb8, f64::{Degrees, Oklch}};

let blue = Oklch::from(Srgb8::from_argb(0xff1f_3a5f));
let opposite = Oklch { h: Degrees(blue.h.0 + 180.0), ..blue }; // beyond 360 is fine
let (sin, cos) = blue.h.0.to_radians().sin_cos();
assert!((blue.h.0 - 256.7).abs() < 0.1);
assert!((opposite.h.0 - 436.7).abs() < 0.1);
```

- A computed hue is at least 0 and below 360. A hue you give is kept as it is: -30, 330 and 690 are the same hue, but not
  equal as numbers. `h.0.rem_euclid(360.0)` brings them together; do that to an angle of many turns before it goes into
  `f32`, where it loses precision.
- A grey has no hue. The one computed for it is the direction of a rounding error: look at the chroma `c` first. Of the
  colours of the screen, the greys are below 1e-6 and all others above 1e-3.
- A NaN or infinite hue gives the grey of the lightness in `to_gamut` and `to_srgb8`. In OKLab it does so for a chroma of 0,
  and is NaN else.

### From the angle types of `koukan-util`

Until December 2026, `h` and `MainHue::hue` were `koukan_util::units::Degrees64` (`Degrees` in `f32`). Now they are the
types of this crate. No value changes, and a line that has to change does not compile until it is.

These lines work before and after, so they can be changed first:

```rust
use koukan_color::{Srgb8, f64::Oklch};

let color = Oklch::from(Srgb8::from_argb(0xff1f_3a5f));
let lighter = Oklch { l: 0.8, ..color };
let mut opposite = color;
opposite.h.0 += 180.0;
let sin = color.h.0.to_radians().sin();
assert!(lighter.h == color.h && opposite.h != color.h && sin < 0.0);
```

The others change with the version:

| Before | After |
|---|---|
| `use koukan_util::units::Degrees64;` | `use koukan_color::f64::Degrees;` |
| `Oklch { l, c, h: Degrees64(264.0) }` | `Oklch { l, c, h: Degrees(264.0) }` |
| `color.h + Degrees64(180.0)` | `Degrees(color.h.0 + 180.0)` |
| `radians.to_degrees()`, with a `Radians64` | `Degrees(radians.0.to_degrees())` |
| `turn(color.h)`, which takes a `Degrees64` | `turn(Degrees64(color.h.0))` |

## `f32` or `f64`

The modules `koukan_color::f32` and `koukan_color::f64` have the same types with the same formulas. Choose `f64` for a
palette, and `f32` for many pixels or to follow a shader. Hues are counted in `f64`.

Most colours are the same in 8 bits, or one step apart. A few deep blues (hue about 264) at or beyond the edge of what the
screen can show are up to 49 steps apart (the most that was found), because the lowering of the chroma can jump there:

| `Oklch { l: 0.448, c: 0.310471, h: 264.03 }.to_srgb8()` | |
|---|---|
| `f64` | `#0030e3` |
| `f32` | `#0000fc` |

`f64` has the same jump, at almost the same chroma. If two places must show the same colour, calculate it once and pass on
the `Srgb8`. The colours that come from an `Srgb8` are not affected: all 16,777,216 came back unchanged from OKLCH, in
both precisions.

## In a shader

`koukan_color::wgsl` has `oklab`, `from_oklab`, `luma`, `srgb_to_linear` and `linear_to_srgb` as plain WGSL, one text each:

```rust
use koukan_color::wgsl::{LINEAR_TO_SRGB, OKLAB};

let source = [OKLAB, LINEAR_TO_SRGB, "// my shader"].join("\n");
```

With the feature `wesl` they are the module `koukan_color::color` of the WESL package
`koukan_color::koukan_color::PACKAGE`. Only this feature has a dependency, `wesl-core`.

A shader that already has `koukan_art::wgsl::Shader::Color` has the first three. Plain WGSL allows a name once, so do not
add them again.

[SPEC.md](SPEC.md) has, in one table, what each takes, what it does outside that, and how near it is to the `f64` of this
crate.

## This crate or `koukan-art`

`koukan_art::color` also has OKLab and luma. It follows a shader on the CPU (`koukan_art::wgsl::Shader::Color`, which has
`oklab`, `from_oklab` and `luma` of this crate, put there when `koukan-art` is built): `f32` only, with the cube root that
the shader takes, and negative light becomes 0. Take it to follow that shader, and this crate to choose colours. Its `luma`
and `from_oklab` call `koukan_color::f32`. Its `oklab` has its own formula, and a test keeps it within 3e-7 of this crate
for the colours of the screen that are tried.

## Numbers that are not finite

Nothing panics. An OKLCH colour without a finite lightness becomes black, and one without a finite chroma or hue the grey
of its lightness. `SPEC.md` has the other cases.

## Other implementations

[SPEC.md](SPEC.md) says what is calculated, and [vectors/color.txt](vectors/color.txt) has values to compare with. The
WGSL has the same matrices, but takes values below 0 as 0 and a power for the cube root, so the last bits differ.

## License

AGPL-3.0-only. `THIRD_PARTY_NOTICES.md` at the root of the repository lists the parts that come from others.
