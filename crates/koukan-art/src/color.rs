//! Colour and noise helpers: `OKLab` (Björn Ottosson 2020) both ways, Rec. 709 luma, the hash
//! `hash21` and the value noise built on it. WGSL: [`crate::wgsl::Shader::Color`].
//!
//! `OKLab` separates lightness `L` from the hue `a`, `b`. The cube root is `pow(x, 1.0 / 3.0)` as
//! in the WGSL (`f32::powf` with the exponent `0.33333334`), so it is not the exact cube root:
//! within 3.9e-7 of the exact-cube-root reading per component on the sRGB grid `k / 255`.
//!
//! These are the formulas of the shader, for its tests and to follow it on the CPU. To choose colours on the CPU, take
//! `koukan-color`: it has `f64`, the encoding of sRGB, hues, gamut mapping and contrast.

#![expect(
    clippy::excessive_precision,
    clippy::unreadable_literal,
    reason = "the literals of the WGSL, digit for digit"
)]

use crate::builtin::{dot, fract, max, mix};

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
    let [x, y, z] = lab;
    let r = [
        x + 0.3963377774 * y + 0.2158037573 * z,
        x - 0.1055613458 * y - 0.0638541728 * z,
        x - 0.0894841775 * y - 1.2914855480 * z,
    ];
    let lms = r.map(|v| v * v * v);
    [
        dot(lms, [4.0767416621, -3.3077115913, 0.2309699292]),
        dot(lms, [-1.2684380046, 2.6097574011, -0.3413193965]),
        dot(lms, [-0.0041960863, -0.7034186147, 1.7076147010]),
    ]
    .map(|v| max(v, 0.0))
}

/// Rec. 709 luma of a linear colour.
#[must_use]
pub fn luma(c: [f32; 3]) -> f32 {
    dot(c, [0.2126, 0.7152, 0.0722])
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
