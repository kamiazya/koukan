//! Instantaneous wind speed: turbulence around the mean (Eurocode spectrum), built from a seeded sum of waves.

use crate::wind::looping;
use crate::wind::profile::{CARRY, LOWEST, ROUGHNESS, intensity, mean_at};
use koukan_util::units::{Meters, MetersPerSecond, Seconds};

/// Generator of instantaneous wind.
///
/// - Reported wind speeds are **10-minute means** at 10 m above the ground (the convention of weather services;
///   Open-Meteo's `wind_speed_10m` is also a mean). The actual wind varies widely around the mean, more so near
///   the ground: turbulence intensity (standard deviation ÷ mean) is I(z) = 1 / ln(z / z0) (Eurocode EN 1991-1-4,
///   4.4; 0.19 at 10 m, and 0.27 at 2 m and everywhere below).
/// - The energy is spread over frequency with the spectrum in annex B of the same Eurocode, f·S(f)/σ² = 6.8 fL/U
///   / (1 + 10.2 fL/U)^(5/3), where the turbulence length scale is L(z) = 300 (z/200)^α with α = 0.67 + 0.05 ln
///   z0. In a light breeze near the ground, swells of 1 to 2 minutes dominate, so the wind rises and nearly dies
///   down.
/// - The variation is a sum of waves with logarithmically spaced periods. The spectrum sets their amplitudes, and
///   the seed sets their phases and small shifts of their periods, so the same seed and time give the same wind.
///   Changes of direction come from the lateral component (0.75 times the longitudinal one). Gusts travel
///   downwind, so points farther downwind respond later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gusts {
    seed: u64,
}

/// Wind at one place and time: speed (m/s), and deviation from the mean direction (rad, positive
/// counter-clockwise).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Instant {
    pub speed: MetersPerSecond,
    pub turn: f32,
}

/// Number of waves, and the longest and shortest periods (s).
const WAVES: u16 = 24;
const LONGEST: f32 = 600.0;
const SHORTEST: f32 = 0.7;
/// Lowest height at which the turbulence length scale is evaluated: the Eurocode minimum height, 2 m for terrain
/// category II (roughness 0.05 m). Lower points use the value at this height.
const SCALE_LOWEST: Meters = LOWEST;
/// Ratio of lateral to longitudinal variation (measured near the ground: σv ≈ 0.75 σu).
const CROSS: f32 = 0.75;
/// Constants of the spectrum (Eurocode annex B), and the reference length scale (m) and its height.
const SPECTRUM_A: f32 = 6.8;
const SPECTRUM_B: f32 = 10.2;
const SCALE_REF: f32 = 300.0;
const SCALE_HEIGHT: Meters = Meters(200.0);
/// Lowest wind speed used for time scales (m/s), so that they stay finite in calm air.
const SLOWEST: f32 = 0.5;

impl Gusts {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Wind at time `seconds` at a point of height `height` where the mean speed is `mean` (see [`mean_at`]).
    /// `downwind` is the position along the wind (m); gusts arrive later at larger values. A mean of 0 or less
    /// gives no wind.
    #[must_use]
    pub fn at(self, mean: MetersPerSecond, height: Meters, seconds: Seconds, downwind: Meters) -> Instant {
        let seconds = seconds.0;
        let mean = mean.0;
        if mean <= 0.0 {
            return Instant {
                speed: MetersPerSecond::ZERO,
                turn: 0.0,
            };
        }
        let t = seconds - downwind.0 / (mean * CARRY).max(SLOWEST);
        let i = intensity(height);
        let along = self.unit(MetersPerSecond(mean), height, Seconds(t), 0);
        let across = self.unit(MetersPerSecond(mean), height, Seconds(t), 1);
        let u = (mean * (1.0 + i * along)).max(0.0);
        let v = mean * i * CROSS * across;
        Instant {
            speed: MetersPerSecond(u.hypot(v)),
            turn: v.atan2(u.max(f32::EPSILON)),
        }
    }

    /// Instantaneous wind speed at time `seconds` for a reported wind `u10` (m/s at 10 m), at height `height`
    /// with the fraction `shelter` lost to shelter. `downwind` is the position along the wind (m).
    #[must_use]
    pub fn speed(
        self,
        u10: MetersPerSecond,
        height: Meters,
        shelter: f32,
        seconds: Seconds,
        downwind: Meters,
    ) -> MetersPerSecond {
        self.at(mean_at(u10, height, shelter), height, seconds, downwind).speed
    }

    /// Variation with mean 0 and standard deviation 1 over long times. `part` selects the component: 0
    /// longitudinal, 1 lateral. `mean` and `height` set the spectrum.
    #[must_use]
    pub fn unit(self, mean: MetersPerSecond, height: Meters, seconds: Seconds, part: u64) -> f32 {
        self.unit_paced(mean, height, seconds, part, 1.0)
    }

    /// [`Self::unit`] sped up by the factor `pace`. The factor is applied before frequencies are rounded for
    /// looping, so motion still repeats with the period, apart from the rounding of `f32` ([`looping`]).
    #[must_use]
    pub fn unit_paced(self, mean: MetersPerSecond, height: Meters, seconds: Seconds, part: u64, pace: f32) -> f32 {
        let seconds = seconds.0;
        let mean = mean.0;
        let scale = turbulence_scale(height) / mean.max(SLOWEST);
        let step = (LONGEST / SHORTEST).ln() / f32::from(WAVES - 1);
        let (mut out, mut weight) = (0.0_f32, 0.0_f32);
        for k in 0..WAVES {
            let key = self.seed
                ^ part.wrapping_mul(koukan_util::rng::GOLDEN)
                ^ u64::from(k).wrapping_mul(koukan_util::rng::MIX);
            let jitter = (koukan_util::rng::unit_of(key) - 0.5) * step;
            let f = ((1.0 / LONGEST).ln() + step * f32::from(k) + jitter).exp();
            let fl = f * scale;
            // Weight: f·S(f)/σ² × Δ(ln f). The spacing is even in ln f, so Δ(ln f) is the same for every wave.
            let w = SPECTRUM_A * fl / (1.0 + SPECTRUM_B * fl).powf(5.0 / 3.0);
            let omega = looping::rate(std::f32::consts::TAU * f * pace, std::f32::consts::TAU);
            let phase = std::f32::consts::TAU * koukan_util::rng::unit_of(key ^ 0x94d0_49bb_1331_11eb);
            out += w.sqrt() * (omega * seconds + phase).sin();
            weight += w;
        }
        // Normalise to standard deviation 1 (the variance of one wave is amplitude² ÷ 2).
        out * (2.0 / weight.max(f32::EPSILON)).sqrt()
    }
}

// Turbulence length scale at `height` (m; L(z) in the Eurocode).
fn turbulence_scale(height: Meters) -> f32 {
    let alpha = 0.67 + 0.05 * ROUGHNESS.0.ln();
    SCALE_REF * (height.max(SCALE_LOWEST) / SCALE_HEIGHT).powf(alpha)
}
