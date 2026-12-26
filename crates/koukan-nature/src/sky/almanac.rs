//! Almanac: sunrise, sunset and moon phase for each day. The positions come from [`super::sun`] and
//! [`super::moon`].

use super::{Place, moon, sun};
use koukan_util::units::{Degrees64, EpochMillis, Millis};

/// Solar elevation that counts as sunrise and sunset (degrees; below 0 by atmospheric refraction plus the sun's
/// radius).
const HORIZON: Degrees64 = Degrees64(-0.833);
/// Interval at which the elevation is sampled (minutes).
const STEP_MINUTES: i64 = 5;
const MINUTE_MILLIS: Millis = Millis::MINUTE;
const DAY_MINUTES: i64 = 24 * 60;
/// Time of day at which the moon phase is taken (22:00, when the moon is likely to be seen at night).
const MOON_MINUTE: i64 = 22 * 60;

/// One day: sunrise and sunset in minutes from local midnight (`None` if the sun does not cross the horizon that
/// way), and the illuminated share of the moon (0 new to 1 full).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub rise: Option<f32>,
    pub set: Option<f32>,
    pub moon: f32,
}

/// The day at `place` whose local midnight is `midnight` (epoch milliseconds).
#[must_use]
pub fn day(place: Place, midnight: EpochMillis) -> Day {
    let at = |minute: i64| midnight + minute * MINUTE_MILLIS;
    let mut rise = None;
    let mut set = None;
    let mut before = sun::elevation(place, at(0)) - HORIZON;
    let mut minute = 0;
    while minute < DAY_MINUTES {
        let next = minute + STEP_MINUTES;
        let after = sun::elevation(place, at(next)) - HORIZON;
        if (before < Degrees64(0.0)) != (after < Degrees64(0.0)) {
            // Interpolates linearly to the minute at which the sun is on the horizon.
            #[expect(clippy::cast_precision_loss, reason = "the minutes are small")]
            let crossing = minute as f64 + STEP_MINUTES as f64 * before / (before - after);
            #[expect(clippy::cast_possible_truncation, reason = "0 to 1440 minutes")]
            let crossing = crossing as f32;
            if after >= Degrees64(0.0) {
                rise.get_or_insert(crossing);
            } else {
                set = Some(crossing);
            }
        }
        before = after;
        minute = next;
    }
    #[expect(clippy::cast_possible_truncation, reason = "0 to 1")]
    let moon = moon::illumination(at(MOON_MINUTE)) as f32;
    Day { rise, set, moon }
}

/// `days` days starting at local midnight `first` (epoch milliseconds). Steps by 24 hours, so it assumes a place
/// without daylight saving time.
#[must_use]
pub fn days(place: Place, first: EpochMillis, days: usize) -> Vec<Day> {
    (0..days)
        .map(|i| {
            let offset = i64::try_from(i).unwrap_or(0) * DAY_MINUTES * MINUTE_MILLIS;
            day(place, first + offset)
        })
        .collect()
}

/// Month (1 to 12) of an epoch day (1970-01-01 is 0).
#[must_use]
pub fn month_of_epoch_day(day: i64) -> u8 {
    u8::try_from(civil(day).1).unwrap_or(1)
}

/// Month (1 to 12) of a day of the year (from 1; counted as in a common year).
#[must_use]
pub fn month_of(day: u32) -> u8 {
    const STARTS: [u32; 12] = [1, 32, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335];
    let m = STARTS.iter().rposition(|&s| day >= s).unwrap_or(0);
    u8::try_from(m + 1).unwrap_or(12)
}

/// Year, month (1 to 12) and day (1 to 31) of an epoch day (1970-01-01 is 0). This is Howard Hinnant's
/// `civil_from_days`.
#[must_use]
pub fn civil(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
