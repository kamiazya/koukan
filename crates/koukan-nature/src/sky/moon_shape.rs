//! Shape of the moon by phase: the illuminated fraction, and the lit span within the disc.

use std::f64::consts::PI;

/// Illuminated fraction for the phase fraction `age`.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "the value fits the narrower type")]
pub fn illumination(age: f32) -> f32 {
    ((1.0 - (2.0 * PI * f64::from(age)).cos()) / 2.0) as f32
}

/// Left and right ends of the lit part in the row at the height `z` (−1 to 1) of a disc of radius 1. The
/// waxing moon is lit on the right, as seen from the northern hemisphere.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "the value fits the narrower type")]
pub fn lit(age: f32, z: f32) -> (f32, f32) {
    let w = ((1.0 - z * z).max(0.0)).sqrt();
    let a = age - age.floor();
    let edge = w * ((2.0 * PI * f64::from(a)).cos() as f32);
    if a <= 0.5 { (edge, w) } else { (-w, -edge) }
}
