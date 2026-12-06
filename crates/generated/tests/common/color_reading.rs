//! A CPU reading of the original colour and noise helpers (tests/color_original.wgsl) in Rust
//! `f32`, shared by tests/color.rs and benches/speed.rs. Written by hand.
//!
//! WGSL leaves several things open that a CPU reading has to fix; each choice is the WGSL
//! specification's own definition where it has one:
//! * `dot(x, y)` is `(x0 * y0 + x1 * y1) + x2 * y2`, left to right, without fusion;
//! * `max(e1, e2)` is `e2` if `e1 < e2`, otherwise `e1` (WGSL § 17.5.41);
//! * `fract(e)` is `e - floor(e)` (WGSL § 17.5.28; Rust's `f32::fract` is `e - trunc(e)`, which
//!   differs for negative `e`);
//! * `mix(e1, e2, e3)` is `e1 * (1 - e3) + e2 * e3` (WGSL § 17.5.42);
//! * `pow(x, 1.0 / 3.0)` is Rust's `f32::powf` (the platform's libm) with the `f32` exponent
//!   `1.0 / 3.0 = 0.33333334`; WGSL only bounds `pow` by `exp2(y * log2(x))`.
//!
//! The literals are those of the original, as `f32`.

#![allow(dead_code)]

pub fn dot(x: [f32; 3], y: [f32; 3]) -> f32 {
    (x[0] * y[0] + x[1] * y[1]) + x[2] * y[2]
}

pub fn max0(x: f32) -> f32 {
    if x < 0.0 { 0.0 } else { x }
}

pub fn fract(x: f32) -> f32 {
    x - x.floor()
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

/// The cube root line of `oklab`, on one component: `pow(max(x, 0.0), 1.0 / 3.0)`.
pub fn pow_third(x: f32) -> f32 {
    max0(x).powf(1.0 / 3.0)
}

pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    oklab_with(c, pow_third)
}

/// `oklab` with `cbrt` in place of the cube root line `pow_third`.
pub fn oklab_with(c: [f32; 3], cbrt: impl Fn(f32) -> f32) -> [f32; 3] {
    let lms = [
        dot(c, [0.4122214708, 0.5363325363, 0.0514459929]),
        dot(c, [0.2119034982, 0.6806995451, 0.1073969566]),
        dot(c, [0.0883024619, 0.2817188376, 0.6299787005]),
    ];
    let r = lms.map(cbrt);
    [
        dot(r, [0.2104542553, 0.7936177850, -0.0040720468]),
        dot(r, [1.9779984951, -2.4285922050, 0.4505937099]),
        dot(r, [0.0259040371, 0.7827717662, -0.8086757660]),
    ]
}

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
    .map(max0)
}

pub fn luma(c: [f32; 3]) -> f32 {
    dot(c, [0.2126, 0.7152, 0.0722])
}

pub fn hash21(p: [f32; 2]) -> f32 {
    let mut q = [fract(p[0] * 0.1031), fract(p[1] * 0.1030)];
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[0] + 33.33);
    q = [q[0] + d, q[1] + d];
    fract((q[0] + q[1]) * q[0])
}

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

/// The real-number OKLab of `c` (cube root, no clamping beyond `max(lms, 0)`), in `f64`.
pub fn oklab_real(c: [f32; 3]) -> [f64; 3] {
    let c = c.map(f64::from);
    let d = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let lms = [
        d(c, [0.4122214708, 0.5363325363, 0.0514459929]),
        d(c, [0.2119034982, 0.6806995451, 0.1073969566]),
        d(c, [0.0883024619, 0.2817188376, 0.6299787005]),
    ];
    let r = lms.map(|x| x.max(0.0).cbrt());
    [
        d(r, [0.2104542553, 0.7936177850, -0.0040720468]),
        d(r, [1.9779984951, -2.4285922050, 0.4505937099]),
        d(r, [0.0259040371, 0.7827717662, -0.8086757660]),
    ]
}

/// The real-number `from_oklab`, in `f64`.
pub fn from_oklab_real(lab: [f32; 3]) -> [f64; 3] {
    let [x, y, z] = lab.map(f64::from);
    let d = |x: [f64; 3], y: [f64; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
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

pub fn luma_real(c: [f32; 3]) -> f64 {
    let c = c.map(f64::from);
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
