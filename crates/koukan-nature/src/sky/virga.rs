//! Virga: raindrops falling from a cloud evaporate in the dry air below it, and the smallest disappear
//! first, before they reach the ground. A distant curtain of rain (`rain_shaft` in `shaders/sky/rain.wgsl`)
//! is thinned by [`Shaft::left`], the optical depth that remains at each height.
//!
//! - Cloud base: the Espy height, as for cumulus (`clouds::convection`: difference between temperature and
//!   dew point × 125 m, within limits).
//! - Air below the cloud: saturated at the base (relative humidity 1), with the relative humidity from
//!   temperature and dew point at the ground (Magnus formula), and linear in height between (in a
//!   well-mixed layer the dew point difference is nearly proportional to the depth below the base).
//!   Temperature follows the dry adiabatic lapse rate of 9.8 K/km.
//! - Evaporation of one drop: Rogers and Yau (1989), `r dr/dt = f (S − 1) / (F_k + F_d)`, with the
//!   resistances to heat conduction `F_k` and vapour diffusion `F_d`, and the ventilation factor f for a
//!   falling drop (Pruppacher and Klett: `0.78 + 0.308 Sc^(1/3) Re^(1/2)`). Fall speeds are those of
//!   [`drop_speed`]. A 0.2 mm drop falls about 130 m in air of 20 °C and 90% humidity before it is gone.
//! - Drop sizes: the exponential Marshall–Palmer distribution (median volume diameter D0,
//!   `rainbow::drop_size`) from 0.1 mm up. Finer drops are cloud droplets rather than rain, and the
//!   exponential form would give too many of them. Light is blocked in proportion to the cross-section
//!   (D²).
//! - Left out: drops that collide or break up, and wind. Drops fall as fast as in the air at the ground. In the
//!   thinner air below a high cloud they are faster (about 7% at 1.9 km and 11% at 3 km), so a little more rain
//!   is left than given here.

use crate::sky::clouds;
use koukan_util::units::{Celsius, Degrees, Share};

/// A curtain of rain below a cloud: height of the cloud base (m), and the share of the optical depth at the
/// base that remains at the ground and at half the base height, in that order. Read it as a polyline
/// through the ground, the half height and the base (where it is 1), as `virga_left` in
/// `shaders/sky/rain.wgsl` does.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Shaft {
    pub base: f32,
    pub left: [f32; 2],
}

/// Cloud base when temperature and dew point are unknown (m). It is not known then whether the air is dry,
/// so the rain reaches the ground undiminished.
pub const UNKNOWN_BASE: f32 = 1200.0;

impl Shaft {
    /// A curtain of rain that reaches the ground undiminished (for unknown temperature or dew point).
    #[must_use]
    pub fn reaching(base: f32) -> Self {
        Self { base, left: [1.0; 2] }
    }
}

/// Relative humidity (0 to 1) from the temperature `air` and dew point `dew` at the ground (Magnus formula
/// with the coefficients of Alduchov and Eskridge 1996).
#[must_use]
pub fn relative_humidity(air: Celsius, dew: Celsius) -> Share {
    Share::new(vapor_pressure(dew.0) / vapor_pressure(air.0))
}

/// Saturation vapour pressure (Pa) at the temperature `c` (°C).
fn vapor_pressure(c: f32) -> f32 {
    MAGNUS.0 * (MAGNUS.1 * c / (c + MAGNUS.2)).exp()
}

const MAGNUS: (f32, f32, f32) = (610.94, 17.625, 243.04);

/// Fall speed (m/s) of a drop of diameter `d` (mm) in air at the ground: Atlas et al. (1973) for raindrops, Beard (1976)
/// for drops finer than 0.53 mm, where the two meet, and Stokes for drops finer than 0.02 mm. A `d` that is negative or not a number counts as 0.
///
/// From 0.5 to 5 mm it is within 2.5% of the measurements of Gunn and Kinzer (1949). Finer drops, down to 0.01 mm, are
/// compared with the drag of a sphere, which carries their weight within 6% at this speed. Drops above 5 mm are not compared.
#[must_use]
pub fn drop_speed(d: f32) -> f32 {
    let d = d.max(0.0);
    if d < BEARD_FROM {
        let r = d * 0.5e-3;
        return 2.0 / 9.0 * WATER_DENSITY * GRAVITY * r * r / AIR_VISCOSITY;
    }
    if d < BEARD_TO {
        let size = d * 1e-3;
        // Davies number (drag coefficient × Reynolds number²), which the weight of the drop gives without its speed
        let air_density = AIR_VISCOSITY / AIR_KINEMATIC;
        let davies = 4.0 / 3.0 * GRAVITY * (WATER_DENSITY - air_density) * air_density * size.powi(3)
            / (AIR_VISCOSITY * AIR_VISCOSITY);
        let x = davies.ln();
        let reynolds = BEARD.iter().rev().fold(0.0, |sum, c| sum * x + c).exp();
        return reynolds * AIR_KINEMATIC / size;
    }
    FALL.0 - FALL.1 * (-FALL.2 * d).exp()
}

const FALL: (f32, f32, f32) = (9.65, 10.3, 0.6);
/// Beard (1976), Table 1, for drops of 0.019 to 1.07 mm: the logarithm of the Reynolds number as a polynomial of that of
/// the Davies number.
const BEARD: [f32; 7] = [
    -3.18657,
    0.992_696,
    -0.001_531_93,
    -0.000_987_059,
    -0.000_578_878,
    0.000_085_517_6,
    -0.000_003_278_15,
];
/// Range of diameters (mm) in which [`BEARD`] is used.
const BEARD_FROM: f32 = 0.02;
const BEARD_TO: f32 = 0.53;
const WATER_DENSITY: f32 = 1000.0;
const GRAVITY: f32 = 9.81;
const AIR_VISCOSITY: f32 = 1.8e-5;
const AIR_KINEMATIC: f32 = 1.5e-5;
/// Latent heat of vaporisation of water (J/kg), gas constant of water vapour (J/kg/K), thermal conductivity
/// of air (W/m/K) and diffusivity of water vapour at 0 °C (m²/s).
const LATENT: f32 = 2.5e6;
const VAPOR_R: f32 = 461.5;
const CONDUCTIVITY: f32 = 0.024;
const DIFFUSIVITY: f32 = 2.21e-5;
/// Cube root of the Schmidt number of water vapour (Sc ≈ 0.63).
const SCHMIDT_CBRT: f32 = 0.857;
/// Dry adiabatic lapse rate (K/m).
const LAPSE: f32 = 0.0098;

/// Sum of the heat and vapour resistances `F_k + F_d` (s/m²) at the temperature `t` (K) (Rogers and Yau,
/// chapter 7).
fn resistance(t: f32) -> f32 {
    let fk = (LATENT / (VAPOR_R * t) - 1.0) * LATENT * WATER_DENSITY / (CONDUCTIVITY * t);
    let diffusion = DIFFUSIVITY * (t / 273.15).powf(1.94);
    let fd = WATER_DENSITY * VAPOR_R * t / (diffusion * vapor_pressure(t - 273.15));
    fk + fd
}

/// Ventilation factor of a drop of diameter `d` (mm) falling at the speed `v` (m/s).
fn ventilation(d: f32, v: f32) -> f32 {
    let x = SCHMIDT_CBRT * (v * d * 1e-3 / AIR_KINEMATIC).sqrt();
    if x < 1.4 { 1.0 + 0.108 * x * x } else { 0.78 + 0.308 * x }
}

/// Smallest raindrop diameter (mm), the limit between drizzle and cloud droplets.
const RAIN_SMALLEST: f32 = 0.1;
/// Number of drop size bins, and number of steps for each drop from the cloud base to the ground.
const BINS: usize = 32;
const STEPS: usize = 240;

/// Diameters (mm, 0 if evaporated) at the ground and at half the base height of a drop that leaves the
/// cloud base `base` (m) with the diameter `d0` (mm). Below the cloud, humidity falls linearly from
/// saturation at the base to `humidity` at the ground, and temperature follows the dry adiabat from `air`
/// (°C) at the ground.
fn fallen(d0: f32, base: f32, air: f32, humidity: Share) -> [f32; 2] {
    let mut out = [0.0; 2];
    let mut r2 = (d0 * 0.5e-3).powi(2);
    let ds = base / to_f32(STEPS);
    for k in 0..STEPS {
        let h = base - (to_f32(k) + 0.5) * ds;
        let deficit = humidity.rest().get() * (1.0 - h / base);
        let t = air + 273.15 - LAPSE * h;
        let d = r2.max(0.0).sqrt() * 2e3;
        let v = drop_speed(d);
        // r dr/dt = f (S − 1) / F → d(r²)/ds = 2 f (S − 1) / (F v)
        r2 -= 2.0 * ventilation(d, v) * deficit / (resistance(t) * v) * ds;
        if r2 <= 0.0 {
            return out;
        }
        let done = k + 1;
        for (j, mark) in [STEPS, STEPS / 2].into_iter().enumerate() {
            if done == mark {
                out[j] = r2.sqrt() * 2e3;
            }
        }
    }
    out
}

/// The curtain of rain with the median volume diameter `d0` (mm) that falls from the cloud base through air
/// with the temperature `air` and dew point `dew` at the ground (°C). The base is that of cumulus
/// (`clouds::convection`). It adds up 32 drop sizes. With many more, the shares would differ by up to about 0.06.
#[must_use]
pub fn shaft(d0: f32, air: Option<Celsius>, dew: Option<Celsius>) -> Shaft {
    let Some((air, dew)) = air.zip(dew).filter(|(a, d)| a.is_finite() && d.is_finite()) else {
        return Shaft::reaching(UNKNOWN_BASE);
    };
    let base = clouds::convection(1.0, Degrees(0.0), Some(air), Some(dew)).base;
    let humidity = relative_humidity(air, dew);
    let d0 = if d0.is_finite() { d0.clamp(0.1, 4.0) } else { 1.0 };
    // Marshall–Palmer: N(D) ∝ exp(−Λ D), Λ = 3.67 / D0, weighted by the cross-section D²
    let lambda = 3.67 / d0;
    let step = (8.0 * d0 - RAIN_SMALLEST) / to_f32(BINS);
    let mut start = 0.0;
    let mut left = [0.0; 2];
    for i in 0..BINS {
        let d = RAIN_SMALLEST + (to_f32(i) + 0.5) * step;
        let n = (-lambda * d).exp();
        start += n * d * d;
        for (j, now) in fallen(d, base, air.0, humidity).into_iter().enumerate() {
            left[j] += n * now * now;
        }
    }
    Shaft {
        base,
        left: left.map(|l| (l / start.max(1e-12)).clamp(0.0, 1.0)),
    }
}

/// The curtain of rain for the drop diameter `rainbow_drop_mm`. If that is 0 or less (no rainbow), the drop
/// size is derived from the rain intensity `rainfall`.
#[must_use]
pub fn of(rainbow_drop_mm: f32, rainfall: Share, air_temp: Option<Celsius>, dew_point: Option<Celsius>) -> Shaft {
    let d0 = if rainbow_drop_mm > 0.0 {
        rainbow_drop_mm
    } else {
        let mm = (11.0_f32.powf(rainfall.get()) - 1.0).max(0.05);
        crate::sky::rainbow::drop_size(mm)
    };
    shaft(d0, air_temp, dew_point)
}

fn to_f32(n: usize) -> f32 {
    u16::try_from(n).map_or(f32::MAX, f32::from)
}
