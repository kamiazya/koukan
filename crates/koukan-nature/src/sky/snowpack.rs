//! Snow lying on plains and mountains. It keeps a snow depth (cm) per height band, adds snowfall, and melts
//! snow by air temperature, sunshine and rain. The temperature of a band is 0.65 °C lower per 100 m above
//! the ground station (standard lapse rate). Rain also settles as snow in high bands that are close to 0
//! °C, so it can rain below and snow at the summit.
//!
//! Sources of the numbers: steady snowfall adds 1 to 3 cm per hour (the Japan Meteorological Agency's guide
//! for heavy snow is about 3 cm per hour on low ground). Melting follows the degree-day method (3 to 5 mm
//! of water per °C and day, or 2 to 4 cm of depth for new snow with a density of 0.1 to 0.2), which gives
//! 0.12 cm per °C and hour. Sunshine on clear days removes lowland snow in the southern Kanto region of
//! Japan in 1 to 2 days, which gives 0.35 cm per hour at clear midday. Warm rain melts snow quickly.

use koukan_util::units::{Celsius, Degrees, Meters, Share};
/// Number of height bands, and their spacing (m). They cover 0 to 875 m.
pub const BANDS: usize = 8;
pub const BAND_STEP: Meters = Meters(125.0);

/// Temperature lapse rate (°C/m).
pub const LAPSE: f32 = 0.0065;
/// Snow depth added per hour by steady snowfall (cm, at intensity 1).
const SNOW_RATE: f32 = 2.0;
/// Rain settles as snow when the band is colder than this (°C, the limit for wet snow).
const RAIN_TO_SNOW: f32 = 0.5;
/// Snow depth added by rain that turns to snow (cm/h, at rain intensity 1).
const RAIN_SNOW_RATE: f32 = 1.5;
/// Melting by air temperature (cm/°C/h).
const MELT_PER_DEGREE: f32 = 0.12;
/// Melting by sunshine at clear midday (cm/h, multiplied by the sine of the solar elevation and the
/// cloud-free share).
const SUN_MELT: f32 = 0.35;
/// Melting by rain above 0 °C (cm/h, at rain intensity 1).
const RAIN_MELT: f32 = 0.4;
/// Upper limit on depth (cm).
const DEEPEST: f32 = 120.0;
/// Longest single step (hours). Longer periods are split so that the result depends little on how the
/// caller divides them.
const SUBSTEP: f32 = 0.25;
/// Time for new snow to settle (hours, until its depth is 1/e). Fresh snow is light, 0.05 to 0.1 g/cm³, and
/// sinks under its own weight to about 0.2 g/cm³ in a few days (Japanese dictionary of snow and ice "Seppyo
/// Jiten", entries on settling and on the density of new snow). The depth is about half after 2 days.
const SETTLE_HOURS: f32 = 72.0;
/// Ageing of the snow surface (hours, until its newness is 1/e). The albedo of new snow, 0.8 to 0.9, falls
/// to about 0.7 in a week or so in cold winters and to about 0.5 in a few days when it is melting (albedo
/// decay in U.S. Army Corps of Engineers 1956, "Snow Hydrology").
const AGE_HOURS: f32 = 96.0;
const AGE_MELTING_HOURS: f32 = 36.0;
/// Snowfall that renews the surface (cm). After this much, 1/e of the old surface remains.
const RENEW_CM: f32 = 0.5;

/// Outdoor conditions for one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    /// Air temperature at the ground (0 m), in °C.
    pub temp: Celsius,
    /// Snowfall intensity (0 if none).
    pub snowfall: Share,
    /// Rain intensity.
    pub rain: Share,
    /// Solar elevation.
    pub sun: Degrees,
    /// Cloud cover.
    pub cloud: Share,
}

/// Snow depth per band (cm), and the depth that sunshine has melted since the last snowfall (cm, counted
/// only while snow remains). A renderer can use the latter to clear sunny slopes first. Basing that on the
/// current sun position instead would make snow vanish and return as the sun moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snowpack {
    pub depth: [f32; BANDS],
    pub sunned: f32,
    /// Depth of new snow at the ground (lowest band) that has not settled yet (cm). It shrinks with
    /// `SETTLE_HOURS` and never exceeds the snow depth. It can be added on top of a separate seasonal snow
    /// depth.
    pub fresh: f32,
    /// Newness of the snow surface at the ground: it moves towards 1 while snow falls and decays towards 0
    /// afterwards, faster at melting temperatures.
    pub newness: Share,
}

/// Height of the band `i` (m).
#[must_use]
pub fn band_height(i: usize) -> Meters {
    BAND_STEP * f32::from(u8::try_from(i).unwrap_or(u8::MAX))
}

impl Snowpack {
    /// Advances by `hours` with constant conditions `air`, in steps of at most `SUBSTEP`.
    pub fn step(&mut self, hours: f32, air: &Air) {
        let mut left = hours.max(0.0);
        while left > 0.0 {
            let h = left.min(SUBSTEP);
            for (i, d) in self.depth.iter_mut().enumerate() {
                *d = (*d + h * change(band_height(i), air, *d)).clamp(0.0, DEEPEST);
            }
            let fallen = h * gain(Meters::ZERO, air);
            self.fresh = ((self.fresh + fallen) * (-h / SETTLE_HOURS).exp()).min(self.depth[0]);
            // Newness approaches the balance between renewal by snowfall (1/e of the old surface left per
            // RENEW_CM) and ageing. This closed form gives the same result however the time is divided
            let renew = gain(Meters::ZERO, air) / RENEW_CM;
            let aging = 1.0 / if air.temp.0 > 0.0 { AGE_MELTING_HOURS } else { AGE_HOURS };
            let target = renew / (renew + aging);
            self.newness = Share::new(target + (self.newness.get() - target) * (-(renew + aging) * h).exp());
            self.sunned = if air.snowfall > Share::NONE || self.depth.iter().all(|&d| d <= 0.0) {
                0.0
            } else {
                (self.sunned + h * SUN_MELT * sunshine(air)).min(DEEPEST)
            };
            left -= h;
        }
    }

    /// Snow depth (cm) at the height `height` (m), interpolated linearly between bands and constant outside
    /// them.
    #[must_use]
    pub fn at(&self, height: Meters) -> f32 {
        let i = (1..BANDS).take_while(|&k| band_height(k) <= height).last().unwrap_or(0);
        let j = (i + 1).min(BANDS - 1);
        let t = ((height - band_height(i)) / BAND_STEP).clamp(0.0, 1.0);
        self.depth[i] * (1.0 - t) + self.depth[j] * t
    }
}

/// Strength of sunshine on the snow (sine of the solar elevation × cloud-free share).
fn sunshine(air: &Air) -> f32 {
    air.sun.sin().max(0.0) * air.cloud.rest()
}

/// Snow depth added per hour (cm) at the height `height`: snowfall, plus rain that turns to snow in the
/// cold.
fn gain(height: Meters, air: &Air) -> f32 {
    let snow = SNOW_RATE * air.snowfall.get();
    if air.temp.0 - LAPSE * height.0 < RAIN_TO_SNOW {
        snow + RAIN_SNOW_RATE * air.rain.get()
    } else {
        snow
    }
}

/// Net change per hour (cm) at the height `height` when the depth is `depth`.
fn change(height: Meters, air: &Air, depth: f32) -> f32 {
    let temp = air.temp.0 - LAPSE * height.0;
    let snowfall = air.snowfall.get();
    let rain = air.rain.get();
    let gain = gain(height, air);
    if depth <= 0.0 && gain <= 0.0 {
        return 0.0;
    }
    let warm = temp.max(0.0);
    let sun = sunshine(air);
    // Sunshine melts no snow while it is snowing
    let falling = snowfall > 0.0;
    let melt = MELT_PER_DEGREE * warm
        + if falling { 0.0 } else { SUN_MELT * sun }
        + if temp > RAIN_TO_SNOW {
            RAIN_MELT * rain * (warm / 5.0).clamp(0.2, 1.0)
        } else {
            0.0
        };
    gain - melt
}

/// Normal dew point (°C) for Tsukuba, Japan, for use when a forecast has none. It is computed with the
/// Magnus formula from monthly mean temperature and relative humidity (rounded JMA normals for Tsukuba,
/// 1991 to 2020; 62% in January to 81% in July and September) and rounded. It can be used to estimate
/// summer convection (`clouds::convection`).
#[must_use]
pub fn usual_dew(month: u8) -> Celsius {
    const DEW: [f32; 12] = [-3.5, -2.7, 1.0, 6.5, 12.3, 17.0, 21.1, 22.1, 18.8, 12.7, 6.0, -0.6];
    Celsius(DEW[usize::from(month.clamp(1, 12) - 1)])
}

/// Normal air temperature (°C) for Tsukuba, Japan, for use when a forecast has none: the monthly mean
/// (rounded JMA normals for Tsukuba, 1991 to 2020) plus a daily cycle that peaks around 14:00 (±5.5 °C in
/// the cold months, ±4 °C in the warm ones).
#[must_use]
pub fn usual_temp(month: u8, at: koukan_util::units::ClockTime) -> Celsius {
    crate::sky::normals::TSUKUBA.temp(month, at)
}

/// Normal monthly mean temperatures for Tsukuba, Japan (°C, from January; rounded JMA normals for 1991 to
/// 2020).
pub const USUAL_MEAN: [f32; 12] = [3.0, 3.9, 7.4, 12.6, 17.4, 20.8, 24.6, 25.8, 22.2, 16.5, 10.6, 5.3];

/// Amplitude of the daily temperature cycle (°C, from the mean to the maximum or minimum): 4 from May to
/// September and 5.5 otherwise.
#[must_use]
pub fn usual_swing(month: u8) -> f32 {
    if (5..=9).contains(&month) { 4.0 } else { 5.5 }
}

/// Normal daily mean temperature (°C) for Tsukuba, Japan, on the day of the year `day_of_year` (1 to 365;
/// 366 is treated as 1). Monthly means are placed on the 15th and interpolated linearly.
#[must_use]
pub fn usual_daily_mean(day_of_year: i32) -> Celsius {
    crate::sky::normals::TSUKUBA.daily_mean(day_of_year)
}
