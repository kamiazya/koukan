//! Shape of ripple rings on water, for refraction. Each ring is a wave confined to the neighbourhood of its
//! radius (a Gaussian envelope × a cosine). [`slope`] is the reference; a shader can evaluate the same formula
//! from the ring values ([`Wave`]) and the shape constants ([`WIDTH`], [`WAVELENGTH`]).

/// Half-width of a ring, at which the envelope falls to 1/e, and wavelength, both in surface coordinates.
pub const WIDTH: f32 = 0.05;
pub const WAVELENGTH: f32 = 0.06;
/// Wave height of a ring at brightness 1. Chosen for appearance: the refraction offset is depth × slope, so the
/// slope matters.
pub const HEIGHT: f32 = 0.01;

/// Wave of one ring: centre x and z, current radius, and height.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Wave {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub height: f32,
}

/// Slope of the surface at (`x`, `z`), the derivatives of height along x and z, summed over the rings.
#[must_use]
pub fn slope(waves: &[Wave], x: f32, z: f32) -> [f32; 2] {
    let tau = std::f32::consts::TAU;
    waves.iter().filter(|w| w.height > 0.0).fold([0.0, 0.0], |[gx, gz], w| {
        let (dx, dz) = (x - w.x, z - w.z);
        let dist = dx.hypot(dz).max(1e-4);
        let u = (dist - w.radius) / WIDTH;
        let envelope = (-u * u).exp();
        let phase = tau * (dist - w.radius) / WAVELENGTH;
        // Derivative of h = height × envelope × cos(phase) with respect to the distance from the centre.
        let along = w.height * envelope * (-phase.sin() * tau / WAVELENGTH - 2.0 * u / WIDTH * phase.cos());
        [gx + along * dx / dist, gz + along * dz / dist]
    })
}
