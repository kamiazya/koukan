//! Moon glitter on water. Of the many small facets of a rippled surface, only those tilted just right to reflect
//! the moon toward the viewer flash for a moment. Still water shows a single moon disc; the steeper the facets,
//! the wider the flashes spread around it (the spread follows the slope of the waves, not their height).
//!
//! Each glint flashes and fades at its own rate and appears at a new place on every flash. Places start just
//! outside the rim of the moon and spread outward with a Gaussian falloff, so they are densest near the moon.
//! Positions use the moon's radius as the unit of length. No glint is lit on the disc itself, which would make
//! its edge look jagged. With zero spread every glint has brightness 0. Given the disc of open water ([`Pool`]),
//! weaker stray glints are also scattered over the whole surface.
//!
//! The clock is a phase that the caller advances. The place of a flash comes from hashing the glint index and the
//! flash number (`SplitMix64`). The rate and offset of each glint come from [`koukan_util::rng::Rng`], or from the
//! caller through [`MoonGlitter::with_tempo`].

use koukan_util::rng::Rng;
use koukan_util::units::Share;
use std::f64::consts::PI as PI64;

/// Default number of glints around the moon.
pub const COUNT: usize = 14;

/// Stray glints over the whole surface: their number, and their brightness and flash rate relative to the glints
/// around the moon.
pub const STRAY: usize = 22;
pub const STRAY_BRIGHT: f32 = 0.4;
pub const STRAY_RATE: f32 = 0.7;
/// Default random seed.
pub const SEED: u64 = 7;

/// `ON` is the fraction of each cycle during which a glint is lit. `RATE_MIN` and `RATE_MAX` bound the rate of a
/// glint in cycles per unit of phase. With [`COUNT`] glints, `ON` = 0.2 keeps two or three lit at a time on
/// average.
pub const ON: f32 = 0.2;
pub const RATE_MIN: f32 = 0.8;
pub const RATE_MAX: f32 = 2.2;

/// Falloff of distant glints: brightness is multiplied by `exp(-FADE * d²)`, with `d` the distance beyond [`RIM`]
/// in units of the spread.
pub const FADE: f32 = 0.25;

/// Smallest distance of a glint from the centre of the moon, just outside the rim (moon radius = 1).
pub const RIM: f32 = 1.15;

/// Spread at full wind (`WINDY`) and at full ripple strength (`DISTURBED`), and the spread at which glints reach
/// full brightness (`FULL`), all in moon radii.
pub const WINDY: f32 = 1.8;
pub const DISTURBED: f32 = 1.8;
pub const FULL: f32 = 1.5;

const PRIME_A: u64 = koukan_util::rng::GOLDEN;
const PRIME_B: u64 = 0xC2B2_AE3D_27D4_EB4F;
const HALF_BITS: u32 = 32;
const LOW_MASK: u64 = 0xFFFF_FFFF;
const ONE_BELOW: f64 = 0.999_999;

/// The disc of open water: centre x and z relative to the centre of the moon, and radius (moon radius = 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
}

/// Position (x, z; moon radius = 1) and brightness (0 to 1) of a glint.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Glint {
    pub x: f32,
    pub z: f32,
    pub bright: f32,
}

/// Moon glitter: a set of glints and their timing.
#[derive(Clone, Debug)]
pub struct MoonGlitter {
    near: usize,
    pool: Option<Pool>,
    rate: Vec<f32>,
    offset: Vec<f32>,
    salt: u64,
    glints: Vec<Glint>,
}

/// Spread of the glitter from the surface roughness `stir` (wind) and the remaining strength `ripple` of ripples.
#[must_use]
pub fn spread_for(stir: Share, ripple: Share) -> f32 {
    WINDY * stir + DISTURBED * ripple
}

impl MoonGlitter {
    /// Creates `near` glints around the moon and, if `pool` is given, `stray` more over the surface. `None` if
    /// `near` is 0.
    #[must_use]
    pub fn new(near: usize, pool: Option<Pool>, stray: usize, seed: u64) -> Option<Self> {
        (near > 0).then(|| Self::build(near, pool, stray, seed))
    }

    /// Creates glints with the given `rate` and `offset` for each one. `salt` seeds the hash that places the
    /// flashes. Returns `None` if the counts do not fit: `near` must be positive, `offset` as long as `rate`, and
    /// `rate` at least `near` long with a pool or exactly `near` long without one.
    #[must_use]
    pub fn with_tempo(near: usize, pool: Option<Pool>, rate: Vec<f32>, offset: Vec<f32>, salt: u64) -> Option<Self> {
        let count = rate.len();
        let fits = near > 0 && offset.len() == count && if pool.is_some() { count >= near } else { count == near };
        fits.then(|| Self {
            near,
            pool,
            rate,
            offset,
            salt,
            glints: vec![Glint::default(); count],
        })
    }

    /// Default set: [`COUNT`] glints around the moon, plus [`STRAY`] over the surface if `pool` is given.
    #[must_use]
    pub fn standard(pool: Option<Pool>) -> Self {
        Self::build(COUNT, pool, STRAY, SEED)
    }

    fn build(near: usize, pool: Option<Pool>, stray: usize, seed: u64) -> Self {
        let count = near + if pool.is_some() { stray } else { 0 };
        let mut rng = Rng::new(seed);
        let rate = (0..count)
            .map(|_| RATE_MIN + (RATE_MAX - RATE_MIN) * rng.next_f32())
            .collect();
        let offset = (0..count).map(|_| rng.next_f32()).collect();
        Self {
            near,
            pool,
            rate,
            offset,
            salt: seed,
            glints: vec![Glint::default(); count],
        }
    }

    /// Shifts the centre of the pool relative to the moon by (`dx`, `dz`) moon radii, for example to keep the
    /// pool in place while the moon's reflection moves. Does nothing without a pool.
    pub fn shift_pool(&mut self, dx: f32, dz: f32) {
        if let Some(pool) = &mut self.pool {
            pool.x += dx;
            pool.z += dz;
        }
    }

    /// The glints: first those around the moon, then the strays.
    #[must_use]
    pub fn glints(&self) -> &[Glint] {
        &self.glints
    }

    /// Updates the glints for clock value `phase`. `spread` is the width of the Gaussian falloff in moon radii;
    /// see [`spread_for`]. A negative `spread` counts as 0.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a fraction in 0 to 1 and an angle fit f32"
    )]
    pub fn update(&mut self, phase: f64, spread: f32) {
        let spread = spread.max(0.0);
        let strength = (spread / FULL).min(1.0);
        for i in 0..self.glints.len() {
            let stray = i >= self.near;
            let speed = if stray { STRAY_RATE } else { 1.0 };
            // Multiply in f64, rate first, to keep the fractional part when the clock is large.
            let cycle = phase * f64::from(self.rate[i]) * f64::from(speed) + f64::from(self.offset[i]);
            let round = cycle.floor();
            let within = (cycle - round) as f32;
            // Place of this flash, hashed from the glint index and the flash number; fixed for the whole cycle.
            let bits = self.hash(i, round);
            let angle = (unit(bits) * 2.0 * PI64) as f32;
            // Lit only during a short time at the start of the cycle.
            let flash = if within < ON {
                (std::f32::consts::PI * within / ON).sin()
            } else {
                0.0
            };
            self.glints[i] = match self.pool {
                Some(pool) if stray => scatter(pool, angle, unit(bits >> HALF_BITS), flash, strength),
                _ => near(spread, angle, unit(bits >> HALF_BITS), flash, strength),
            };
        }
    }

    fn hash(&self, i: usize, round: f64) -> u64 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "wrapping 64-bit hash arithmetic; the f64 to i64 cast saturates and maps NaN to 0"
        )]
        let r = round as i64 as u64;
        mix(self
            .salt
            .wrapping_add((i as u64).wrapping_mul(PRIME_A))
            .wrapping_add(r.wrapping_mul(PRIME_B)))
    }
}

// A glint near the moon: outward from just beyond the rim with Gaussian spread `s`. Dimmer far out and on calm
// water.
#[expect(clippy::cast_possible_truncation, reason = "the value fits the narrower type")]
fn near(s: f32, angle: f32, v: f64, flash: f32, strength: f32) -> Glint {
    let out = s * ((-2.0 * (1.0 - v * ONE_BELOW).ln()).sqrt() as f32);
    let r = RIM + out;
    let far = if s > 0.0 { out / s } else { 0.0 };
    Glint {
        x: r * angle.cos(),
        z: r * angle.sin(),
        bright: flash * (-far * far * FADE).exp() * strength,
    }
}

// A stray glint: uniform over the pool, unlit where it would fall on the moon, and dimmer than those near the
// moon.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the square root of a random number in 0 to 1 fits f32"
)]
fn scatter(pool: Pool, angle: f32, v: f64, flash: f32, strength: f32) -> Glint {
    let dist = pool.radius * (v.sqrt() as f32);
    let x = pool.x + dist * angle.cos();
    let z = pool.z + dist * angle.sin();
    let on_moon = x * x + z * z < RIM * RIM;
    Glint {
        x,
        z,
        bright: if on_moon { 0.0 } else { flash * STRAY_BRIGHT * strength },
    }
}

// Mixes 64 bits thoroughly (SplitMix64).
use koukan_util::rng::mix64 as mix;

#[expect(
    clippy::cast_precision_loss,
    reason = "maps the low 32 bits to 0 (inclusive) to 1 (exclusive)"
)]
fn unit(h: u64) -> f64 {
    (h & LOW_MASK) as f64 / (1u64 << HALF_BITS) as f64
}
