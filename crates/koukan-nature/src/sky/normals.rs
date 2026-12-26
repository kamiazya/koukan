//! Climatological normals of air temperature for a place, used to derive its seasons. The monthly means are
//! normals of the Japan Meteorological Agency (1991 to 2020). They are placed on the 15th of each month and
//! interpolated linearly.

use crate::sky::snowpack::{LAPSE, USUAL_MEAN, usual_swing};
use koukan_util::units::{Celsius, Meters};

/// Normal monthly mean temperatures at a station (°C, from January), and the height of the station (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Normals {
    pub mean: [f32; 12],
    pub station_m: Meters,
}

/// Tsukuba (Tateno), Japan, a lowland station. Heights are counted from sea level without subtracting the
/// station height of 25 m, because thresholds elsewhere in this crate were tuned that way.
pub const TSUKUBA: Normals = Normals {
    mean: USUAL_MEAN,
    station_m: Meters(0.0),
};

impl Normals {
    /// Daily mean temperature (°C) at the station height for the day of the year `day_of_year` (1 to 365).
    /// Day 366 is treated as day 1.
    #[must_use]
    pub fn daily_mean(&self, day_of_year: i32) -> Celsius {
        // Day of the year of the 15th of each month
        const MID: [i32; 12] = [15, 46, 74, 105, 135, 166, 196, 227, 258, 288, 319, 349];
        let d = (day_of_year - 1).rem_euclid(365) + 1;
        let i = MID.iter().rposition(|&m| m <= d).unwrap_or(11);
        let j = (i + 1) % 12;
        let from = MID[i];
        let span = (MID[j] - from).rem_euclid(365);
        let at = (d - from).rem_euclid(365);
        // At most 365 days, which fits in i16
        let days = |n: i32| f32::from(i16::try_from(n).unwrap_or(0));
        let t = days(at) / days(span).max(1.0);
        Celsius(self.mean[i] + (self.mean[j] - self.mean[i]) * t)
    }

    /// Daily mean temperature (°C) at the height `elevation_m`: 0.65 °C lower per 100 m above the station.
    #[must_use]
    pub fn daily_mean_at(&self, day_of_year: i32, elevation_m: Meters) -> Celsius {
        Celsius(self.daily_mean(day_of_year).0 - LAPSE * (elevation_m - self.station_m).0)
    }

    /// Air temperature (°C) at the station height in the month `month` at the time `at`: the monthly mean
    /// plus a daily cycle that peaks at 14:00.
    #[must_use]
    pub fn temp(&self, month: u8, at: koukan_util::units::ClockTime) -> Celsius {
        let hour = at.hours();
        let m = usize::from(month.clamp(1, 12) - 1);
        Celsius(self.mean[m] + usual_swing(month) * ((hour - 14.0) / 24.0 * std::f32::consts::TAU).cos())
    }
}
