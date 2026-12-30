//! Stroke marks: the bend of a curving stroke, its split bristle tips, the height of its paint
//! layer and its outline. WGSL: [`crate::wgsl::Shader::Marks`] (it uses `Brush` and `Color`).
//!
//! `t` runs from -1 to 1 along the stroke, `v` across it and `u` along it in pixels, `wide` is the
//! stroke's width in pixels; `h`, `h2`, `h3` are per-stroke random numbers in [0, 1).

use crate::brush::cv_stroke_lift;
use crate::builtin::{clamp, length, max, min, mix, smoothstep, step};
use crate::color::value_noise;

/// The cross coordinate of a stroke bent by `bend` (a parabola along `t`).
#[must_use]
pub fn cv_stroke_bend(v: f32, t: f32, bend: f32, wide: f32) -> f32 {
    v - bend * t * t * 0.5 * wide
}

/// How much paint is left where a fast stroke breaks up into its bristles (0 to 1).
#[must_use]
pub fn cv_stroke_split(t: f32, v: f32, wide: f32, speed: f32, h2: f32, h3: f32) -> f32 {
    let bristle = value_noise([v / max(wide, 1.0) * 14.0, h2 * 7.0]);
    let tip_end = 1.0 - 0.7 * speed * bristle;
    let tail = smoothstep(cv_stroke_lift(speed), 1.0, t) * speed;
    (1.0 - smoothstep(tip_end - 0.05, tip_end, t))
        * (1.0 - tail * step(value_noise([v / max(wide, 1.0) * 9.0, h3 * 5.0]), 0.5))
        * mix(1.0, smoothstep(0.25, 0.55, bristle), tail)
}

/// The height of the paint layer at `a` (0 in the middle of the stroke, 1 at its edge) and `t`:
/// the body, a ridge near the edge, bristle grooves, and the heaps where the stroke starts and
/// ends. The heaps' squares are `w * w` (the earlier WGSL wrote `pow(w, 2.0)`).
#[must_use]
#[expect(clippy::too_many_arguments, reason = "the parameters of the WGSL function")]
pub fn cv_stroke_paint(a: f32, t: f32, speed: f32, v: f32, u: f32, wide: f32, h2: f32, h3: f32) -> f32 {
    let along = clamp((t + 1.0) * 0.5, 0.0, 1.0);
    let amount = mix(1.0, mix(0.55, 0.2, speed), along.powf(mix(1.2, 0.7, speed)));
    let start = (along - 0.1) / 0.07;
    let end = (along - 0.9) / 0.05;
    let start_heap = 0.7 * (-(start * start)).exp();
    let end_heap = 0.6 * (1.0 - speed) * (-(end * end)).exp();
    let ends = smoothstep(0.0, 0.1, along) * (1.0 - smoothstep(0.9, 1.0, along));
    let ridge = amount * 0.45 * smoothstep(0.35, 0.72, a) * (1.0 - smoothstep(0.72, 1.0, a));
    let body = amount * (1.0 - smoothstep(0.55, 1.0, a));
    let groove_f = 22.0 / max(wide, 1.0);
    let groove = (0.04 + 0.14 * (1.0 - amount))
        * (v * groove_f + h2 * 6.0).sin()
        * (0.5 + 0.5 * value_noise([u / max(wide, 1.0) * 2.0, h3 * 9.0]))
        * (1.0 - a);
    (body + ridge + groove) * ends + (start_heap + end_heap) * (1.0 - a * a)
}

/// The softened coverage (0 to 1) of a rounded rectangle of half length `end_len` and half width
/// `half_w`, whose half width wobbles by `ragged` along `u`; `round_k` rounds its corners, `soft`
/// is the width of the soft edge. Use `soft > 0`: with 0 the result is a NaN exactly on the outline.
/// WGSL leaves its `smoothstep` indeterminate there, also for a subnormal `soft` that a GPU takes as 0.
#[must_use]
#[expect(clippy::too_many_arguments, reason = "the parameters of the WGSL function")]
pub fn cv_stroke_outline(
    u: f32,
    v: f32,
    half_w: f32,
    end_len: f32,
    soft: f32,
    round_k: f32,
    ragged: f32,
    h: f32,
) -> f32 {
    let hw = max(half_w, 1e-3) * (1.0 + ragged * (2.0 * value_noise([u / (max(half_w, 1e-3) * 1.4), h * 41.0]) - 1.0));
    let r = min(hw * round_k, max(end_len, 0.0));
    let q = [u.abs() - (end_len - r), v.abs() - (hw - r)];
    let sd = length([max(q[0], 0.0), max(q[1], 0.0)]) + min(max(q[0], q[1]), 0.0) - r;
    1.0 - smoothstep(-soft, 0.0, sd)
}
