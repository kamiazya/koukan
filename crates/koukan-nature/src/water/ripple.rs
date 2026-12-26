//! Speed of small waves and ripples on water.
//!
//! Surface waves are restored by gravity and surface tension together (capillary-gravity waves). From the
//! deep-water dispersion relation ω² = g k + (σ/ρ) k³ (k = 2π/λ) follow the speed of crests (phase speed ω/k) and
//! of wave groups (group speed dω/dk). The slowest phase speed is about 23 cm/s at a wavelength of about 1.7 cm
//! (a well-known value for the water–air interface). The leading edge of a ring spreads at the group speed.
//!
//! Coordinate systems differ only in how many metres one unit is ([`Ripples::unit`]), so rings have the same
//! physical size and speed in all of them.
//!
//! Sources: Lamb, "Hydrodynamics", §267 (dispersion of waves with surface tension); Lighthill, "Waves in Fluids",
//! 3.3. Water properties are for 20 °C.
use koukan_util::units::Meters;
use std::f32::consts::TAU;

/// Gravitational acceleration (m/s²), surface tension of water (N/m), and density of water (kg/m³).
pub const GRAVITY: f32 = 9.81;
pub const SURFACE_TENSION: f32 = 0.0728;
pub const DENSITY: f32 = 1000.0;

/// Wavelength of a ring at scale 1 (m): the visible spacing of ripples, 2 to 4 cm, from a fingertip, a fish or an
/// insect touching the surface. Smaller sources use smaller scales, for example 0.45 to 0.8 for rain (1.4 to 2.4
/// cm) and 0.3 for splashes (about 0.9 cm).
pub const RING_WAVELENGTH: f32 = 0.03;
/// Distance a ring at scale 1 travels before it can no longer be seen (m). A ring gets lower as its energy
/// spreads around a growing circle, and viscosity damps short waves quickly, so a ring from a fingertip is
/// visible for about 15 to 20 cm.
pub const RING_REACH: f32 = 0.17;
/// Initial radius of a ring at scale 1 (m), about the size of a fingertip, a fish's mouth or a raindrop.
pub const RING_START: f32 = 0.004;

/// Angular frequency (rad/s) of waves of length `wavelength` (m).
#[must_use]
pub fn omega(wavelength: f32) -> f32 {
    let k = TAU / wavelength.max(1e-4);
    (GRAVITY * k + SURFACE_TENSION / DENSITY * k * k * k).sqrt()
}

/// Speed of the crests (m/s) of waves of length `wavelength` (m).
#[must_use]
pub fn phase_speed(wavelength: f32) -> f32 {
    let k = TAU / wavelength.max(1e-4);
    omega(wavelength) / k
}

/// Group speed (m/s) of waves of length `wavelength` (m), at which the leading edge of a ring spreads: dω/dk =
/// (g + 3 (σ/ρ) k²) / (2 ω).
#[must_use]
pub fn group_speed(wavelength: f32) -> f32 {
    let k = TAU / wavelength.max(1e-4);
    (GRAVITY + 3.0 * SURFACE_TENSION / DENSITY * k * k) / (2.0 * omega(wavelength))
}

/// Ripple sizes in a coordinate system where one unit is [`Ripples::unit`] metres.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Ripples {
    pub unit: f32,
}

impl Ripples {
    /// Coordinates in which one unit is `unit` metres.
    #[must_use]
    pub const fn new(unit: f32) -> Self {
        Self { unit }
    }

    /// Wavelength (m) of a ring at size factor `scale`.
    #[must_use]
    pub fn wavelength(scale: f32) -> f32 {
        RING_WAVELENGTH * scale.max(0.05)
    }

    /// Speed at which a ring at size factor `scale` spreads (coordinate units / s).
    #[must_use]
    pub fn grow(&self, scale: f32) -> f32 {
        group_speed(Self::wavelength(scale)) / self.unit.max(1e-4)
    }

    /// Lifetime (s) of a ring at size factor `scale`: the time it takes to spread until it can no longer be seen.
    #[must_use]
    pub fn life(scale: f32) -> f32 {
        RING_REACH * scale.max(0.05) / group_speed(Self::wavelength(scale))
    }

    /// Initial radius of a ring at size factor `scale` (coordinate units).
    #[must_use]
    pub fn start(&self, scale: f32) -> f32 {
        RING_START * scale.max(0.05) / self.unit.max(1e-4)
    }

    /// Converts a length to coordinate units.
    #[must_use]
    pub fn units(&self, meters: Meters) -> f32 {
        meters.0 / self.unit.max(1e-4)
    }
}
