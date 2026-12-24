//! A CPU reading of the original stroke marks (tests/marks_original.wgsl) in Rust `f32`, shared by
//! tests/marks.rs, tests/gpu.rs and benches/speed.rs. Written by hand. The expressions are the
//! original's, character for character but for the built-ins, which are written by their WGSL
//! definitions as in tests/common/brush_reading.rs (`mix`, `max`, `min`, `clamp`, `smoothstep`;
//! `cv_stroke_lift` is that file's, `value_noise` that of tests/common/color_reading.rs) and:
//! * `abs(e)` is Rust's `f32::abs`;
//! * `step(edge, x)` is `1` if `edge <= x`, otherwise `0` (WGSL § 17.5.66);
//! * `length(e)` of a `vec2` is `sqrt(e.x * e.x + e.y * e.y)` (WGSL defines it as
//!   `sqrt(dot(e, e))`);
//! * in `cv_stroke_paint`, `pow` with a non-integer exponent, `pow(w, 2.0)`, `exp` and `sin` are
//!   parameters (`Builtins`): Rust's `powf`, `exp` and `sin` (the platform's libm), or the choices
//!   of the generated code.
//!
//! The including crate declares the modules `brush_orig` (tests/common/brush_reading.rs) and
//! `color_orig` (tests/common/color_reading.rs) at its root.

#![allow(dead_code)]

use crate::brush_orig::{clamp, cv_stroke_lift, max, min, mix, pow_powf, smoothstep};

fn value_noise(p: [f32; 2]) -> f32 {
    crate::color_orig::value_noise(p)
}

pub fn step(edge: f32, x: f32) -> f32 {
    if edge <= x { 1.0 } else { 0.0 }
}

pub fn length(e: [f32; 2]) -> f32 {
    (e[0] * e[0] + e[1] * e[1]).sqrt()
}

pub fn cv_stroke_bend(v: f32, t: f32, bend: f32, wide: f32) -> f32 {
    v - bend * t * t * 0.5 * wide
}

pub fn cv_stroke_split(t: f32, v: f32, wide: f32, speed: f32, h2: f32, h3: f32) -> f32 {
    let bristle = value_noise([v / max(wide, 1.0) * 14.0, h2 * 7.0]);
    let tip_end = 1.0 - 0.7 * speed * bristle;
    let tail = smoothstep(cv_stroke_lift(speed), 1.0, t) * speed;
    (1.0 - smoothstep(tip_end - 0.05, tip_end, t))
        * (1.0 - tail * step(value_noise([v / max(wide, 1.0) * 9.0, h3 * 5.0]), 0.5))
        * mix(1.0, smoothstep(0.25, 0.55, bristle), tail)
}

/// The built-ins of `cv_stroke_paint` that the IR does not have or computes its own way.
pub struct Builtins {
    /// `pow(along, mix(1.2, 0.7, speed))`.
    pub pow: fn(f32, f32) -> f32,
    /// `pow(w, 2.0)`.
    pub square: fn(f32) -> f32,
    pub exp: fn(f32) -> f32,
    pub sin: fn(f32) -> f32,
}

/// Rust's libm: `powf` for both powers (`pow(w, 2.0)` as `brush_orig::pow_powf`, which keeps the
/// compiler from replacing the call by `w * w`), `exp`, `sin`.
pub const LIBM: Builtins = Builtins { pow: f32::powf, square: |w| pow_powf(w, 2.0), exp: f32::exp, sin: f32::sin };

/// The generated code's choices: `pow(w, 2.0)` as `w * w`, `exp` as evidentc's `exp` program at
/// `-min(s, 87)` and `0` from `s = 87` on (`exp_model`); `powf` and `sin` of Rust, as the caller
/// of the generated parts supplies them in tests/marks.rs.
pub const MODEL: Builtins = Builtins { pow: f32::powf, square: |w| w * w, exp: exp_model, sin: f32::sin };

/// evidentc's `Evidentc.Ir.Exp.program`, transcribed by hand: argument reduction, a polynomial of
/// degree 7 and a scaling by a power of two.
pub fn exp_ir(x: f32) -> f32 {
    let t = x * 1.4426950408889634 + 127.5;
    let k = t.trunc() - 127.0;
    let r = (x - k * 0.693145751953125) - k * 0.0000014286068203094172;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.16666666666666666
                    + r * (0.041666666666666664 + r * (0.008333333333333333 + r * (0.001388888888888889 + r * 0.0001984126984126984))))));
    p * f32::from_bits((t as u32) << 23)
}

/// `exp(-s)` as the generated heaps compute it, called with `x = -s`.
pub fn exp_model(x: f32) -> f32 {
    let s = -x;
    if s < 87.0 { exp_ir(-s) } else { 0.0 }
}

pub fn cv_stroke_paint_with(a: f32, t: f32, speed: f32, v: f32, u: f32, wide: f32, h2: f32, h3: f32, b: &Builtins) -> f32 {
    let along = clamp((t + 1.0) * 0.5, 0.0, 1.0);
    let amount = mix(1.0, mix(0.55, 0.2, speed), (b.pow)(along, mix(1.2, 0.7, speed)));
    let start_heap = 0.7 * (b.exp)(-(b.square)((along - 0.1) / 0.07));
    let end_heap = 0.6 * (1.0 - speed) * (b.exp)(-(b.square)((along - 0.9) / 0.05));
    let ends = smoothstep(0.0, 0.1, along) * (1.0 - smoothstep(0.9, 1.0, along));
    let ridge = amount * 0.45 * smoothstep(0.35, 0.72, a) * (1.0 - smoothstep(0.72, 1.0, a));
    let body = amount * (1.0 - smoothstep(0.55, 1.0, a));
    let groove_f = 22.0 / max(wide, 1.0);
    let groove = (0.04 + 0.14 * (1.0 - amount)) * (b.sin)(v * groove_f + h2 * 6.0)
        * (0.5 + 0.5 * value_noise([u / max(wide, 1.0) * 2.0, h3 * 9.0]))
        * (1.0 - a);
    (body + ridge + groove) * ends + (start_heap + end_heap) * (1.0 - a * a)
}

/// The original with Rust's libm.
pub fn cv_stroke_paint(a: f32, t: f32, speed: f32, v: f32, u: f32, wide: f32, h2: f32, h3: f32) -> f32 {
    cv_stroke_paint_with(a, t, speed, v, u, wide, h2, h3, &LIBM)
}

/// The same formula over the real numbers (`f64`, the literals as decimals), with the noise of the
/// grooves computed in `f32` as the original computes it.
pub fn cv_stroke_paint_real(a: f64, t: f64, speed: f64, v: f64, u: f32, wide: f64, h2: f64, h3: f32) -> f64 {
    let mix = |a: f64, b: f64, t: f64| a * (1.0 - t) + b * t;
    let clamp = |x: f64, lo: f64, hi: f64| x.max(lo).min(hi);
    let smooth = |lo: f64, hi: f64, x: f64| {
        let t = clamp((x - lo) / (hi - lo), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let along = clamp((t + 1.0) * 0.5, 0.0, 1.0);
    let amount = mix(1.0, mix(0.55, 0.2, speed), along.powf(mix(1.2, 0.7, speed)));
    let start_heap = 0.7 * (-((along - 0.1) / 0.07).powi(2)).exp();
    let end_heap = 0.6 * (1.0 - speed) * (-((along - 0.9) / 0.05).powi(2)).exp();
    let ends = smooth(0.0, 0.1, along) * (1.0 - smooth(0.9, 1.0, along));
    let ridge = amount * 0.45 * smooth(0.35, 0.72, a) * (1.0 - smooth(0.72, 1.0, a));
    let body = amount * (1.0 - smooth(0.55, 1.0, a));
    let groove_f = 22.0 / wide.max(1.0);
    let noise = f64::from(value_noise([u / max(wide as f32, 1.0) * 2.0, h3 * 9.0]));
    let groove = (0.04 + 0.14 * (1.0 - amount)) * (v * groove_f + h2 * 6.0).sin() * (0.5 + 0.5 * noise) * (1.0 - a);
    (body + ridge + groove) * ends + (start_heap + end_heap) * (1.0 - a * a)
}

pub fn cv_stroke_outline(u: f32, v: f32, half_w: f32, end_len: f32, soft: f32, round_k: f32, ragged: f32, h: f32) -> f32 {
    let hw = max(half_w, 1e-3) * (1.0 + ragged * (2.0 * value_noise([u / (max(half_w, 1e-3) * 1.4), h * 41.0]) - 1.0));
    let r = min(hw * round_k, max(end_len, 0.0));
    let q = [u.abs() - (end_len - r), v.abs() - (hw - r)];
    let sd = length([max(q[0], 0.0), max(q[1], 0.0)]) + min(max(q[0], q[1]), 0.0) - r;
    1.0 - smoothstep(-soft, 0.0, sd)
}
