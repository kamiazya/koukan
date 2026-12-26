//! Wind waves on lakes and the sea.
//!
//! Wave size and length follow from the wind speed and the fetch, the distance the wind blows over the water
//! (steady wind, waves limited by fetch). The deep-water formulas summarise the JONSWAP observations (Hasselmann
//! et al. 1973; US Army Corps of Engineers, Shore Protection Manual 1984 and Coastal Engineering Manual II-2):
//!
//! - Peak frequency `f_p = 3.5 (g / U) X^−0.33` and significant wave height `H_s = 0.0016 X^0.5 U² / g`, where X
//!   = g F / U² is the dimensionless fetch. For long fetch they are capped at the fully developed sea
//!   (Pierson–Moskowitz: `f_p = 0.14 g / U`, `H_s = 0.243 U² / g`).
//! - Wave energy is spread with the Pierson–Moskowitz shape `S(f) ∝ f^−5 exp(−1.25 (f_p / f)^4)` over
//!   [`COMPONENTS`] waves around the peak, with directions up to about ±46° from downwind (wind seas are
//!   short-crested). Phase speed is the deep-water c = g / ω. Water 4 m deep still counts as deep for 8 m waves,
//!   since kh exceeds 3.
//! - The mean square slope also covers waves too fine to draw: σ² = 0.003 + 0.00512 U10, measured at sea by Cox
//!   and Munk (1954). Before the wind near the surface raises fine waves, only [`CALM_SLOPE_VARIANCE`] (nearly a
//!   mirror) and the drawn waves remain.
//!
//! A renderer can sum the waves long enough to resolve at each pixel and treat the rest of the slope variance as
//! blur of the reflection.

use crate::wind as gust;
use koukan_util::units::Seconds;

use crate::math::smoothstep;
use koukan_util::units::{Meters, MetersPerSecond};

/// Number of waves to draw.
pub const COMPONENTS: usize = 6;
/// Gravitational acceleration (m/s²).
const G: f32 = 9.81;
/// Frequency of each wave relative to the peak, and its direction from downwind (rad, to both sides).
const FREQUENCIES: [f32; COMPONENTS] = [0.85, 1.0, 1.25, 1.6, 2.1, 2.8];
const ANGLES: [f32; COMPONENTS] = [-0.15, 0.25, -0.45, 0.6, -0.8, 0.4];
/// Phase offset of each wave (rad).
const PHASES: [f32; COMPONENTS] = [0.0, 2.1, 4.4, 1.3, 5.2, 3.7];
/// Slope variance of calm water, nearly a mirror (an rms slope of about 0.08°). The value 0.003 of Cox and Munk
/// at zero wind includes leftover swell at sea and is far too rough for calm inland water.
pub const CALM_SLOPE_VARIANCE: f32 = 0.000_002;
/// Slope variance along the line of sight added by the fine waves of a gust patch (cat's paw, `water::paws`) and
/// by the rings of steady rain: roughly the Cox and Munk values for winds of 3 to 5 m/s.
pub const GUST_SLOPE_VARIANCE: f32 = 0.01;
pub const RAIN_SLOPE_VARIANCE: f32 = 0.02;
/// Wind at 10 m (m/s) at which gravity waves appear, and at which they follow the fetch formulas in full. Waves
/// start at about 1 m/s just above the surface (Kahma and Donelan 1988).
const WAVE_ONSET: f32 = 1.0;
const WAVE_FULL: f32 = 2.5;
/// Height above the surface at which the wind that raises fine waves is taken (m).
const RUFFLE_HEIGHT: Meters = Meters(0.5);

/// One wave: length (m), direction from downwind (rad), slope amplitude (a k, rad), phase speed (m/s) and phase
/// offset (rad).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Wave {
    pub length: Meters,
    pub angle: f32,
    pub slope: f32,
    pub speed: MetersPerSecond,
    pub phase: f32,
}

impl Wave {
    /// Wavenumber (rad/m).
    #[must_use]
    pub fn number(&self) -> f32 {
        std::f32::consts::TAU / self.length.0
    }

    /// Phase at time `seconds` (rad, wrapped to 0 to 2π to keep precision on the GPU). The time is first reduced
    /// to one period, because a large time × angular frequency exceeds `f32` precision.
    #[must_use]
    pub fn phase_at(&self, seconds: Seconds) -> f32 {
        let seconds = seconds.0;
        let omega = self.number() * self.speed.0;
        let within = seconds.rem_euclid(std::f32::consts::TAU / omega);
        (omega * within + self.phase).rem_euclid(std::f32::consts::TAU)
    }
}

/// Wind waves: peak wavelength (m), significant wave height (m), the waves to draw, and the slope variance
/// including waves too fine to draw.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Sea {
    pub peak: Meters,
    pub height: Meters,
    pub waves: [Wave; COMPONENTS],
    pub slope_variance: f32,
}

/// Wind waves raised by the wind `u10` (m/s at 10 m) blowing over the distance `fetch` (m).
#[must_use]
pub fn fetch_limited(u10: MetersPerSecond, fetch: Meters) -> Sea {
    let u10 = u10.0;
    let fetch = fetch.0;
    let u = u10.max(0.5);
    let x = G * fetch.max(1.0) / (u * u);
    let fp = (3.5 * G / u * x.powf(-0.33)).max(0.14 * G / u);
    let height = (0.0016 * x.sqrt()).min(0.243) * u * u / G * smoothstep(WAVE_ONSET, WAVE_FULL, u10);
    let spectrum = FREQUENCIES.map(|r| r.powi(-5) * (-1.25 * r.powi(-4)).exp());
    // Weight by the frequency band of each wave around the peak, and share out the height variance (H_s / 4)².
    let widths: [f32; COMPONENTS] = std::array::from_fn(|i| {
        let lo = if i == 0 {
            FREQUENCIES[0] * 0.9
        } else {
            f32::midpoint(FREQUENCIES[i - 1], FREQUENCIES[i])
        };
        let hi = if i + 1 == COMPONENTS {
            FREQUENCIES[i] * 1.15
        } else {
            f32::midpoint(FREQUENCIES[i], FREQUENCIES[i + 1])
        };
        hi - lo
    });
    let total: f32 = spectrum.iter().zip(widths).map(|(s, w)| s * w).sum();
    let m0 = (height / 4.0).powi(2);
    let waves = std::array::from_fn(|i| {
        let f = fp * FREQUENCIES[i];
        let omega = std::f32::consts::TAU * f;
        let k = omega * omega / G;
        let amplitude = (2.0 * m0 * spectrum[i] * widths[i] / total).sqrt();
        Wave {
            length: Meters(std::f32::consts::TAU / k),
            angle: ANGLES[i],
            slope: amplitude * k,
            speed: MetersPerSecond(G / omega),
            phase: PHASES[i],
        }
    });
    // Slope variance of the drawn waves; in weak wind, before fine waves rise, it can exceed the Cox and Munk
    // value.
    let resolved: f32 = waves.iter().map(|w: &Wave| w.slope * w.slope / 2.0).sum();
    Sea {
        peak: Meters(G / (std::f32::consts::TAU * fp * fp)),
        height: Meters(height),
        waves,
        slope_variance: CALM_SLOPE_VARIANCE
            + capillary_variance(
                MetersPerSecond(u10),
                gust::mean_at(MetersPerSecond(u10), RUFFLE_HEIGHT, 0.0),
                Meters(fetch),
            )
            .max(resolved),
    }
}

/// Fraction of the open-sea slope variance of fine waves that is present at the given `fetch` (m). Between 1 m in
/// a wind tunnel and 10 km at sea, a ten-thousandfold range, the mean square slope changes only about twofold
/// (Schooley 1961), because fine waves mature over short distances. Interpolates over the logarithm of the fetch,
/// from 0.5 to 1.
#[must_use]
pub fn fetch_share(fetch: Meters) -> f32 {
    let fetch = fetch.0;
    0.5 * 2.0_f32.powf((fetch.max(1.0).log10() / 4.0).min(1.0))
}

/// Slope variance of waves too fine to draw: σ² = 0.003 + 0.00512 U10 (Cox and Munk 1954) × [`fetch_share`].
/// `u10` is the wind at 10 m (m/s) after shelter losses and `fetch` the distance it blows over the water (m). The
/// result is 0 until `near`, the wind just above the surface (m/s), is strong enough to raise fine waves
/// (`wind::ruffle`).
#[must_use]
pub fn capillary_variance(u10: MetersPerSecond, near: MetersPerSecond, fetch: Meters) -> f32 {
    let u10 = u10.0;
    gust::ruffle(near) * fetch_share(fetch) * (0.003 + 0.005_12 * u10.max(0.0))
}
