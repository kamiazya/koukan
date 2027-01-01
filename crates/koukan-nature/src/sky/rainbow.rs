//! Whether a rainbow is visible. It needs sunlight at the observer, rain on the side opposite the sun, and
//! a sun lower than 42°. Weather reports do not say in which direction it is raining, so the local weather
//! decides: either it is raining with broken cloud (a sunshower or a break in showers), or the rain stopped
//! within `AFTER_MINUTES` and the sky has cleared. Past weather is read from the diary (`diary`), so no
//! state is kept. Where the arc appears follows from the direction of the sun and is up to the caller.
//!
//! Drop size comes from rain intensity through the median volume diameter of the Marshall–Palmer
//! distribution, D0 ≈ 0.89 R^0.21 mm (R in mm/h). Larger drops give narrow, vivid bows and smaller ones
//! give broad, pale bows (whitish in drizzle).

use crate::sky::diary::{Diary, Entry};
use crate::sky::report::SkyWeather;
use crate::sky::veil::SUNLIT_IN_RAIN;
use koukan_util::units::{Degrees, EpochMillis, Millis, Share};

/// How long a rainbow can last after the rain stops (minutes), while the curtain of rain moves away from
/// the observer.
pub const AFTER_MINUTES: f32 = 40.0;
/// Cloud cover above which the sun is taken as hidden after the rain has stopped. During rain the limit is
/// `veil::SUNLIT_IN_RAIN`, as for the discs of the sun and moon.
const SUNLIT_AFTER: f32 = 0.8;
/// Upper limits of solar elevation for the primary and secondary bow (degrees, equal to their radii). The
/// primary fades out slightly below its limit.
pub const PRIMARY_RADIUS: f32 = 42.0;
pub const SECONDARY_RADIUS: f32 = 51.0;
/// Hourly rain assumed when the amount is unknown (mm). Thunderstorms are heavier.
const RAIN_GUESS_MM: f32 = 2.4;
const THUNDER_GUESS_MM: f32 = 8.0;

/// How a rainbow appears: strength of the primary bow, and drop diameter (mm). The strength is 0 when there
/// is no rainbow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rainbow {
    pub strength: Share,
    pub drop_mm: f32,
}

/// Drop diameter (mm, median by volume, Marshall–Palmer) for a rain intensity `mm` (mm/h). Intensities
/// below 0.05 are treated as 0.05.
#[must_use]
pub fn drop_size(mm: f32) -> f32 {
    DROP_K * mm.max(0.05).powf(DROP_POWER)
}

/// Coefficient of the drop diameter D0 = [`DROP_K`] R^`DROP_POWER` (mm). The shader function `rain_shaft`
/// uses the same value to convert back to a rain intensity.
pub const DROP_K: f32 = 0.89;
/// Exponent of the rain intensity that goes with [`DROP_K`].
pub const DROP_POWER: f32 = 0.21;

fn raining(e: &Entry) -> bool {
    matches!(e.weather, SkyWeather::Rain | SkyWeather::Thunder)
}

fn cloud_of(e: &Entry) -> f32 {
    e.cloud.unwrap_or(match e.weather {
        SkyWeather::Clear => 0.1,
        SkyWeather::Cloudy => 0.8,
        _ => 0.9,
    })
}

fn rain_mm(e: &Entry) -> f32 {
    e.rain_mm
        .filter(|&m| m > 0.0)
        .unwrap_or(if e.weather == SkyWeather::Thunder {
            THUNDER_GUESS_MM
        } else {
            RAIN_GUESS_MM
        })
}

/// Whether a rainbow appears at the time `now` with the sun at `sun_elevation`. `diary` should include the
/// current weather (`Diary::with`). When there is none, the result is `Rainbow::default()`.
#[must_use]
pub fn at(diary: &Diary, now: EpochMillis, sun_elevation: Degrees) -> Rainbow {
    let r = seen(diary, now, sun_elevation);
    if r.strength > Share::NONE {
        r
    } else {
        Rainbow::default()
    }
}

fn seen(diary: &Diary, now: EpochMillis, sun_elevation: Degrees) -> Rainbow {
    let low_sun = crate::sky::math::smoothstep(Degrees(-0.5), Degrees(1.5), sun_elevation)
        * (1.0 - crate::sky::math::smoothstep(Degrees(PRIMARY_RADIUS - 2.0), Degrees(PRIMARY_RADIUS), sun_elevation));
    if low_sun <= 0.0 {
        return Rainbow::default();
    }
    let Some(e) = diary.at(now) else {
        return Rainbow::default();
    };
    // Raining now: a sunshower bow if the cloud is broken
    if raining(e) {
        let sunlit = 1.0 - crate::sky::math::smoothstep(SUNLIT_IN_RAIN - 0.1, SUNLIT_IN_RAIN, cloud_of(e));
        return Rainbow {
            strength: Share::new(low_sun * sunlit),
            drop_mm: drop_size(rain_mm(e)),
        };
    }
    // After the rain: the last rainy entry, and the entry that ended it (when the rain stopped)
    let entries = diary.entries();
    let Some(k) = entries.iter().rposition(|x| x.at_millis <= now && raining(x)) else {
        return Rainbow::default();
    };
    let Some(end) = entries.get(k + 1).filter(|x| x.at_millis <= now) else {
        return Rainbow::default();
    };
    let minutes = u16::try_from((now - end.at_millis) / Millis::MINUTE).map_or(f32::MAX, f32::from);
    let fading = 1.0 - crate::sky::math::smoothstep(0.0, AFTER_MINUTES, minutes);
    let sunlit = 1.0 - crate::sky::math::smoothstep(SUNLIT_AFTER - 0.15, SUNLIT_AFTER, cloud_of(e));
    Rainbow {
        strength: Share::new(low_sun * fading * sunlit),
        drop_mm: entries
            .get(k)
            .map_or(drop_size(RAIN_GUESS_MM), |r| drop_size(rain_mm(r))),
    }
}

/// Number of rows, first angle and step of the rainbow light table (degrees from the antisolar point, 30°
/// to 58°). The shader reads the table with the same numbers.
pub const GLOW_ROWS: usize = 113;
pub const GLOW_FROM: f32 = 30.0;
pub const GLOW_STEP: f32 = 0.25;

/// Wavelengths of red, green and blue (µm), and the refractive index of water at them (20 °C).
const WAVELENGTHS: [f32; 3] = [0.65, 0.55, 0.45];
const WATER_N: [f32; 3] = [1.3312, 1.3345, 1.3393];
/// Blur from the solar disc (degrees): a disc of radius 0.267° projected onto one direction.
const SUN_SPREAD: f32 = 0.13;
/// How the diameters of the drops are spread: the number of drops per step of the logarithm of the diameter is a normal
/// distribution with this deviation around `drop_mm`. About two drops in three are within 25% of it. It is a choice, not a
/// measured rain. It is added up in [`SIZES`] steps out to 2.5 deviations, by the area of the drops. Drops of one size
/// would draw dark and bright stripes beside the bow that rain seldom shows.
const SIZE_SPREAD: f64 = 0.25;
const SIZES: u16 = 21;
/// How far the blur reaches to each side, in steps of [`FINE`] (8 degrees).
const REACH: u16 = 160;
/// Number of rays entering a drop, and the fine bins (degrees) that collect the geometric-optics
/// brightness.
const RAYS: u16 = 20_000;
const FINE: f32 = 0.05;
const FINE_BINS: usize = 1800;

/// Light of the rainbow that sunlit rain with the drop diameter `drop_mm` scatters, by angle from the
/// antisolar point.
///
/// Each value (red, green, blue) is the radiance of the rain layer relative to a sunlit white surface
/// (E/π), divided by (1 − e^(−τ)), where τ is the optical depth of the rain. To use it, add "radiance of
/// sunlit white × value × opacity of the rain" to the background. The fourth component is 0.
/// - Drops are treated as large water spheres in geometric optics. The deviation of a ray is D = 2(i − r) +
///   k(π − 2r), and its strength is the Fresnel transmission T² times the internal reflection R^k
///   (unpolarised light, the mean of s and p). One reflection (k = 1) gives the primary bow and two (k = 2)
///   the secondary. External reflection (k = 0) is left out because it belongs to the general brightness of
///   the rain.
/// - Of the extinction efficiency of 2, half is diffraction (forwards) and half is geometric scattering:
///   the phase function is P = 0.5 × (ray weight / solid angle), and the radiance is E (1 − e^(−τ)) P.
/// - The result is blurred by the solar disc, and by the Airy function for the drop size: with that blur, the brightness of
///   rays near the edge of a bow becomes that of Airy's theory. Its width follows from the wavelength, the drop and the
///   refractive index alone. Smaller drops give broader, paler bows that shift inwards for the primary and outwards for the
///   secondary. The diameters are spread around `drop_mm`, by about 25%. `drop_mm` is the median by number. The median by
///   volume, which [`drop_size`] gives, is about 1.2 times that for this spread: passed here unchanged, it draws the bow of
///   slightly larger drops.
///
/// Against Mie theory for drops of 0.3 to 2 mm, spread in the same way, the brightest part of either bow is within 0.15°,
/// its light within 10%, and the dark side of the secondary bow is up to 15% too narrow. Light reflected from the outside of
/// the drops, which is left out, is part of that. With smaller drops the secondary bow is further off: its red lies about
/// 0.5° too far out for drops of 0.1 mm. Larger drops were not compared. They are flattened, and their bows differ from
/// these.
///
/// The drop diameter is clamped to 0.1 to 6 mm, and a value that is not finite is treated as 1 mm. The last
/// table is cached, because building one takes about 120,000 rays.
#[must_use]
pub fn glow_table(drop_mm: f32) -> [[f32; 4]; GLOW_ROWS] {
    use std::sync::Mutex;
    static LAST: Mutex<Option<(u32, [[f32; 4]; GLOW_ROWS])>> = Mutex::new(None);
    let drop = if drop_mm.is_finite() {
        drop_mm.clamp(0.1, 6.0)
    } else {
        1.0
    };
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((bits, rows)) = *last
        && bits == drop.to_bits()
    {
        return rows;
    }
    let rows = glow_rows(drop);
    *last = Some((drop.to_bits(), rows));
    rows
}

fn glow_rows(drop: f32) -> [[f32; 4]; GLOW_ROWS] {
    let mut rows = [[0.0; 4]; GLOW_ROWS];
    for (c, (&lambda, &n)) in WAVELENGTHS.iter().zip(&WATER_N).enumerate() {
        for k in 1..=2 {
            let fine = scattered(n, k);
            let kernel = spread_of_sizes(f64::from(lambda) * 1e-3, f64::from(n), k, f64::from(drop));
            let mut at = GLOW_FROM;
            for out in &mut rows {
                out[c] += blurred(&fine, at, &kernel);
                at += GLOW_STEP;
            }
        }
    }
    rows
}

/// Share of the light that the blur moves by each angle, for drops spread around the diameter `drop` (mm), a `wavelength`
/// (mm), the refractive index `water` and `k` reflections. The first angle is 0.5 - [`REACH`] steps of [`FINE`].
fn spread_of_sizes(wavelength: f64, water: f64, k: i32, drop: f64) -> Vec<f64> {
    // The bright side is at smaller angles for the primary bow and at larger ones for the secondary
    let bright = if k == 1 { -1.0 } else { 1.0 };
    let angles = || (0..2 * REACH).map(|i| (f64::from(i) + 0.5 - f64::from(REACH)) * f64::from(FINE));
    let mut all = vec![0.0; usize::from(2 * REACH)];
    let mut area = 0.0;
    for i in 0..SIZES {
        let z = 5.0 * f64::from(i) / f64::from(SIZES - 1) - 2.5;
        let size = drop * (SIZE_SPREAD * z).exp();
        let share = (-0.5 * z * z).exp() * size * size;
        let width = airy_width(wavelength / size, water, k);
        let one: Vec<f64> = angles().map(|a| airy_blur(-bright * a, width)).collect();
        let sum: f64 = one.iter().sum();
        for (a, o) in all.iter_mut().zip(&one) {
            *a += share * o / sum;
        }
        area += share;
    }
    for a in &mut all {
        *a /= area;
    }
    all
}

/// Width of the Airy blur (degrees) for the ratio `lambda` of wavelength to drop diameter. Near the edge of a bow the
/// deviation of a ray is that of the edge plus h (b - b0)^2, where b is the distance from the axis in radii; the width is
/// (h / 4)^(1/3) (lambda / pi)^(2/3).
fn airy_width(lambda: f64, water: f64, k: i32) -> f64 {
    let (n2, p) = (water * water, f64::from(k + 1));
    let across = (n2 - 1.0) / (p * p - 1.0); // 1 - b0^2
    let b0 = (1.0 - across).sqrt();
    let h = b0 * (across.powf(-1.5) - p * (n2 - 1.0 + across).powf(-1.5));
    (0.25 * h).cbrt().to_degrees() * (lambda / std::f64::consts::PI).powf(2.0 / 3.0)
}

/// The Airy function of `angle / width`, blurred by the solar disc. `angle` is towards the dark side, both in degrees.
/// With q = [`SUN_SPREAD`] / width and x = angle / width, it is exp(q^2 x / 2 + q^6 / 12) Ai(x + q^4 / 4).
fn airy_blur(angle: f64, width: f64) -> f64 {
    let (x, q2) = (angle / width, (f64::from(SUN_SPREAD) / width).powi(2));
    airy(0.5 * q2 * x + q2.powi(3) / 12.0, x + 0.25 * q2 * q2)
}

/// exp(`power`) Ai(`x`) with the Airy function Ai, within 3e-5 of exp(`power`): the power series up to 5 from 0, and the first
/// three terms for large arguments beyond. The factor is in the exponent because it can be far beyond the largest `f64`
/// where Ai is as far below the smallest.
fn airy(power: f64, x: f64) -> f64 {
    const C: [f64; 2] = [5.0 / 72.0, 385.0 / 10_368.0];
    let root = x.abs().sqrt();
    let zeta = 2.0 / 3.0 * x.abs() * root;
    let most = (std::f64::consts::PI * root).sqrt().recip();
    if x > 5.0 {
        0.5 * most * (power - zeta).exp() * (1.0 - C[0] / zeta + C[1] / (zeta * zeta))
    } else if x < -5.0 {
        let (sin, cos) = (zeta + std::f64::consts::FRAC_PI_4).sin_cos();
        power.exp() * most * (sin * (1.0 - C[1] / (zeta * zeta)) - cos * C[0] / zeta)
    } else {
        // Ai(0) f - (-Ai'(0)) g with f = 1 + x^3/(2*3) + ... and g = x + x^4/(3*4) + ...
        let (mut f, mut g) = (0.355_028_053_887_817_2, 0.258_819_403_792_806_8 * x);
        let (mut sum, mut m) = (f - g, 3.0);
        while m < 90.0 {
            f *= x * x * x / (m * (m - 1.0));
            g *= x * x * x / (m * (m + 1.0));
            sum += f - g;
            m += 3.0;
        }
        power.exp() * sum
    }
}

/// Light scattered by a water sphere of refractive index `water` after `k` internal reflections, relative
/// to E/π, in fine bins of [`FINE`] from 0° to 90° around the antisolar point.
fn scattered(water: f32, k: i32) -> Vec<f32> {
    use std::f32::consts::PI;
    let mut fine = vec![0.0f32; FINE_BINS];
    let dx = 1.0 / f32::from(RAYS);
    for j in 0..RAYS {
        let impact = (f32::from(j) + 0.5) * dx;
        let enter = impact.asin();
        let bent = (impact / water).asin();
        let deviation = 2.0 * (enter - bent) + f32::from(i16::try_from(k).unwrap_or(0)) * (PI - 2.0 * bent);
        let theta = deviation.cos().clamp(-1.0, 1.0).acos();
        let alpha = (PI - theta).to_degrees();
        let (rs, rp) = fresnel(enter, bent);
        let weight =
            f32::midpoint((1.0 - rs).powi(2) * rs.powi(k), (1.0 - rp).powi(2) * rp.powi(k)) * 2.0 * impact * dx;
        if let Some(b) = bin_of(alpha).and_then(|b| fine.get_mut(b)) {
            *b += weight;
        }
    }
    let mut alpha = 0.5 * FINE;
    for v in &mut fine {
        let solid = std::f32::consts::TAU * alpha.to_radians().sin() * FINE.to_radians();
        // radiance / (E/π) = π × 0.5 × weight / solid angle
        *v = PI * 0.5 * *v / solid.max(1e-9);
        alpha += FINE;
    }
    fine
}

/// Index of the fine bin for the angle `alpha` (degrees), or `None` outside 0° to 90°.
fn bin_of(alpha: f32) -> Option<usize> {
    if !(0.0..90.0).contains(&alpha) {
        return None;
    }
    // First bin whose upper edge is above alpha (the 1800 bins fit in u16)
    let (mut lo, mut hi) = (0u16, 1800u16);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if f32::from(mid + 1) * FINE <= alpha {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Some(usize::from(lo).min(FINE_BINS - 1))
}

/// Reflectance (s, p) of a surface for the angle of incidence `i` and refraction `r`. At exactly normal
/// incidence the formula is 0/0 and this returns 0.
fn fresnel(i: f32, r: f32) -> (f32, f32) {
    let s = ((i - r).sin() / (i + r).sin()).powi(2);
    let p = ((i - r).tan() / (i + r).tan()).powi(2);
    (if s.is_finite() { s } else { 0.0 }, if p.is_finite() { p } else { 0.0 })
}

/// Brightness of the fine bins around the angle `at` (degrees, a multiple of [`FINE`]), blurred by `kernel`
/// ([`spread_of_sizes`]).
#[expect(clippy::cast_possible_truncation, reason = "a brightness of f32, summed in f64")]
fn blurred(fine: &[f32], at: f32, kernel: &[f64]) -> f32 {
    let first = bin_of(at + 0.5 * FINE).unwrap_or(0).saturating_sub(usize::from(REACH));
    // Light that the blur moves by an angle a to `at` comes from `at` - a
    let sum: f64 = fine
        .iter()
        .skip(first)
        .zip(kernel.iter().rev())
        .map(|(v, w)| f64::from(*v) * w)
        .sum();
    sum as f32
}
