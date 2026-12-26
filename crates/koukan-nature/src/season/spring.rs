//! Accumulated warmth in spring. After winter dormancy ends, budburst, flowering and the emergence
//! of fireflies advance with accumulated warmth (growing degree days: the amount by which the daily
//! mean temperature exceeds the base temperature [`BASE`], summed from February 1). This is the
//! form of models that forecast cherry blossom and the budburst of deciduous trees (Cannell & Smith
//! 1983, Aono 1993 and others). The temperature is the normal for Tsukuba, lowered by 0.65 °C for
//! every 100 m, as in [`super::foliage`].
//!
//! The threshold of each event is chosen so that at the lowland elevation (`foliage::LOWLAND_M`) it
//! falls on the normal date observed at Mito by the Japan Meteorological Agency (means for 1991 to
//! 2020, computed from the CSV files of the agency's long-term tables, `sakura/data/ruinenchi`).
//! With normal temperatures the lowland date is therefore the observed one, and the formula matters
//! for the delay with elevation and for years that depart from normal. Events without observations
//! are marked as estimates.

use crate::sky::normals::{Normals, TSUKUBA};
use koukan_util::units::Meters;

/// Base temperature (°C), and the day of year from which warmth is summed (February 1; dormancy is
/// taken to end by the end of January).
pub const BASE: f32 = 5.0;
pub const FROM: i32 = 32;

/// Accumulated warmth (°C·day) up to the day of year `day_of_year` at the elevation `elevation_m`,
/// with the normal temperatures of Tsukuba. 0 before February; from September on, the value of the
/// end of August.
#[must_use]
pub fn warmth(day_of_year: i32, elevation_m: Meters) -> f32 {
    warmth_at(&TSUKUBA, day_of_year, elevation_m)
}

/// [`warmth`] for a place with the normal temperatures `normals`.
#[must_use]
pub fn warmth_at(normals: &Normals, day_of_year: i32, elevation_m: Meters) -> f32 {
    warmth_with(normals, day_of_year, elevation_m, |_| 0.0)
}

/// [`warmth_at`] with a departure from normal `anomaly` (day of year → °C) added to each day's
/// temperature.
#[must_use]
pub fn warmth_with(normals: &Normals, day_of_year: i32, elevation_m: Meters, anomaly: impl Fn(i32) -> f32) -> f32 {
    let d = ((day_of_year - 1).rem_euclid(365) + 1).min(LAST);
    (FROM..=d)
        .map(|day| (normals.daily_mean_at(day, elevation_m).0 + anomaly(day) - BASE).max(0.0))
        .sum()
}

/// How strongly the budburst of beech responds to temperature differences, relative to this
/// formula. Beech depends more on day length and is delayed less by elevation. In woods at
/// different elevations in the Pyrenees, budburst was 34 days later per 1000 m for oak (7.5 days
/// per °C) and 11 days for beech (2.1 days per °C) (Vitasse et al. 2009, Agricultural and Forest
/// Meteorology 149; European beech and sessile oak; Japanese beech and oak are assumed to be alike,
/// an estimate). This formula delays budburst by about 40 days per 1000 m, close to the oak, so for
/// beech the height above the station is multiplied by 2.1 / 7.5. Beech at the summit of Mount
/// Tsukuba opens its buds in late April; without the factor the formula gives May 18.
pub const BEECH_SENSITIVITY: f32 = 0.28;

/// Elevation (m) to put into the budburst formula for beech at the elevation `elevation_m`, for a
/// place with the normal temperatures `normals`.
#[must_use]
pub fn beech_elevation(normals: &Normals, elevation_m: Meters) -> Meters {
    normals.station_m + (elevation_m - normals.station_m) * BEECH_SENSITIVITY
}

/// Last day of year that is summed (August 31).
pub const LAST: i32 = 243;

/// Accumulated warmth in the lowland (a table for the whole year is built once).
#[must_use]
pub fn lowland(day_of_year: i32) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 367]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|i| warmth(i32::try_from(i).unwrap_or(1).max(1), super::foliage::LOWLAND_M))
    });
    table[usize::try_from(day_of_year.clamp(1, 366)).unwrap_or(1)]
}

/// How far the leaves of deciduous trees at the elevation `elevation_m` have opened: 0 is a bare
/// twig before budburst, [`LEAFING_OPEN`] is a fully opened young leaf (from [`BUD`] to
/// [`LEAFED`]), and [`LEAFING_DEEP`] is the deep green of summer ([`DEEP_GREEN`]). Higher places
/// are later.
#[must_use]
pub fn leafing(day_of_year: i32, elevation_m: Meters) -> f32 {
    let w = warmth(day_of_year, elevation_m);
    let (bud, leafed, deep) = (BUD.sum(), LEAFED.sum(), DEEP_GREEN.sum());
    if w < leafed {
        LEAFING_OPEN * ((w - bud) / (leafed - bud)).max(0.0)
    } else {
        LEAFING_OPEN + (LEAFING_DEEP - LEAFING_OPEN) * ((w - leafed) / (deep - leafed)).min(1.0)
    }
}

/// Progress toward budburst (0 to 1; accumulated warmth ÷ the budburst threshold). Buds swell, and
/// dead leaves still on the twigs of oak and beech fall before budburst.
#[must_use]
pub fn swelling(day_of_year: i32, elevation_m: Meters) -> f32 {
    (warmth(day_of_year, elevation_m) / BUD.sum()).clamp(0.0, 1.0)
}

/// Values of [`leafing`] for fully opened young leaves and for the deep green of summer.
pub const LEAFING_OPEN: f32 = 1.0;
pub const LEAFING_DEEP: f32 = 2.0;

/// An event in spring, given by the day of year on which it happens in the lowland (an observed
/// normal date or an estimate). Its threshold is the lowland warmth accumulated by that day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Phase {
    pub lowland_day: i32,
}

impl Phase {
    /// The threshold (°C·day).
    #[must_use]
    pub fn sum(self) -> f32 {
        lowland(self.lowland_day)
    }

    /// Whether the event has happened by the day of year `day_of_year` at the elevation
    /// `elevation_m`.
    #[must_use]
    pub fn reached(self, day_of_year: i32, elevation_m: Meters) -> bool {
        warmth(day_of_year, elevation_m) >= self.sum()
    }

    /// Day of year of the event at the elevation `elevation_m` (September 1 if it is not reached by
    /// the end of August).
    #[must_use]
    pub fn day_at(self, elevation_m: Meters) -> i32 {
        self.day_in(&TSUKUBA, elevation_m)
    }

    /// [`Self::day_at`] for a place with the normal temperatures `normals`.
    #[must_use]
    pub fn day_in(self, normals: &Normals, elevation_m: Meters) -> i32 {
        let sum = self.sum();
        (FROM..=LAST)
            .find(|&d| warmth_at(normals, d, elevation_m) >= sum)
            .unwrap_or(LAST + 1)
    }
}

/// Budburst of deciduous trees (ginkgo; normal date at Mito, April 13). Maples are assumed to be
/// alike (an estimate).
pub const BUD: Phase = Phase { lowland_day: 103 };
/// Leaves fully open (an estimate: 25 days after budburst; ginkgo and maple leaves open in 3 to 4
/// weeks).
pub const LEAFED: Phase = Phase { lowland_day: 128 };
/// Young leaves have turned the deep green of summer (an estimate: 40 days after budburst).
pub const DEEP_GREEN: Phase = Phase { lowland_day: 143 };
/// Cherry trees in full bloom (normal date at Mito, April 6).
pub const CHERRY: Phase = Phase { lowland_day: 96 };
/// First flowers of hydrangea (normal date at Mito, June 21).
pub const HYDRANGEA: Phase = Phase { lowland_day: 172 };
/// First fireflies seen (the Genji firefly, *Luciola cruciata*; normal date at Mito, June 7, from
/// the 10 years of records up to 2003 within 1991 to 2020).
pub const FIREFLY: Phase = Phase { lowland_day: 158 };
