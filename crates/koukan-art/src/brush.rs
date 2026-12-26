//! A brush stroke: where it lifts off and its width factor along the stroke. WGSL:
//! [`crate::wgsl::Shader::Brush`].
//!
//! `t` runs from -1 (the entry) to 1 (the exit) along the stroke; `speed` is 0 (slow) to 1 (fast).

use crate::builtin::{clamp, max, mix, smoothstep};

/// Where along the stroke (`t`) the brush starts to lift: 0.5 when slow, 0.05 when fast.
#[must_use]
pub fn cv_stroke_lift(speed: f32) -> f32 {
    mix(0.5, 0.05, speed)
}

/// The width factor at `t`: a swelling at the entry, a thinning towards the exit, and a rounded
/// corner at the entry over the length `0.5 wide / half_len` (in units of `t`).
///
/// The rounding is `sqrt(1 - w²)`; the square is `w * w` (exact up to one rounding; the earlier
/// WGSL wrote `pow(w, 2.0)`, which a GPU computes as `exp2(2 log2(w))`).
#[must_use]
pub fn cv_stroke_width(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    let w = 1.0 - clamp((t + 1.0) / max(0.5 * wide / max(half_len, 1e-3), 1e-3), 0.0, 1.0);
    (1.0 + 0.08 * (1.0 - smoothstep(-1.0, -0.6, t)))
        * mix(1.0, mix(0.7, 0.25, speed), smoothstep(cv_stroke_lift(speed), 1.0, t))
        * mix(0.6, 1.0, (1.0 - w * w).sqrt())
}
