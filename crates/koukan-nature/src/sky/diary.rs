//! Weather diary: a record of weather reports by the time they arrived. The caller stores it and decides
//! how much to keep; [`KEEP_MILLIS`] is the intended length. Quantities that depend on past weather, such
//! as lying snow (`snowpack`), are recomputed from the diary, so no other state has to be saved. Questions
//! such as "was it raining a moment ago?" (rainbows) are answered from it too.
//!
//! An entry is taken to hold from its arrival until the next entry, but for at most `SKY_EXPIRE_MILLIS`.
//! The oldest entry also covers the `SKY_EXPIRE_MILLIS` before it. Without that, a new diary would show no
//! snow on the ground while snow is falling.

use crate::sky::Place;
use crate::sky::report::{HOME, SKY_EXPIRE_MILLIS, SNOW_GUESS_MM, SkyReport, SkyWeather};
use crate::sky::snowpack::{self, Air, Snowpack};
use koukan_util::units::{Celsius, EpochMillis, MetersPerSecond, Millis, Share};

/// Length of weather to keep (ms, 7 days).
pub const KEEP_MILLIS: Millis = Millis(7 * 24 * 60 * 60 * 1000);
/// Time step (ms, 30 minutes).
const STEP_MILLIS: Millis = Millis(30 * 60 * 1000);
/// Hourly rain assumed when the amount is unknown (mm). For snow see `report::SNOW_GUESS_MM`.
const RAIN_GUESS_MM: f32 = 2.4;

/// One diary entry: arrival time and the weather then, with hourly rain (mm), cloud cover (0 to 1), air
/// temperature (°C) and wind speed (m/s). Unknown values are `None`.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Entry {
    pub at_millis: EpochMillis,
    pub weather: SkyWeather,
    pub rain_mm: Option<f32>,
    pub cloud: Option<f32>,
    pub air: Option<Celsius>,
    pub wind_ms: Option<MetersPerSecond>,
}

impl Entry {
    /// The entry for the report `report`. The temperature is read from its hourly temperatures at the
    /// arrival time.
    #[must_use]
    pub fn of(report: &SkyReport) -> Self {
        Self {
            at_millis: report.fetched_at,
            weather: report.weather,
            rain_mm: report.rain_mm,
            cloud: report.cloud,
            air: report
                .air
                .as_ref()
                .and_then(|a| crate::sky::temperature::at(a.start_millis, &a.celsius, report.fetched_at)),
            wind_ms: report.wind_ms,
        }
    }
}

/// The diary, in time order with one entry per time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diary {
    entries: Vec<Entry>,
}

impl Diary {
    /// Builds a diary from entries in any order. If several have the same time, the last one given is kept.
    #[must_use]
    pub fn new(mut entries: Vec<Entry>) -> Self {
        entries.sort_by_key(|e| e.at_millis);
        entries.dedup_by(|later, earlier| {
            if later.at_millis == earlier.at_millis {
                *earlier = *later;
                true
            } else {
                false
            }
        });
        Self { entries }
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// A copy of the diary with the current report `now` added. It replaces an entry with the same time.
    #[must_use]
    pub fn with(&self, now: Option<&SkyReport>) -> Self {
        let mut all = self.entries.clone();
        all.extend(now.map(Entry::of));
        Self::new(all)
    }

    /// The entry that applies at `at_millis`: the latest one at or before that time, if it is at most
    /// `SKY_EXPIRE_MILLIS` old. If there is none, the oldest entry, provided it is at most
    /// `SKY_EXPIRE_MILLIS` later.
    #[must_use]
    pub fn at(&self, at_millis: EpochMillis) -> Option<&Entry> {
        let fresh = |e: &&Entry| (Millis::ZERO..=SKY_EXPIRE_MILLIS).contains(&(at_millis - e.at_millis));
        self.entries
            .iter()
            .rev()
            .find(|e| e.at_millis <= at_millis)
            .filter(fresh)
            .or_else(|| {
                self.entries
                    .first()
                    .filter(|e| e.at_millis > at_millis && e.at_millis - at_millis <= SKY_EXPIRE_MILLIS)
            })
    }

    /// The time to start accumulating snow from: `SKY_EXPIRE_MILLIS` before the oldest entry, or `None` if
    /// the diary is empty.
    #[must_use]
    pub fn start(&self) -> Option<EpochMillis> {
        self.entries.first().map(|e| e.at_millis - SKY_EXPIRE_MILLIS)
    }
}

/// Local dates (as epoch days, ascending, without duplicates) of the snow entries in the diary. If the
/// caller keeps a longer record of snow days, use that instead; this is for when only the diary is
/// available.
#[must_use]
pub fn snow_days(diary: &Diary, utc_offset: Millis) -> Vec<i64> {
    let mut days: Vec<i64> = diary
        .entries
        .iter()
        .filter(|e| e.weather == SkyWeather::Snow)
        .map(|e| (e.at_millis + utc_offset).0.div_euclid(86_400_000))
        .collect();
    days.dedup();
    days
}

/// Advances the snowpack `pack` from the time `from` to `until` with the weather in `diary`, in 30-minute
/// steps. `place` is used for sunshine (Tokyo, [`HOME`], if `None`), and `utc_offset` (local clock minus
/// UTC) for looking up the usual temperature.
#[must_use]
pub fn advance(
    diary: &Diary,
    mut pack: Snowpack,
    from: EpochMillis,
    until: EpochMillis,
    place: Option<Place>,
    utc_offset: Millis,
) -> Snowpack {
    let place = place.unwrap_or(HOME);
    let mut t = from;
    while t < until {
        let next = (t + STEP_MILLIS).min(until);
        let mid = t + (next - t) / 2;
        let air = air_at(diary.at(mid), mid, place, utc_offset);
        // A step is at most 30 minutes (1800 s), so the seconds fit in u16
        let seconds = u16::try_from((next - t) / Millis::SECOND).map_or(1800.0, f32::from);
        pack.step(seconds / 3600.0, &air);
        t = next;
    }
    pack
}

/// The snowpack at `until`, computed from the start of the diary or from [`KEEP_MILLIS`] before `until`,
/// whichever is later. An empty diary gives no snow.
#[must_use]
pub fn snowpack_at(diary: &Diary, until: EpochMillis, place: Option<Place>, utc_offset: Millis) -> Snowpack {
    let Some(start) = diary.start().map(|s| s.max(until - KEEP_MILLIS)) else {
        return Snowpack::default();
    };
    advance(diary, Snowpack::default(), start, until, place, utc_offset)
}

/// Outdoor conditions at the time `at` for the diary entry `entry` (dry weather with half cloud cover if
/// `None`).
fn air_at(entry: Option<&Entry>, at: EpochMillis, place: Place, utc_offset: Millis) -> Air {
    let local = at.0 + utc_offset.0;
    let clock = koukan_util::units::ClockTime::of_day_millis(local);
    let month = crate::sky::almanac::month_of_epoch_day(local.div_euclid(86_400_000));
    let usual = snowpack::usual_temp(month, clock);
    let weather = entry.map(|e| e.weather);
    // Zero rain in rainy or snowy weather is contradictory (a filled-in field), so treat it as unknown
    let mm = entry.and_then(|e| e.rain_mm).filter(|&m| m > 0.0);
    let snowfall = match weather {
        Some(SkyWeather::Snow) => (mm.unwrap_or(SNOW_GUESS_MM) / 2.0).clamp(0.2, 1.0),
        _ => 0.0,
    };
    let rain = match weather {
        Some(SkyWeather::Rain | SkyWeather::Thunder) => (mm.unwrap_or(RAIN_GUESS_MM) / 4.0).clamp(0.15, 1.0),
        _ => 0.0,
    };
    let cloud = entry.and_then(|e| e.cloud).unwrap_or(match weather {
        Some(SkyWeather::Clear) => 0.1,
        None => 0.5,
        _ => 0.95,
    });
    let sun = crate::sky::sun::elevation(place, at).to_f32();
    Air {
        temp: entry.and_then(|e| e.air).unwrap_or(usual),
        snowfall: Share::new(snowfall),
        rain: Share::new(rain),
        sun,
        cloud: Share::new(cloud),
    }
}
