//! Colour and noise helpers: `OKLab` (Björn Ottosson 2020) both ways, Rec. 709 luma, the hash
//! `hash21` and the value noise built on it. WGSL: [`crate::wgsl::Shader::Color`].
//!
//! `OKLab` separates lightness `L` from the hue `a`, `b`. The cube root is `pow(x, 1.0 / 3.0)` as
//! in the WGSL (`f32::powf` with the exponent `0.33333334`), so it is not the exact cube root:
//! within 3.9e-7 of the exact-cube-root reading per component on the sRGB grid `k / 255`.
//!
//! These functions follow the shader on the CPU, and test it. To choose colours on the CPU, take `koukan-color`: it has
//! `f64`, the encoding of sRGB, hues, gamut mapping and contrast. [`luma`] and [`from_oklab`] call it. Only [`oklab`] has
//! its own formula, because `koukan-color` takes the exact cube root and the last bits would differ from before.

#![expect(
    clippy::excessive_precision,
    clippy::unreadable_literal,
    reason = "the literals of the WGSL, digit for digit"
)]

use crate::builtin::{dot, fract, max, mix};
use koukan_color::f32::{LinearRgb, Oklab};

/// Linear sRGB to `OKLab` (`L`, `a`, `b`). Negative LMS values are taken as 0.
#[must_use]
pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    let lms = [
        dot(c, [0.4122214708, 0.5363325363, 0.0514459929]),
        dot(c, [0.2119034982, 0.6806995451, 0.1073969566]),
        dot(c, [0.0883024619, 0.2817188376, 0.6299787005]),
    ];
    let r = lms.map(|x| max(x, 0.0).powf(1.0 / 3.0));
    [
        dot(r, [0.2104542553, 0.7936177850, -0.0040720468]),
        dot(r, [1.9779984951, -2.4285922050, 0.4505937099]),
        dot(r, [0.0259040371, 0.7827717662, -0.8086757660]),
    ]
}

/// `OKLab` to linear sRGB, each component at least 0.
#[must_use]
pub fn from_oklab(lab: [f32; 3]) -> [f32; 3] {
    let [l, a, b] = lab;
    let LinearRgb { r, g, b } = Oklab { l, a, b }.into();
    [r, g, b].map(|v| max(v, 0.0))
}

/// Rec. 709 luma of a linear colour.
#[must_use]
pub fn luma(c: [f32; 3]) -> f32 {
    let [r, g, b] = c;
    LinearRgb { r, g, b }.luminance().0
}

/// A hash of a point to [0, 1) (Dave Hoskins' `hash12` family: `fract` of products).
#[must_use]
pub fn hash21(p: [f32; 2]) -> f32 {
    let q = [fract(p[0] * 0.1031), fract(p[1] * 0.1030)];
    // q += dot(q, q.yx + 33.33)
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[0] + 33.33);
    let q = [q[0] + d, q[1] + d];
    fract((q[0] + q[1]) * q[0])
}

/// Value noise: [`hash21`] at the corners of the unit cell around `p`, blended with the
/// smooth weights `f f (3 - 2 f)`. In [0, 1].
#[must_use]
pub fn value_noise(p: [f32; 2]) -> f32 {
    let i = [p[0].floor(), p[1].floor()];
    let f = [fract(p[0]), fract(p[1])];
    let u = f.map(|f| f * f * (3.0 - 2.0 * f));
    let a = hash21(i);
    let b = hash21([i[0] + 1.0, i[1] + 0.0]);
    let c = hash21([i[0] + 0.0, i[1] + 1.0]);
    let d = hash21([i[0] + 1.0, i[1] + 1.0]);
    mix(mix(a, b, u[0]), mix(c, d, u[0]), u[1])
}
