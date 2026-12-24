//! A CPU reading of the original brush stroke width (tests/brush_original.wgsl) in Rust `f32`,
//! shared by tests/brush.rs and benches/speed.rs. Written by hand. The two expressions are the
//! original's, character for character but for the built-ins, which are written by their WGSL
//! definitions:
//! * `mix(e1, e2, e3)` is `e1 * (1 - e3) + e2 * e3` (WGSL § 17.5.42);
//! * `max(e1, e2)` is `e2` if `e1 < e2`, otherwise `e1`; `min` likewise; `clamp(e, low, high)` is
//!   `min(max(e, low), high)` (one of the two values WGSL allows);
//! * `smoothstep(low, high, x)` is `t * t * (3 - 2 t)` with `t = clamp((x - low) / (high - low), 0, 1)`;
//! * `pow(x, 2.0)` is a parameter: Rust's `f32::powf` (the platform's libm; WGSL only bounds
//!   `pow` by `exp2(y * log2(x))`) or `x * x`.

#![allow(dead_code)]

use std::hint::black_box;

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

pub fn max(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}

pub fn min(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

pub fn clamp(e: f32, low: f32, high: f32) -> f32 {
    min(max(e, low), high)
}

pub fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let t = clamp((x - low) / (high - low), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn sqrt(x: f32) -> f32 {
    x.sqrt()
}

/// `pow(x, 2.0)` as Rust's `powf`. The exponent goes through `black_box`: with a constant 2 the
/// compiler replaces the call by `x * x`, and the libm is never called.
pub fn pow_powf(x: f32, y: f32) -> f32 {
    x.powf(black_box(y))
}

/// `pow(x, 2.0)` as the product `x * x`, the generated code's reading.
pub fn pow_square(x: f32, _y: f32) -> f32 {
    x * x
}

pub fn cv_stroke_lift(speed: f32) -> f32 {
    mix(0.5, 0.05, speed)
}

pub fn cv_stroke_width_with(t: f32, speed: f32, wide: f32, half_len: f32, pow: fn(f32, f32) -> f32) -> f32 {
    (1.0 + 0.08 * (1.0 - smoothstep(-1.0, -0.6, t))) * mix(1.0, mix(0.7, 0.25, speed), smoothstep(cv_stroke_lift(speed), 1.0, t))
        * mix(0.6, 1.0, sqrt(1.0 - pow(1.0 - clamp((t + 1.0) / max(0.5 * wide / max(half_len, 1e-3), 1e-3), 0.0, 1.0), 2.0)))
}

/// The original with `pow` as Rust's `powf`.
pub fn cv_stroke_width(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    cv_stroke_width_with(t, speed, wide, half_len, pow_powf)
}

/// The same formula over the real numbers (`f64`, the literals as decimals).
pub fn cv_stroke_width_real(t: f64, speed: f64, wide: f64, half_len: f64) -> f64 {
    let mix = |a: f64, b: f64, t: f64| a * (1.0 - t) + b * t;
    let clamp = |x: f64, lo: f64, hi: f64| x.max(lo).min(hi);
    let smooth = |lo: f64, hi: f64, x: f64| {
        let t = clamp((x - lo) / (hi - lo), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let lift = mix(0.5, 0.05, speed);
    (1.0 + 0.08 * (1.0 - smooth(-1.0, -0.6, t))) * mix(1.0, mix(0.7, 0.25, speed), smooth(lift, 1.0, t))
        * mix(0.6, 1.0, (1.0 - (1.0 - clamp((t + 1.0) / (0.5 * wide / half_len.max(1e-3)).max(1e-3), 0.0, 1.0)).powi(2)).sqrt())
}
