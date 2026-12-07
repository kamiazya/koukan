//! A CPU reading of the original tone steps (tests/print_original.wgsl) in Rust `f32`, shared by
//! tests/print.rs and tests/gpu.rs. Written by hand. The expression is the original's, with the
//! built-ins written by their WGSL definitions:
//! * `floor(e)` is Rust's `f32::floor` and `fract(e)` is `e - floor(e)` (WGSL § 17.5.24);
//! * `smoothstep` and `clamp` are those of tests/common/brush_reading.rs, which the including
//!   file declares as the module `brush_orig`.

#![allow(dead_code)]

use super::brush_orig::smoothstep;

pub fn fract(e: f32) -> f32 {
    e - e.floor()
}

pub fn print_steps(l: f32, steps: f32, soft: f32) -> f32 {
    let s = l * steps;
    let f = fract(s);
    let k = smoothstep(0.5 - soft, 0.5 + soft, f);
    (s.floor() + k) / steps
}

/// The same formula over the real numbers (`f64`, the inputs exact).
pub fn print_steps_real(l: f64, steps: f64, soft: f64) -> f64 {
    let s = l * steps;
    let f = s - s.floor();
    let t = ((f - (0.5 - soft)) / (2.0 * soft)).clamp(0.0, 1.0);
    (s.floor() + t * t * (3.0 - 2.0 * t)) / steps
}
