//! Cloud cover and cloud base by height, from weather data (for example `cloud_area_fraction_low`, `medium` and
//! `high` and the dew point in the complete product of MET Norway).

use koukan_util::units::{Celsius, Degrees, MetersPerSecond, Share};

/// Cloud cover by height (0 to 1): low clouds (up to 2 km), middle clouds (2 to 7 km) and high clouds (above 5 km),
/// following the WMO levels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CloudDecks {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

impl CloudDecks {
    /// The covers limited to 0 to 1. Values that are not finite become 0.
    #[must_use]
    pub fn clamped(self) -> Self {
        let c = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        Self {
            low: c(self.low),
            mid: c(self.mid),
            high: c(self.high),
        }
    }
}

/// Estimated height of a cumulus base (m): the difference between air temperature and dew point at the ground × 125
/// m (Espy's formula, the height at which rising air cools to its dew point). It only applies to convective clouds
/// (cumulus, cumulonimbus). A negative difference gives 0 (fog).
#[must_use]
pub fn cumulus_base(air_c: Celsius, dew_c: Celsius) -> f32 {
    ESPY_M_PER_C * (air_c.0 - dew_c.0).max(0.0)
}

/// Height per °C in Espy's formula (m).
pub const ESPY_M_PER_C: f32 = 125.0;

/// Convective clouds, which form when air warmed by the ground rises: the cumulus share of the low clouds, the base
/// and depth of the cumulus, and the growth of a distant cumulonimbus.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Convection {
    /// Share of the low clouds that is flat-based cumulus (the rest is stratocumulus).
    pub cumulus: Share,
    /// Height of the cumulus base, and depth from base to top (m).
    pub base: f32,
    pub depth: f32,
    /// Growth of a distant cumulonimbus above the horizon, from 0 (none) to 1 (a tower with a full anvil).
    pub tower: Share,
}

/// Estimates convective clouds from the low cloud cover `low`, the solar elevation `sun_elevation` (degrees), and
/// the air temperature `air` and dew point `dew` at the ground (°C).
/// - Cumulus forms from air rising off sun-warmed ground, so it grows with the solar elevation: small in the
///   morning, largest around midday, gone by evening. The base is flat, at Espy's height for the difference between
///   temperature and dew point ([`cumulus_base`]), within limits. A very small difference means fog or stratus
///   instead, and low clouds that nearly cover the sky are stratocumulus.
/// - The depth (from cumulus humilis at 0.5 km to cumulus mediocris at 1.5 km) grows with the dew point, and the
///   distant cumulonimbus with both temperature and dew point, because warm, moist air tends to be unstable. This
///   stands in for a measure of instability, which forecasts often lack. There is no tower if either value is
///   unknown.
#[must_use]
pub fn convection(low: f32, sun_elevation: Degrees, air: Option<Celsius>, dew: Option<Celsius>) -> Convection {
    use crate::sky::math::smoothstep;
    let low = if low.is_finite() { low.clamp(0.0, 1.0) } else { 0.0 };
    let heat = smoothstep(HEATING.0, HEATING.1, sun_elevation);
    let known = air
        .zip(dew)
        .filter(|(a, d)| a.is_finite() && d.is_finite())
        .map(|(a, d)| (a.0, d.0));
    let spread = known.map_or(USUAL_SPREAD, |(a, d)| (a - d).max(0.0));
    let moist = known.map_or(0.0, |(_, d)| smoothstep(MOIST.0, MOIST.1, d));
    let warm = known.map_or(0.0, |(a, _)| smoothstep(WARM.0, WARM.1, a));
    let lifts = smoothstep(FOGGY.0, FOGGY.1, spread) * smoothstep(DRY.1, DRY.0, spread);
    let scattered = 1.0 - smoothstep(COVERED.0, COVERED.1, low);
    let unstable = heat * moist * warm;
    // Cold ground (winter, snow cover) warms the air little, so the low clouds shift toward stratocumulus.
    let chill = known.map_or(1.0, |(a, _)| {
        CHILL_CUMULUS + (1.0 - CHILL_CUMULUS) * smoothstep(CHILL.0, CHILL.1, a)
    });
    Convection {
        cumulus: Share::new(heat * lifts * scattered * chill),
        base: (ESPY_M_PER_C * spread).clamp(BASE.0, BASE.1),
        depth: DEPTH.0 + (DEPTH.1 - DEPTH.0) * (heat * moist).max(unstable),
        tower: Share::new(unstable * lifts * smoothstep(TOWER_LOW.0, TOWER_LOW.1, low)),
    }
}

/// Growth from which a tower counts as a notable cumulonimbus. The tower itself has a shape at any growth above 0.
pub const TOWER_SHOWN: f32 = 0.5;

/// Shape of a distant cumulonimbus (m): base (the same as the cumulus base), height of the top, radius of the lower
/// part of the tower, growth of the anvil (the flat, spreading top), and visibility (a young tower is small and
/// faint). Renderers that share these values draw the same tower and only choose its distance and direction.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TowerShape {
    pub base: f32,
    pub top: f32,
    pub radius: f32,
    pub anvil: Share,
    pub shown: Share,
}

impl Convection {
    /// Shape of the tower for the growth [`Convection::tower`]. It gets taller and wider as it grows: the rise
    /// above the base goes from 4 km (cumulus congestus) to 11 km (stopped near the tropopause; summer cumulonimbus
    /// tops in Japan are at about 10 to 15 km). The top spreads near full growth (WMO: Cumulonimbus incus).
    #[must_use]
    pub fn tower_shape(&self) -> TowerShape {
        let grow = self.tower.get();
        let mix = |r: (f32, f32)| r.0 + (r.1 - r.0) * grow;
        TowerShape {
            base: self.base,
            top: self.base + mix(TOWER_RISE),
            radius: mix(TOWER_RADIUS),
            anvil: Share::smoothstep(TOWER_ANVIL.0, TOWER_ANVIL.1, grow),
            shown: Share::smoothstep(0.0, TOWER_SEEN, grow),
        }
    }
}

/// Ranges of the height from base to top, and of the radius of the lower part (m, from first to full growth).
const TOWER_RISE: (f32, f32) = (4000.0, 11000.0);
const TOWER_RADIUS: (f32, f32) = (2500.0, 6000.0);
/// Growth at which the top starts to spread into an anvil and at which it is fully spread, and growth at which the
/// tower is fully visible.
pub const TOWER_ANVIL: (f32, f32) = (0.7, 1.0);
pub const TOWER_SEEN: f32 = 0.15;

/// Seed offset for the daily side of the distant cumulonimbus.
pub const TOWER_SEED: u64 = 0x70_3e7;

/// Side of the distant cumulonimbus for the day, from −1 (left) to 1 (right). It is the same all day. Multiply it
/// by the half width of the view to get a direction; [`tower_toward`] does so with a fixed spread.
#[must_use]
pub fn tower_side(day_of_year: i32) -> f32 {
    let day = u64::try_from(day_of_year.max(0)).unwrap_or(0);
    2.0 * crate::sky::math::unit_of(TOWER_SEED ^ day) - 1.0
}

/// Direction of the distant cumulonimbus relative to the view direction (radians, positive to the right). The
/// spread is small enough to stay inside a narrow field of view.
#[must_use]
pub fn tower_toward(day_of_year: i32) -> f32 {
    tower_side(day_of_year) * TOWER_SPREAD
}

/// Largest angle of the cumulonimbus to either side of the view direction (radians). It fits a horizontal field of
/// view of about 30°.
const TOWER_SPREAD: f32 = 0.15;

/// Solar elevation at which cumulus starts to form and at which it is fully grown (degrees).
const HEATING: (Degrees, Degrees) = (Degrees(12.0), Degrees(40.0));
/// Difference between temperature and dew point used when either is unknown (°C; a base at about 1 km).
pub(super) const USUAL_SPREAD: f32 = 8.0;
/// Range of the difference (°C) over which fog or stratus gives way to cumulus, and range over which the air
/// becomes too dry for cumulus (°C; the base would be near or above 3 km).
const FOGGY: (f32, f32) = (1.5, 4.0);
const DRY: (f32, f32) = (20.0, 28.0);
/// Low cloud cover over which cumulus gives way to stratocumulus as the sky fills.
pub(super) const COVERED: (f32, f32) = (0.6, 0.9);
/// Warm, moist air (dew point, then air temperature, °C). Full growth corresponds to a hot, humid summer afternoon
/// in a cool temperate climate.
const MOIST: (f32, f32) = (14.0, 21.0);
const WARM: (f32, f32) = (22.0, 29.0);
/// Smallest factor on the cumulus share over cold ground, and the range of ground-level temperature over which it
/// returns to 1 (°C). Stratocumulus is more frequent in autumn and winter (observed seasonal variation of the ten
/// cloud genera, JpGU-AGU 2017 O05-P47). Cumulus itself showed no seasonal difference there, so it is not removed
/// entirely.
const CHILL_CUMULUS: f32 = 0.4;
const CHILL: (f32, f32) = (0.0, 10.0);
/// Limits of the cumulus base, and range of the depth (m).
const BASE: (f32, f32) = (400.0, 3000.0);
const DEPTH: (f32, f32) = (500.0, 1500.0);
/// Low cloud cover needed for a distant tower. A sky almost without low clouds suggests that rising air is
/// suppressed.
const TOWER_LOW: (f32, f32) = (0.05, 0.25);

/// Clouds on an isolated mountain: a cloud that wraps its upper part (hood), and a cap cloud above the summit.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct PeakClouds {
    /// Density of the cloud around the upper part of the mountain (0 none; at 1 nothing above the base is visible),
    /// and the height of its base (m above the surrounding plain).
    pub hood: Share,
    pub hood_base: f32,
    /// Density of the lens-shaped cap cloud above the summit, and its number of layers (1 or 2).
    pub cap: Share,
    pub cap_layers: f32,
}

/// Weather used to estimate the clouds on a mountain (all inputs of [`peak`]).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PeakWeather {
    /// Days since the start of the year (0 to 365), and the local time of day.
    pub day_of_year: i32,
    pub clock: koukan_util::units::ClockTime,
    /// Low and middle cloud cover.
    pub low: Share,
    pub mid: Share,
    /// Air temperature and dew point at the ground (°C), wind speed (m/s), and whether it rains.
    pub air: Option<Celsius>,
    pub dew: Option<Celsius>,
    pub wind: MetersPerSecond,
    pub rain: bool,
    /// Amount of snow cloud bands in the winter monsoon (`amount` of [`snow_bands`]).
    pub outbreak: Share,
}

/// How often clouds wrap an isolated mountain, from observations of that mountain: the chance per season (winter,
/// spring, summer, autumn) that they cover its upper half in the morning, and the height of their base (m above the
/// surrounding plain).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeakHabit {
    pub chance: [f32; 4],
    pub base: [f32; 4],
}

/// Clouds on an isolated mountain ([`PeakClouds`]) for the season and weather. The random choices depend only on
/// the day and `seed`, so they stay the same all day.
/// - The hood appears with the chance `habit` gives for the season. Low clouds make it more likely, and dry air (a
///   large difference between temperature and dew point) prevents it. The base is at the height `habit` gives, and it
///   drops when low clouds cover the sky. Outside winter the hood thins toward midday as the sun warms it. A base
///   lowered by low clouds also rises then, but not above its seasonal height.
/// - The cap cloud needs strong wind and moist air aloft, estimated from the ground wind, the middle clouds and the
///   dew point. It is hidden in rain and when a hood covers the mountain.
/// - When winter monsoon snow bands cross (a cold-air outbreak), the mountain is inside the snow clouds. The hood is then at least as dense as the amount of bands, which also hides the cap cloud unless there
///   are few bands.
#[must_use]
pub fn peak(w: PeakWeather, habit: &PeakHabit, seed: u64) -> PeakClouds {
    use crate::sky::math::smoothstep;
    let fin = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    let (low, mid) = (fin(w.low.get()), fin(w.mid.get()));
    let day = u64::try_from(w.day_of_year.max(0)).unwrap_or(0);
    let known = w
        .air
        .zip(w.dew)
        .filter(|(a, d)| a.is_finite() && d.is_finite())
        .map(|(a, d)| (a.0, d.0));
    let spread = known.map_or(USUAL_SPREAD, |(a, d)| (a - d).max(0.0));
    let damp = smoothstep(PEAK_DRY.1, PEAK_DRY.0, spread);
    let hour = w.clock.hours();
    let (chance, base) = seasonal(habit, w.day_of_year);
    let winter = seasonal_winter(w.day_of_year);
    // Outside winter, the morning hood thins and rises toward midday.
    let burn = (1.0 - winter)
        * smoothstep(PEAK_BURN.0, PEAK_BURN.1, hour)
        * (1.0 - smoothstep(PEAK_EVENING.0, PEAK_EVENING.1, hour));
    let hooded = crate::sky::math::unit_of(seed ^ day) < chance + PEAK_LOW_CHANCE * low;
    let outbreak = fin(w.outbreak.get());
    let hood = if w.rain {
        0.0
    } else if hooded {
        (damp * (1.0 - PEAK_BURN_FADE * burn)).max(outbreak)
    } else {
        outbreak
    };
    // The more low clouds cover the sky, the lower the base of the hood.
    let hood_base = (base * (1.0 - PEAK_LOW_DROP * smoothstep(COVERED.0, 1.0, low)) + PEAK_BURN_RISE * burn)
        .min(base + (PEAK_OUTBREAK_BASE - base) * outbreak);
    let windy = smoothstep(CAP_WIND.0, CAP_WIND.1, w.wind.max(MetersPerSecond::ZERO));
    let aloft = smoothstep(CAP_MID.0, CAP_MID.1, mid).max(smoothstep(CAP_SPREAD.1, CAP_SPREAD.0, spread));
    let capped = crate::sky::math::unit_of(seed.rotate_left(17) ^ day) < CAP_CHANCE;
    let cap = if capped && !w.rain && hood < PEAK_SEEN {
        windy * aloft * (1.0 - smoothstep(COVERED.0, COVERED.1, low))
    } else {
        0.0
    };
    let two = crate::sky::math::unit_of(seed.rotate_left(31) ^ day) < CAP_TWO;
    PeakClouds {
        hood: Share::new(hood),
        hood_base,
        cap: Share::new(cap),
        cap_layers: if two { 2.0 } else { 1.0 },
    }
}

/// Cumulus over an isolated mountain. Air rises along the sun-warmed slopes (valley and upslope winds) and
/// converges above the summit. On a warm, clear day cumulus therefore forms there before noon, earlier than over
/// the plain around it. Mountainous areas have more clouds than flat land (orographic influence, WMO International
/// Cloud Atlas). Observations of an isolated mountain range show cumulus growing over it before noon (`CuPIDO`, Demko
/// et al. 2009).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Crest {
    /// Growth of the cumulus over the mountain, from 0 (none) to 1.
    pub amount: f32,
    /// Height of the base (m above the surrounding plain), and depth from base to top (m).
    pub base: f32,
    pub depth: f32,
    /// Key for the arrangement of the cloud towers (0 to 99, changes daily). `crest_shape` and renderers use it as
    /// a random seed.
    pub day: u16,
    /// Local time of day. Renderers use it to advance the life cycle of the towers ([`CREST_LIFE_MINUTES`]).
    pub clock: koukan_util::units::ClockTime,
}

/// Minutes for one cumulus tower to rise and collapse. An ordinary cumulus lives for about 20 minutes (MIT
/// observations of cumulus pulsation, hdl.handle.net/1721.1/58153). Renderers offset the cycle for each tower.
pub const CREST_LIFE_MINUTES: f32 = 20.0;

/// Estimates the cumulus over an isolated mountain.
///
/// It uses the same air as the cumulus over the plain ([`convection`]), so the flat base follows from temperature
/// and dew point. The updraft strengthens before noon, once the slopes are warm (observations of isolated mountains
/// show growth from before noon to early afternoon). Growth goes from 0 to 1 over the solar elevations `CREST_SUN`
/// and back as the sun gets lower.
///
/// A warm mountain is an elevated heat source that draws in the surrounding air, and the deeper layer of rising air
/// makes deeper clouds. Cumulus congestus can form there even when convection over the plain is capped (observed by
/// CACTI in the Sierras de Córdoba and over an isolated mountain in Arizona). The depth is `CREST_DEEPER` times
/// that of the plain.
///
/// There is no such cloud in rain, under overcast low clouds, or on days ruled out by `CREST_CHANCE` (chosen by the
/// day and `seed`). `clock` is passed through for the life cycle of the towers.
#[must_use]
pub fn crest(
    low: f32,
    sun_elevation: Degrees,
    air: Option<Celsius>,
    dew: Option<Celsius>,
    rain: bool,
    (day, clock): (i32, koukan_util::units::ClockTime),
    seed: u64,
) -> Crest {
    let sun_elevation = sun_elevation.0;
    let day = u64::try_from(day.max(0)).unwrap_or(0);
    if rain || crate::sky::math::unit_of(seed ^ day) >= CREST_CHANCE {
        return Crest::default();
    }
    let c = convection(low, HEATING.1, air, dew);
    let grow = crate::sky::math::smoothstep(CREST_SUN.0, CREST_SUN.1, sun_elevation);
    Crest {
        amount: c.cumulus * grow,
        base: c.base,
        depth: c.depth * CREST_DEEPER,
        day: u16::try_from(day % 100).unwrap_or(0),
        clock,
    }
}

/// Solar elevation at which cumulus over the mountain starts to grow and is fully grown (degrees; about 9:00 and
/// 11:00 in summer at 41° N).
const CREST_SUN: (f32, f32) = (40.0, 65.0);
/// Share of days with suitable conditions on which cumulus forms over the mountain.
const CREST_CHANCE: f32 = 0.7;
/// Depth of cumulus over the mountain relative to the plain. Observations only say that it is deeper; there is no
/// source for the factor itself. It was chosen to give towers 2 to 3 times as tall as wide, as in photographs.
const CREST_DEEPER: f32 = 1.8;

// Chance of a morning hood, and the height of its base (m), on a day of the year. Interpolates between the
// mid-season values.
fn seasonal(habit: &PeakHabit, day: i32) -> (f32, f32) {
    let (i, t) = season_at(day);
    let j = (i + 1) % 4;
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    (
        lerp(habit.chance[i], habit.chance[j]),
        lerp(habit.base[i], habit.base[j]),
    )
}

// How much a day of the year belongs to winter (0 to 1, with 1 in midwinter).
fn seasonal_winter(day: i32) -> f32 {
    let (i, t) = season_at(day);
    match i {
        0 => 1.0 - t,
        3 => t,
        _ => 0.0,
    }
}

// The last mid-season day passed (0 winter, 1 spring, 2 summer, 3 autumn), and the progress toward the next (0 to
// 1).
fn season_at(day: i32) -> (usize, f32) {
    let d = f32::from(u16::try_from(day.rem_euclid(365)).unwrap_or(0));
    let shifted = (d - SEASON_MIDDLE[0]).rem_euclid(365.0);
    let mut i = 0;
    while i < 3 && shifted >= SEASON_MIDDLE[i + 1] - SEASON_MIDDLE[0] {
        i += 1;
    }
    let from = SEASON_MIDDLE[i] - SEASON_MIDDLE[0];
    let to = if i == 3 {
        365.0
    } else {
        SEASON_MIDDLE[i + 1] - SEASON_MIDDLE[0]
    };
    (i, ((shifted - from) / (to - from)).clamp(0.0, 1.0))
}

/// Mid-season days, counted from 0 on January 1 (January 15, April 15, July 15, October 15).
const SEASON_MIDDLE: [f32; 4] = [14.0, 104.0, 195.0, 287.0];
/// Increase of the hood's chance with low cloud cover, and the share by which overcast low clouds lower its base.
const PEAK_LOW_CHANCE: f32 = 0.3;
const PEAK_LOW_DROP: f32 = 0.6;
/// Difference between temperature and dew point over which the hood disappears in dry air (°C).
const PEAK_DRY: (f32, f32) = (6.0, 14.0);
/// Hours over which the sun thins and lifts the morning cloud, hours over which it returns in the evening, the
/// share by which it thins at midday, and the height it rises (m).
const PEAK_BURN: (f32, f32) = (8.0, 13.0);
const PEAK_EVENING: (f32, f32) = (16.0, 19.0);
const PEAK_BURN_FADE: f32 = 0.6;
const PEAK_BURN_RISE: f32 = 250.0;
/// Base of the snow clouds around the mountain when snow bands cross (m above the surrounding plain; about the base
/// of the bands).
const PEAK_OUTBREAK_BASE: f32 = 800.0;
/// Hood density from which the cap cloud is hidden.
const PEAK_SEEN: f32 = 0.2;
/// Conditions for a cap cloud: ground wind (m/s; the wind aloft is stronger), and moist air aloft, from the middle
/// cloud cover or the difference between temperature and dew point (°C). Then the chance that it forms on a
/// suitable day, and the chance of two layers.
pub(super) const CAP_WIND: (MetersPerSecond, MetersPerSecond) = (MetersPerSecond(4.0), MetersPerSecond(8.0));
pub(super) const CAP_MID: (f32, f32) = (0.1, 0.4);
pub(super) const CAP_SPREAD: (f32, f32) = (4.0, 9.0);
const CAP_CHANCE: f32 = 0.5;
const CAP_TWO: f32 = 0.3;

/// Snow cloud bands of the winter monsoon: lines of snow clouds that form when cold continental air crosses the Sea
/// of Japan and then drift over the plains. Bands are about 15 km wide with tops at about 3 km. There can be a
/// blizzard under a band while the sky between bands is blue (weather of 1994, photograph from Goshogawara,
/// northern Japan).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct SnowBands {
    /// Amount of bands visible in the distance, from 0 (none) to 1 (several along the horizon), and the heights of
    /// the cloud base and top (m).
    pub amount: f32,
    pub base: f32,
    pub top: f32,
}

/// Weather used to estimate snow bands (all inputs of [`snow_bands`]).
#[derive(Clone, Copy, Debug, PartialEq, Default, bon::Builder)]
#[non_exhaustive]
pub struct BandWeather {
    /// Low cloud cover, air temperature and dew point at the ground (°C), wind speed (m/s), whether it snows here,
    /// and whether it rains.
    pub low: Share,
    pub air: Option<Celsius>,
    pub dew: Option<Celsius>,
    pub wind: MetersPerSecond,
    pub snowing: bool,
    pub rain: bool,
}

/// Estimates snow bands ([`SnowBands`]). They need cold air (around 0 °C or below at the ground), strong monsoon
/// wind, and broken low clouds (a full cover is a uniform snow cloud, not bands). Colder air makes taller clouds
/// (from cumulus to cumulus congestus and cumulonimbus; Meteorological Satellite Center, chapter 6). While it snows
/// here, distant bands are faint behind the falling snow. There are none in rain or when the temperature or dew
/// point is unknown.
#[must_use]
pub fn snow_bands(w: BandWeather) -> SnowBands {
    use crate::sky::math::smoothstep;
    let low = w.low.get();
    let known = w
        .air
        .zip(w.dew)
        .filter(|(a, d)| a.is_finite() && d.is_finite())
        .map(|(a, d)| (a.0, d.0));
    let Some((air, dew)) = known.filter(|_| !w.rain) else {
        return SnowBands {
            amount: 0.0,
            base: BAND_BASE.0,
            top: BAND_TOP.0,
        };
    };
    let cold = smoothstep(BAND_COLD.0, BAND_COLD.1, air);
    let windy = smoothstep(BAND_WIND.0, BAND_WIND.1, w.wind.max(MetersPerSecond::ZERO));
    let broken = smoothstep(BAND_LOW.0, BAND_LOW.1, low) * (1.0 - smoothstep(COVERED.1, 1.0, low));
    let hidden = if w.snowing { BAND_UNDER_SNOW } else { 1.0 };
    let base = (ESPY_M_PER_C * (air - dew).max(0.0)).clamp(BAND_BASE.0, BAND_BASE.1);
    let deep = smoothstep(BAND_DEEP.0, BAND_DEEP.1, air);
    SnowBands {
        amount: cold * windy * broken * hidden,
        base,
        top: BAND_TOP.0 + (BAND_TOP.1 - BAND_TOP.0) * deep,
    }
}

/// Ground-level temperature at which bands start to appear and at which they are fully developed (°C), and
/// temperatures over which the clouds grow taller (°C).
const BAND_COLD: (f32, f32) = (3.0, -1.0);
const BAND_DEEP: (f32, f32) = (0.0, -8.0);
/// Wind speed (m/s) and low cloud cover over which bands form.
const BAND_WIND: (MetersPerSecond, MetersPerSecond) = (MetersPerSecond(3.0), MetersPerSecond(8.0));
const BAND_LOW: (f32, f32) = (0.15, 0.4);
/// Factor on the visible amount of distant bands while it snows here.
const BAND_UNDER_SNOW: f32 = 0.4;
/// Range of the base and range of the top (m; from 2 km in weak to 3.5 km in strong cold air). The base comes from
/// Espy's formula, but winter snow clouds over the Sea of Japan have bases at about 0.5 to 1 km. Falling snow
/// moistens the air at the ground, so the formula gives values that are too low, and the lower limit corrects for
/// this.
const BAND_BASE: (f32, f32) = (600.0, 1200.0);
const BAND_TOP: (f32, f32) = (2000.0, 3500.0);

/// Cover of each kind of cloud (0 to 1, the share of the sky it covers). [`kinds`] derives it from the cloud cover
/// by height.
#[derive(Clone, Copy, Debug, PartialEq, Default, bon::Builder)]
#[non_exhaustive]
pub struct CloudKinds {
    /// Low clouds (cumulus and stratocumulus).
    pub low: Share,
    /// Altocumulus: groups of small separate clouds at middle height.
    pub altocumulus: Share,
    /// Altostratus: a gray sheet at middle height that covers the sky (the sun looks as if seen through frosted
    /// glass).
    pub altostratus: Share,
    /// Cirrus: hair-like streaks at high altitude.
    pub cirrus: Share,
    /// Cirrostratus: a white veil at high altitude that covers the sky (with a halo around the sun).
    pub cirrostratus: Share,
}

/// Chooses the kinds of cloud from the cloud cover by height `decks`. Forecast cover does not name the kind, so it
/// is estimated from the amounts and their combination.
/// - Middle clouds are altocumulus when sparse and turn into altostratus as the cover grows from 60% to 90%. High
///   clouds likewise go from cirrus to cirrostratus.
/// - When both middle and high clouds are plentiful, the sky resembles an approaching warm front (cirrostratus,
///   then altostratus, then rain; both belong to the same front). Sheets are then preferred over separate clouds
///   and streaks.
/// - The totals of the middle and high clouds are preserved (altocumulus + altostratus = middle, cirrus +
///   cirrostratus = high).
#[must_use]
pub fn kinds(decks: CloudDecks) -> CloudKinds {
    use crate::sky::math::smoothstep;
    let d = decks.clamped();
    let front = smoothstep(FRONT.0, FRONT.1, d.mid) * smoothstep(FRONT.0, FRONT.1, d.high);
    let sheet_mid = smoothstep(SHEET_MID.0, SHEET_MID.1, d.mid).max(front);
    let sheet_high = smoothstep(SHEET_HIGH.0, SHEET_HIGH.1, d.high).max(front);
    CloudKinds {
        low: Share::new(d.low),
        altocumulus: Share::new(d.mid * (1.0 - sheet_mid)),
        altostratus: Share::new(d.mid * sheet_mid),
        cirrus: Share::new(d.high * (1.0 - sheet_high)),
        cirrostratus: Share::new(d.high * sheet_high),
    }
}

/// Cover over which middle clouds turn into a sheet (altostratus), the same for high clouds (cirrostratus), and the
/// cover of both middle and high clouds over which the sky counts as a front.
const SHEET_MID: (f32, f32) = (0.6, 0.9);
const SHEET_HIGH: (f32, f32) = (0.6, 0.95);
const FRONT: (f32, f32) = (0.4, 0.8);

/// Typical heights of the cloud layers (m): low, middle and high (near the middle of the WMO levels).
pub const HEIGHTS: [f32; 3] = [1500.0, 4000.0, 8000.0];

/// Radius of the Earth (m). Shader ports must use the same value.
pub const EARTH_RADIUS: f32 = 6_371_000.0;

/// Dip of the horizon seen from `height` (m), in degrees: acos(R / (R + h)). A sun this far below the horizon still
/// reaches a cloud at that height, so higher clouds stay lit longer after sunset. This solves the height of the
/// edge of the Earth's shadow, h = R (1 − cos θ) / cos θ, for θ (Patat 2006, "UBVRI twilight sky brightness at
/// ESO-Paranal").
#[must_use]
pub fn dip(height: f32) -> f32 {
    (EARTH_RADIUS / (EARTH_RADIUS + height.max(0.0))).acos().to_degrees()
}

/// How much higher (degrees) the sun stands for a cloud seen at `elevation` and azimuth `delta_az` from the sun
/// (degrees) than for a cloud straight above the viewer, both at `height` (m). The horizontal distance to the cloud
/// is d = h / tan e, and its component toward the sun raises the sun through the curvature of the Earth. Distant
/// clouds on the sun's side therefore stay lit longer after sunset, and on the opposite side they enter the Earth's
/// shadow earlier (negative values). Elevations below 0.3° count as 0.3°.
#[must_use]
pub fn reach(height: f32, elevation: Degrees, delta_az: Degrees) -> f32 {
    let along = height.max(0.0) / elevation.max(Degrees(0.3)).to_radians().tan();
    (along * delta_az.to_radians().cos() / EARTH_RADIUS).to_degrees()
}

/// The last and reddest sunlight that a cloud at `height` (m) receives before it enters the Earth's shadow, scaled
/// as in [`sunlight`].
#[must_use]
pub fn last_light(height: f32) -> crate::sky::Rgb {
    sunlight(SUN_RADIUS - Degrees(dip(height)), height)
}

/// Color and strength of the sunlight that reaches a cloud at `height` (m): linear RGB relative to the light from a
/// sun at the zenith. 0 means the cloud is in the Earth's shadow.
///
/// The air mass (Kasten and Young) is taken at the solar elevation `sun_elevation` (degrees) plus the dip of the
/// horizon at the cloud. The light is attenuated by Rayleigh scattering (red 680, green 550, blue 440 nm, τ =
/// 0.0089 λ^−4.05), aerosols (τ = 0.1 (λ/0.55)^−1.3) and ozone absorption, with λ in µm. The ozone is 300 Dobson
/// units with the cross sections measured by Serdyuchenko et al. (2014), read at the three wavelengths, as in
/// [`atmosphere`](crate::sky::atmosphere). Only the air above the cloud counts: the Rayleigh part thins with a scale
/// height of 8 km and the aerosol part with 1.2 km; the ozone part does not depend on height, because the ozone layer
/// is above the clouds. A lower sun loses more blue and goes from gold to orange to red.
#[must_use]
pub fn sunlight(sun_elevation: Degrees, height: f32) -> crate::sky::Rgb {
    use crate::sky::math::smoothstep;
    let seen = sun_elevation + Degrees(dip(height));
    let m = crate::sky::air_mass(seen);
    let thin_air = (-height / RAYLEIGH_SCALE).exp();
    let thin_haze = (-height / AEROSOL_SCALE).exp();
    let through = |k: usize, mass: f32| (-(RAYLEIGH[k] * thin_air + AEROSOL[k] * thin_haze + OZONE[k]) * mass).exp();
    // The light fades out while the solar disk (apparent diameter 0.53°) crosses the horizon seen from the cloud.
    let lit = smoothstep(-SUN_RADIUS, SUN_RADIUS, seen);
    crate::sky::Rgb::from_array([0, 1, 2].map(|k| lit * through(k, m) / through(k, 1.0)))
}

/// Optical depths (red, green, blue), then the scale heights of air and haze (m) and the angular radius of the sun
/// (degrees).
const RAYLEIGH: [f32; 3] = [0.042, 0.100, 0.246];
const AEROSOL: [f32; 3] = [0.076, 0.100, 0.134];
const OZONE: [f32; 3] = [
    crate::sky::atmosphere::ozone_depth(680.0),
    crate::sky::atmosphere::ozone_depth(550.0),
    crate::sky::atmosphere::ozone_depth(440.0),
];
const RAYLEIGH_SCALE: f32 = 8000.0;
const AEROSOL_SCALE: f32 = crate::sky::atmosphere::HAZE_HEIGHT;
pub const SUN_RADIUS: Degrees = Degrees(0.27);
