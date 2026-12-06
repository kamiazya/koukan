//! A CPU reading of the original pond reflection (tests/pond_original.wgsl) in Rust `f32`, shared by
//! tests/pond.rs and tests/gpu.rs. Written by hand. The expression is the original's, with the
//! built-ins as in the readings it uses:
//! * `oklab`, `from_oklab`, `value_noise`, `max(·, 0)` and `mix` are those of
//!   tests/common/color_reading.rs (the including file declares it as the module `orig`), with
//!   `pow(x, 1.0 / 3.0)` as Rust's `f32::powf`; `envelope_pond_with` takes the cube root line as a
//!   parameter;
//! * `smoothstep` and `clamp` are those of tests/common/brush_reading.rs (the module `brush_orig`).

#![allow(dead_code)]

use super::brush_orig::{clamp, smoothstep};
use super::orig::{from_oklab, max0, mix, oklab_with, pow_third, value_noise};

/// The reflected colour, with `cbrt` as the cube root line of `oklab`.
pub fn envelope_pond_with(c: [f32; 3], p: [f32; 2], pond: [f32; 2], night: f32, cbrt: impl Fn(f32) -> f32) -> [f32; 3] {
    let lab = oklab_with(c.map(max0), cbrt);
    let cloud = smoothstep(0.45, 0.75, value_noise([p[0] / pond[1] + 911.0, p[1] / (0.45 * pond[1]) + 911.0]));
    let water = [clamp(lab[0] + 0.12, 0.35, 0.7), 0.012, -0.07];
    let sky = [0.86, 0.025, 0.012];
    let refl = [0, 1, 2].map(|j| mix(water[j], sky[j], cloud));
    let w = pond[0] * (1.0 - 0.6 * night);
    from_oklab([0, 1, 2].map(|j| mix(lab[j], refl[j], w))).map(max0)
}

/// The reflected colour as the original computes it.
pub fn envelope_pond(c: [f32; 3], p: [f32; 2], pond: [f32; 2], night: f32) -> [f32; 3] {
    envelope_pond_with(c, p, pond, night, pow_third)
}

/// The same formula over the real numbers (`f64`, the inputs exact; the real cube root; the noise
/// is the `f32` reading's, since its hash depends on `f32` rounding by design).
pub fn envelope_pond_real(c: [f32; 3], p: [f32; 2], pond: [f32; 2], night: f32) -> [f64; 3] {
    let lab = super::orig::oklab_real(c.map(max0));
    let noise = f64::from(value_noise([p[0] / pond[1] + 911.0, p[1] / (0.45 * pond[1]) + 911.0]));
    let t = ((noise - 0.45) / 0.3).clamp(0.0, 1.0);
    let cloud = t * t * (3.0 - 2.0 * t);
    let water = [(lab[0] + 0.12).clamp(0.35, 0.7), 0.012, -0.07];
    let sky = [0.86, 0.025, 0.012];
    let w = f64::from(pond[0]) * (1.0 - 0.6 * f64::from(night));
    let m = |a: f64, b: f64, t: f64| a * (1.0 - t) + b * t;
    let mixed = [0, 1, 2].map(|j| m(lab[j], m(water[j], sky[j], cloud), w));
    let d = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let [x, y, z] = mixed;
    let r = [
        x + 0.3963377774 * y + 0.2158037573 * z,
        x - 0.1055613458 * y - 0.0638541728 * z,
        x - 0.0894841775 * y - 1.2914855480 * z,
    ];
    let lms = r.map(|v| v * v * v);
    [
        d(lms, [4.0767416621, -3.3077115913, 0.2309699292]),
        d(lms, [-1.2684380046, 2.6097574011, -0.3413193965]),
        d(lms, [-0.0041960863, -0.7034186147, 1.7076147010]),
    ]
    .map(|v| v.max(0.0))
}
