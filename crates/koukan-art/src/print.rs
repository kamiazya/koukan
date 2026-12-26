//! Tone steps (posterization): a lightness gathered into flat steps with soft borders. WGSL:
//! [`crate::wgsl::Shader::Print`].

use crate::builtin::{fract, smoothstep};

/// The lightness `l` (0 to 1) gathered into `steps` flat tones; the border between two tones is
/// softened over `2 soft` (in units of one step).
///
/// `print_steps(0, n, soft) = 0` and `print_steps(1, n, soft) = 1`. With `soft = 0` the result is
/// a NaN where `fract(l steps) = 1/2` (`smoothstep` divides by `2 soft`), and WGSL leaves the
/// built-in `smoothstep` indeterminate there: use `soft > 0`.
#[must_use]
pub fn print_steps(l: f32, steps: f32, soft: f32) -> f32 {
    let s = l * steps;
    let k = smoothstep(0.5 - soft, 0.5 + soft, fract(s));
    (s.floor() + k) / steps
}
