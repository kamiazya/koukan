//! Colour spaces of the screen, on the CPU, and the same functions for shaders ([`wgsl`]).
//!
//! ```
//! use koukan_color::{Srgb8, f64::{LinearRgb, Oklab, Oklch}};
//!
//! let navy = Srgb8::from_argb(0xff1f_3a5f);
//! let white = Srgb8 { r: 255, g: 255, b: 255 };
//!
//! // Lighter, with the same hue; the chroma is lowered if the screen cannot show it
//! let light = Oklch { l: 0.8, ..Oklch::from(navy) }.to_srgb8();
//! // Can text be read on it?
//! let contrast = LinearRgb::from(navy).luminance().contrast_ratio(LinearRgb::from(white).luminance());
//! assert!(contrast > 4.5);
//! // How different are two colours?
//! assert!(Oklab::from(navy).distance(light.into()) > 0.3);
//! ```
//!
//! | Module | Contents |
//! |---|---|
//! | [`mod@f32`], [`mod@f64`] | The same types in both precisions: linear sRGB, `OKLab` and its distance, `OKLCH`, gamut mapping, luminance, contrast |
//! | [`hue`] | The hues of a picture: a histogram, and the main hues far enough apart |
//! | [`wgsl`] | Functions for shaders: `OKLab` both ways, luminance, the curve of sRGB |
//!
//! Choose [`mod@f64`] for a palette, and [`mod@f32`] for many pixels or to follow a shader. A hue is a
//! number of degrees, in a type that names the unit ([`f64::Degrees`]).
//!
//! Linear colours have the primaries of Rec. 709 and the white D65. `OKLab` is by Björn Ottosson (2020), with the
//! matrices of his code. The contrast is that of WCAG 2.2. `SPEC.md` has the formulas, the rounding and the
//! tolerances, and `vectors/color.txt` values for other implementations.
//!
//! No input is an error and nothing panics. A colour with a NaN or an infinity still becomes a colour of the screen:
//! see [`f64::Oklch::to_srgb8`] and [`f64::LinearRgb::to_srgb8`]. The other functions return what the arithmetic gives.

/// Runs the Rust examples of the README as tests, so that the text and the API stay in step.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

pub mod hue;
pub mod wgsl;

/// The functions of [`wgsl`] as a WESL package. The build.rs of the caller adds `koukan_color::koukan_color::PACKAGE` to its
/// resolver; a shader then writes `import koukan_color::color::oklab;`.
#[cfg(feature = "wesl")]
pub mod koukan_color {
    use wesl_core::{StaticPackage, StaticPackageModule};

    pub static PACKAGE: StaticPackage = StaticPackage {
        crate_name: "koukan_color",
        root: &StaticPackageModule {
            name: "koukan_color",
            source: "",
            submodules: &[&StaticPackageModule {
                name: "color",
                source: concat!(
                    "public ",
                    include_str!("../shaders/oklab.wgsl"),
                    "\npublic ",
                    include_str!("../shaders/from_oklab.wgsl"),
                    "\npublic ",
                    include_str!("../shaders/luma.wgsl"),
                    "\npublic ",
                    include_str!("../shaders/srgb_to_linear.wgsl"),
                    "\npublic ",
                    include_str!("../shaders/linear_to_srgb.wgsl"),
                ),
                submodules: &[],
            }],
        },
        dependencies: &[],
    };
}

/// A colour as the screen takes it: sRGB with 8 bits a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Srgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Srgb8 {
    /// From `0xAARRGGBB`. The alpha is not read.
    #[must_use]
    pub const fn from_argb(argb: u32) -> Self {
        let [_, r, g, b] = argb.to_be_bytes();
        Self { r, g, b }
    }

    /// `0xffRRGGBB`: opaque.
    #[must_use]
    pub const fn to_argb(self) -> u32 {
        u32::from_be_bytes([0xff, self.r, self.g, self.b])
    }
}

/// Defines the module `$module` with every type in the precision of the same name, so that the formulas are written once.
macro_rules! precision {
    ($(#[$meta:meta])* $module:ident) => {
        $(#[$meta])*
        pub mod $module {
            use crate::Srgb8;

            /// Linear red, green and blue: 0 to 1 within the gamut of the screen, and defined outside it.
            #[derive(Clone, Copy, Debug, PartialEq)]
            pub struct LinearRgb {
                pub r: $module,
                pub g: $module,
                pub b: $module,
            }

            /// `OKLab`: lightness (0 to 1), and the opponent axes green to red and blue to yellow.
            #[derive(Clone, Copy, Debug, PartialEq)]
            pub struct Oklab {
                pub l: $module,
                pub a: $module,
                pub b: $module,
            }

            /// An angle in degrees. It names the unit and no more: calculate with the number, `.0`. `==` compares the numbers,
            /// so `Degrees(0.0)` and `Degrees(360.0)` are not equal, though they are the same hue.
            #[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
            pub struct Degrees(pub $module);

            /// `OKLab` in polar form: lightness (0 to 1), chroma (0 is grey) and hue.
            #[derive(Clone, Copy, Debug, PartialEq)]
            pub struct Oklch {
                pub l: $module,
                pub c: $module,
                /// The hue: the direction from grey, 0 towards positive `a` and 90 towards positive `b` of [`Oklab`]. When
                /// computed it is at least 0 and below 360. Any finite angle is taken, and kept as it is: -30, 330 and 690
                /// are the same hue. Many turns cost precision, most of all in `f32`. A grey has no hue: the angle computed
                /// for it is the direction of a rounding error, so look at the chroma first (`SPEC.md` has a limit).
                pub h: Degrees,
            }

            /// The relative luminance of WCAG: 0 for black, 1 for white.
            #[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
            pub struct Luminance(pub $module);

            type Row = [$module; 3];

            // The matrices of Björn Ottosson, with his ten digits (THIRD_PARTY_NOTICES.md)
            const RGB_TO_LMS: [Row; 3] = [
                [0.4122214708, 0.5363325363, 0.0514459929],
                [0.2119034982, 0.6806995451, 0.1073969566],
                [0.0883024619, 0.2817188376, 0.6299787005],
            ];
            const LMS_TO_LAB: [Row; 3] = [
                [0.2104542553, 0.7936177850, -0.0040720468],
                [1.9779984951, -2.4285922050, 0.4505937099],
                [0.0259040371, 0.7827717662, -0.8086757660],
            ];
            const LAB_TO_LMS: [Row; 3] = [
                [1.0, 0.3963377774, 0.2158037573],
                [1.0, -0.1055613458, -0.0638541728],
                [1.0, -0.0894841775, -1.2914855480],
            ];
            const LMS_TO_RGB: [Row; 3] = [
                [4.0767416621, -3.3077115913, 0.2309699292],
                [-1.2684380046, 2.6097574011, -0.3413193965],
                [-0.0041960863, -0.7034186147, 1.7076147010],
            ];

            fn mul(m: &[Row; 3], v: Row) -> Row {
                m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
            }

            /// Decodes one sRGB value (0 to 1) to linear. Values outside are not clamped: below 0 the straight part of
            /// the curve goes on. NaN stays NaN.
            #[must_use]
            pub fn srgb_to_linear(v: $module) -> $module {
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            }

            /// Encodes one linear value to sRGB, clamped to 0 to 1. NaN stays NaN.
            #[must_use]
            pub fn linear_to_srgb(v: $module) -> $module {
                let v = v.clamp(0.0, 1.0);
                if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
            }

            impl LinearRgb {
                /// The nearest colour of the screen (a half is rounded up). Each component is clamped to 0 to 1, which
                /// can shift the hue of a colour out of gamut; [`Oklch::to_srgb8`] keeps it. A NaN component becomes 0.
                #[must_use]
                pub fn to_srgb8(self) -> Srgb8 {
                    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "0 to 255.5, or NaN")]
                    let [r, g, b] = [self.r, self.g, self.b].map(|v| (linear_to_srgb(v) * 255.0 + 0.5).floor() as u8);
                    Srgb8 { r, g, b }
                }

                /// Whether the screen can show the colour: each component is within 0 to 1, but for 1e-4. (The rounding
                /// of the matrices puts white itself a little outside.) False if a component is NaN.
                #[must_use]
                pub fn is_in_gamut(self) -> bool {
                    [self.r, self.g, self.b].iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v))
                }

                /// The relative luminance. Meant for colours within the gamut.
                #[must_use]
                pub fn luminance(self) -> Luminance {
                    Luminance(0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b)
                }
            }

            impl Luminance {
                /// The contrast ratio of WCAG, from 1 to 21 for luminances from 0 to 1. The order does not matter. If one
                /// of the two is NaN the ratio is 1, the lowest; if both are, it is NaN.
                #[must_use]
                pub fn contrast_ratio(self, other: Self) -> $module {
                    (self.0.max(other.0) + 0.05) / (self.0.min(other.0) + 0.05)
                }
            }

            impl From<Srgb8> for LinearRgb {
                fn from(v: Srgb8) -> Self {
                    let [r, g, b] = [v.r, v.g, v.b].map(|v| srgb_to_linear($module::from(v) / 255.0));
                    Self { r, g, b }
                }
            }

            /// Defined outside the gamut too (the cube root keeps the sign).
            impl From<LinearRgb> for Oklab {
                fn from(v: LinearRgb) -> Self {
                    let [l, a, b] = mul(&LMS_TO_LAB, mul(&RGB_TO_LMS, [v.r, v.g, v.b]).map($module::cbrt));
                    Self { l, a, b }
                }
            }

            impl From<Srgb8> for Oklab {
                fn from(v: Srgb8) -> Self {
                    LinearRgb::from(v).into()
                }
            }

            /// Outside the gamut, components are below 0 or above 1.
            impl From<Oklab> for LinearRgb {
                fn from(v: Oklab) -> Self {
                    let [r, g, b] = mul(&LMS_TO_RGB, mul(&LAB_TO_LMS, [v.l, v.a, v.b]).map(|v| v * v * v));
                    Self { r, g, b }
                }
            }

            impl Oklab {
                /// The straight distance: 1 from black to white. A limit for another colour difference, such as
                /// CIEDE2000, cannot be converted to a limit for this one.
                #[must_use]
                pub fn distance(self, other: Self) -> $module {
                    let [l, a, b] = [self.l - other.l, self.a - other.a, self.b - other.b];
                    (l * l + a * a + b * b).sqrt()
                }
            }

            /// With a NaN in `a` or `b` the hue is 0, and the chroma is NaN (infinite if the other one is infinite).
            impl From<Oklab> for Oklch {
                fn from(v: Oklab) -> Self {
                    let h = v.b.atan2(v.a).to_degrees();
                    let h = if h < 0.0 { h + 360.0 } else { h };
                    // A hue just below 0 rounds up to 360
                    let h = Degrees(if h < 360.0 { h } else { 0.0 });
                    Self { l: v.l, c: v.a.hypot(v.b), h }
                }
            }

            /// A chroma of 0 is a grey, whatever the hue. With another chroma, `a` and `b` are NaN if the hue is not finite;
            /// [`Oklch::to_gamut`] gives the grey for that too.
            impl From<Oklch> for Oklab {
                fn from(v: Oklch) -> Self {
                    let h = if v.c == 0.0 && !v.h.0.is_finite() { 0.0 } else { v.h.0 };
                    let (sin, cos) = h.to_radians().sin_cos();
                    Self { l: v.l, a: v.c * cos, b: v.c * sin }
                }
            }

            impl From<LinearRgb> for Oklch {
                fn from(v: LinearRgb) -> Self {
                    Oklab::from(v).into()
                }
            }

            impl From<Srgb8> for Oklch {
                fn from(v: Srgb8) -> Self {
                    Oklab::from(v).into()
                }
            }

            impl From<Oklch> for LinearRgb {
                fn from(v: Oklch) -> Self {
                    Oklab::from(v).into()
                }
            }

            impl Oklch {
                /// The colour itself if the screen can show it ([`LinearRgb::is_in_gamut`]). Else the same lightness and hue
                /// with a lower chroma that the screen can show, found by 24 halvings: where the gamut ends, or one of the
                /// ends if a hue leaves the gamut and enters it again, so not always the largest chroma. If no chroma
                /// tried can be shown, as for a lightness well below 0 or above 1, the lightness stays and the chroma is 0.
                /// Without a finite chroma and hue it is the grey of the lightness.
                #[must_use]
                pub fn to_gamut(self) -> Self {
                    if !self.h.0.is_finite() {
                        return Self { c: 0.0, h: Degrees(0.0), ..self };
                    }
                    let shown = |c| LinearRgb::from(Self { c, ..self }).is_in_gamut();
                    if shown(self.c) {
                        return self;
                    }
                    let (mut low, mut high) = (0.0, self.c);
                    for _ in 0..24 {
                        let middle = (low + high) / 2.0;
                        if shown(middle) { low = middle } else { high = middle }
                    }
                    Self { c: low, ..self }
                }

                /// The colour of the screen, after [`Self::to_gamut`]. A lightness above 1 gives white, and one below 0
                /// black (just below 0, black or a few steps from it). Without a finite lightness (NaN or an infinity), or
                /// with one so large that the arithmetic overflows (from about 1e103 in `f64` and 1e13 in `f32`), it is
                /// black; without a finite chroma or hue, the grey of the lightness.
                #[must_use]
                pub fn to_srgb8(self) -> Srgb8 {
                    LinearRgb::from(self.to_gamut()).to_srgb8()
                }
            }
        }
    };
}

precision!(
    /// In `f32`, for many pixels or to follow a shader: `OKLab` is within 1e-6 of [`mod@crate::f64`].
    #[expect(clippy::excessive_precision, reason = "the same literals in both precisions")]
    f32
);
precision!(
    /// In `f64`, the reference: the shared vectors are its values.
    f64
);
