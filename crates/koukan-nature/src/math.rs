//! Small numeric helpers shared by the fields.

/// Smooth step from 0 to 1 (3t² − 2t³, with `t` clamped to 0 to 1).
pub fn smooth(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Goes smoothly from 0 to 1 as `x` goes from `from` to `to` (as `smoothstep` in GLSL and WGSL).
/// Works on `f32` and on unit types such as degrees; all three arguments have the same unit, and
/// their ratio is a plain number. The result is NaN when `from`, `to` and `x` are all equal.
pub fn smoothstep<T>(from: T, to: T, x: T) -> f32
where
    T: Copy + std::ops::Sub<Output = T> + std::ops::Div<Output = f32>,
{
    smooth((x - from) / (to - from))
}

#[cfg(feature = "sky")]
pub use koukan_util::rng::unit_of;

/// Converts a small integer `n` (−32768 to 32767) to `f32` exactly; values outside the range become
/// the nearest end.
#[cfg(feature = "sky")]
pub fn small(n: i32) -> f32 {
    f32::from(i16::try_from(n).unwrap_or(if n < 0 { i16::MIN } else { i16::MAX }))
}

/// Converts a count `n` (up to 65535) to `f32` exactly; larger counts become 65535.
#[cfg(feature = "sky")]
pub fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

/// Wraps the angle `a` (radians) to at least −π and below π, up to rounding.
#[cfg(feature = "sky")]
pub fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}
