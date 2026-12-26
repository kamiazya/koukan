//! Air temperature at the ground. From the hourly temperatures of a weather report (past and forecast
//! values joined into one series, `AirTemps`) this module gives the current temperature and how much it has
//! cooled since the day. On clear, calm nights the ground radiates its heat to the sky and cools strongly
//! (radiative cooling), which is a sign of morning fog or frost.

use koukan_util::units::{Celsius, EpochMillis, Millis};
const HOUR_MILLIS: Millis = Millis::HOUR;
/// How far back to look for the cooling (hours), long enough to include the maximum of the previous
/// afternoon.
const LOOK_BACK_HOURS: i64 = 18;

/// Temperature at `at_millis`, interpolated from the hourly temperatures `celsius` whose first value is at
/// `start_millis`. `None` outside the series. After the last value, that value holds for up to one hour.
#[must_use]
pub fn at(start_millis: EpochMillis, celsius: &[Celsius], at_millis: EpochMillis) -> Option<Celsius> {
    let since = at_millis - start_millis;
    if since < Millis(0) || celsius.is_empty() {
        return None;
    }
    let i = usize::try_from(since / HOUR_MILLIS).ok()?;
    let a = *celsius.get(i)?;
    // Fraction of the hour, in seconds (3600 fits in i16)
    let seconds = i32::try_from((since % HOUR_MILLIS) / Millis::SECOND).ok()?;
    let part = crate::sky::math::small(seconds) / crate::sky::math::small(3600);
    Some(celsius.get(i + 1).map_or(a, |&b| a + (b - a) * part))
}

/// Drop from the highest temperature of the 18 hours before `at_millis` to the temperature then (°C, 0 if
/// it has not dropped). `None` if the series does not cover that period.
#[must_use]
pub fn cooled(start_millis: EpochMillis, celsius: &[Celsius], at_millis: EpochMillis) -> Option<Celsius> {
    let now = at(start_millis, celsius, at_millis)?;
    let from = at(start_millis, celsius, at_millis - LOOK_BACK_HOURS * HOUR_MILLIS)?;
    let first = usize::try_from((at_millis - LOOK_BACK_HOURS * HOUR_MILLIS - start_millis) / HOUR_MILLIS).ok()?;
    let last = usize::try_from((at_millis - start_millis) / HOUR_MILLIS).ok()?;
    let most = celsius
        .get(first..=last.min(celsius.len().saturating_sub(1)))?
        .iter()
        .copied()
        .fold(from, Celsius::max);
    Some((most - now).max(Celsius::ZERO))
}
