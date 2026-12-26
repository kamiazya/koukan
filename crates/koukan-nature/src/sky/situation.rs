//! How the current weather came about: weights derived from the weather diary (`diary`), such as "clear
//! after a storm". Callers can use them to change the clarity of the air or the mood of a scene.
//!
//! All values are shares (`Share`). Storms are recognised by rain intensity, thunder and wind; the first
//! snow uses a separate list of snow days that the caller keeps for longer than the diary. Temperatures are
//! compared with [`snowpack::usual_temp`], which holds the normals of one lowland station (Tsukuba, Japan).

use crate::sky::diary::Diary;
use crate::sky::math::smoothstep;
use crate::sky::report::SkyWeather;
use crate::sky::snowpack;
use koukan_util::units::{EpochMillis, Millis, Share};

const HOUR: Millis = Millis::HOUR;

/// Weights that describe the recent course of the weather.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Situation {
    /// Clear after a storm: there was strong rain within the last 48 hours (8 mm or more per hour, thunder,
    /// or rain with wind of 10 m/s or more) and it is clear now. It is 1 for 6 hours after the storm and
    /// falls to 0 at 36 hours.
    pub after_storm: Share,
    /// Clear after a cold spell: the 3-day mean temperature is 2 to 6 °C below normal (1 at 6 °C) and it is
    /// clear now.
    pub after_cold: Share,
    /// Clear after long rain: it rained for 40 to 70% of the last 3 days (1 at 70%) and it is clear now.
    pub after_long_rain: Share,
    /// Hot spell: the 3-day mean temperature is 1 to 5 °C above normal (1 at 5 °C), whatever the current
    /// weather.
    pub heat_spell: Share,
    /// First snow of the season: 1 for 36 hours from local midnight of the day the snow began, falling to 0
    /// at 72 hours. It requires that the previous snow day is at least [`SNOW_SEASON_GAP`] days earlier, or
    /// that there is none.
    pub first_snow: Share,
    /// Share by which aerosol is reduced from its usual level (`aerial::washed_km` turns it into
    /// visibility). Heavy rain washes particles out, and the front that brings a storm is followed by
    /// cleaner air: the effect is full for 12 hours after the storm and then declines on a 60-hour ramp.
    /// Storms are only searched for in the last 48 hours, so what is left of the ramp drops to 0 there. The
    /// storm part is 0 while rain or snow is falling. A cold spell brings dry continental air and adds its
    /// own part. Current cloud does not matter, because the air can be clear under cloud.
    pub washed: Share,
}

/// Largest reduction of aerosol after a storm and in a cold spell. These are estimates, matched to days
/// with a visibility above 100 km after storms and on clear winter days in the Kanto region of Japan.
const STORM_WASH: f32 = 0.5;
const COLD_WASH: f32 = 0.35;

/// Days without snow after which the next snow counts as the first of a new season.
pub const SNOW_SEASON_GAP: i64 = 150;

/// The recent course of the weather at the time `now`. `utc_offset` (local clock minus UTC) is used to look
/// up normal temperatures and local dates. `snow_days` lists the local dates with snow as epoch days, in
/// any order.
#[must_use]
pub fn at(diary: &Diary, now: EpochMillis, utc_offset: Millis, snow_days: &[i64]) -> Situation {
    let first_snow = first_snow(now, utc_offset, snow_days);
    let Some(here) = diary.at(now) else {
        return Situation {
            first_snow,
            ..Situation::default()
        };
    };
    // How clear it is now (1 when clear; for cloudy weather it falls from 1 to 0 between 40 and 80% cover)
    let clear = match here.weather {
        SkyWeather::Clear => 1.0,
        SkyWeather::Cloudy => 1.0 - smoothstep(0.4, 0.8, here.cloud.unwrap_or(0.7)),
        _ => 0.0,
    };
    // Go back 72 hours in steps of one hour
    let mut storm_end: Option<EpochMillis> = None;
    let mut rainy = 0.0;
    let mut hours = 0.0;
    let mut warm_sum = 0.0;
    let mut warm_n = 0.0;
    for h in 1..=72_i64 {
        let t = now - h * HOUR;
        let Some(e) = diary.at(t) else { continue };
        hours += 1.0;
        let wet = matches!(e.weather, SkyWeather::Rain | SkyWeather::Thunder);
        if wet {
            rainy += 1.0;
        }
        // Rain with strong wind (10 m/s or more) is also a storm: a typhoon cannot be recognised by the
        // amount of rain alone
        let strong = e.weather == SkyWeather::Thunder
            || (wet
                && (e.rain_mm.unwrap_or(0.0) >= 8.0
                    || e.wind_ms.unwrap_or(koukan_util::units::MetersPerSecond::ZERO)
                        >= koukan_util::units::MetersPerSecond(10.0)));
        if strong && h <= 48 && storm_end.is_none() {
            storm_end = Some(t);
        }
        if let Some(air) = e.air {
            let local = t + utc_offset;
            let at = koukan_util::units::ClockTime::of_day_millis(local.0);
            let month = crate::sky::almanac::month_of_epoch_day(local.0.div_euclid(86_400_000));
            warm_sum += (air - snowpack::usual_temp(month, at)).0;
            warm_n += 1.0;
        }
    }
    let since_storm = storm_end.map(|end| u16::try_from(((now - end) / HOUR).clamp(0, 999)).map_or(999.0, f32::from));
    let after_storm = since_storm.map_or(0.0, |since| 1.0 - smoothstep(6.0, 36.0, since));
    // Not counted while it is falling: precipitation itself sets the visibility then
    // (`aerial::precipitation_per_km`)
    let falling = matches!(here.weather, SkyWeather::Rain | SkyWeather::Thunder | SkyWeather::Snow);
    let storm_wash = if falling {
        0.0
    } else {
        since_storm.map_or(0.0, |since| 1.0 - smoothstep(12.0, 60.0, since))
    };
    // The 3-day values are used only if at least half of the hours are known
    let warm = if warm_n >= 36.0 { warm_sum / warm_n } else { 0.0 };
    let rain_share: f32 = if hours >= 36.0 { rainy / hours } else { 0.0 };
    let cold = smoothstep(2.0, 6.0, -warm);
    Situation {
        after_storm: Share::new(after_storm * clear),
        after_cold: Share::new(cold * clear),
        after_long_rain: Share::new(smoothstep(0.4, 0.7, rain_share) * clear),
        heat_spell: Share::new(smoothstep(1.0, 5.0, warm)),
        first_snow,
        washed: Share::new(1.0 - (1.0 - STORM_WASH * storm_wash) * (1.0 - COLD_WASH * cold)),
    }
}

/// Weight of the first snow of the season: there is a snow day today or in the two days before, and the
/// last snow day before that run of snow is at least [`SNOW_SEASON_GAP`] days before its start, or there is
/// none. It is 1 for 36 hours from midnight of the first day and falls to 0 at 72 hours.
fn first_snow(now: EpochMillis, utc_offset: Millis, snow_days: &[i64]) -> Share {
    let local = now + utc_offset;
    let today = local.0.div_euclid(86_400_000);
    // Start of the current run of consecutive snow days, going back from today. Without snow today, look
    // back up to 2 days
    let mut start = None;
    let mut day = today;
    while snow_days.contains(&day) || (start.is_none() && day > today - 2) {
        if snow_days.contains(&day) {
            start = Some(day);
        }
        day -= 1;
    }
    let Some(start) = start else { return Share::NONE };
    let before = snow_days.iter().filter(|&&d| d < start).max();
    if before.is_some_and(|&d| start - d < SNOW_SEASON_GAP) {
        return Share::NONE;
    }
    let since =
        u16::try_from(((local - EpochMillis(start * 86_400_000)) / HOUR).clamp(0, 999)).map_or(999.0, f32::from);
    Share::new(1.0 - smoothstep(36.0, 72.0, since))
}
