//! Autumn coloring of deciduous trees on a mountain.
//!
//! Leaves change color as the green chlorophyll breaks down and shows the yellow (carotenoids)
//! hidden beneath; trees that turn red also make new red pigment (anthocyanins); at last the cells
//! die and the leaves turn brown and fall (Wikipedia, "Autumn leaf color"; Lee et al. 2003,
//! Ecological Research). Coloring is started by day length and advances with accumulated cold (a
//! chilling sum, as in Delpierre et al. 2009, Agricultural and Forest Meteorology). In Japan,
//! leaves are said to begin to color when the daily minimum falls to 8 °C and to advance quickly at
//! 5 °C or below (a rule of thumb for Japanese maple, from Weathernews). Here, the amount by which
//! the daily minimum is below 8 °C is summed from September 1. The temperature is the normal for
//! Tsukuba, lowered by 0.65 °C for every 100 m. The daily swing is smaller toward the summit, where
//! the ground warms and cools the air less (2 °C smaller at the summit, an estimate).
//!
//! Calibration: the Japan Meteorological Agency's normal dates for maples at Mito are November 20
//! for coloring (most leaves have colored) and December 7 for leaf fall (computed back from the
//! departures in the agency's tables). The usual peak on Mount Tsukuba is from early to late
//! November (tenki.jp). `COLD_SUM`, by which the sum is divided, is chosen so that the foot (50 m)
//! reaches a stage of 0.8 on November 21. The summit (875 m) then reaches 0.5 on October 29 and 1
//! on November 5.

use crate::sky::Srgb;
use crate::sky::almanac;
use crate::sky::math::smoothstep;
use crate::sky::normals::{Normals, TSUKUBA};
use crate::sky::snowpack::usual_swing;
use koukan_util::units::Meters;

/// Number and spacing (m) of the elevation bands (the same as the snow bands, `snowpack::BANDS`).
pub const BANDS: usize = crate::sky::snowpack::BANDS;
pub const BAND_STEP: Meters = crate::sky::snowpack::BAND_STEP;

/// Day of year from which cold is summed (September 1, when shorter days start the preparation for
/// coloring). Budburst comes from the warmth summed in spring (`spring::BUD`, later at higher
/// elevations).
pub const COUNT_FROM: i32 = 244;
/// Daily minimum below which leaves color (°C).
const COLD: f32 = 8.0;
/// Accumulated cold at which the leaves are fully colored (°C·day).
const COLD_SUM: f32 = 60.0;
/// How much smaller the daily temperature swing is at the summit (875 m; °C, an estimate).
const SUMMIT_CALM: f32 = 2.0;
const SUMMIT_M: Meters = Meters(875.0);
/// Stage at which all leaves have fallen (the value through winter).
pub const BARE: f32 = 3.0;

/// Coloring stage of deciduous trees at the elevation `elevation_m` on the day of year
/// `day_of_year`, with the normal temperatures of Tsukuba. 0 is summer green and 1 is fully
/// colored; after that leaves turn brown and fall, and at [`BARE`] none are left. It is 0 from
/// budburst (`spring::BUD`) to September 1.
#[must_use]
pub fn stage(day_of_year: i32, elevation_m: Meters) -> f32 {
    let d = (day_of_year - 1).rem_euclid(365) + 1;
    if d < COUNT_FROM {
        return if super::spring::BUD.reached(d, elevation_m) {
            0.0
        } else {
            BARE
        };
    }
    cold_at(&TSUKUBA, d, elevation_m)
}

/// The autumn part of [`stage`] for a place with the normal temperatures `normals`: the stage at
/// the elevation `elevation_m` from the cold summed since September 1. 0 before September.
#[must_use]
pub fn cold_at(normals: &Normals, day_of_year: i32, elevation_m: Meters) -> f32 {
    cold_with(normals, day_of_year, elevation_m, |_| 0.0)
}

/// [`cold_at`] with a departure from normal `anomaly` (day of year → °C) added to each day's
/// temperature.
#[must_use]
pub fn cold_with(normals: &Normals, day_of_year: i32, elevation_m: Meters, anomaly: impl Fn(i32) -> f32) -> f32 {
    let calm = SUMMIT_CALM * (elevation_m / SUMMIT_M).clamp(0.0, 1.0);
    let mut sum = 0.0;
    for day in COUNT_FROM..=day_of_year.min(365) {
        let month = almanac::month_of(day.unsigned_abs());
        let low = normals.daily_mean_at(day, elevation_m).0 + anomaly(day) - (usual_swing(month) - calm);
        sum += (COLD - low).max(0.0);
    }
    (sum / COLD_SUM).min(BARE)
}

/// Day of year on which the coloring at the elevation `elevation_m` reaches `stage`, with the
/// normal temperatures `normals` (December 31 if it is not reached).
#[must_use]
pub fn day_in(normals: &Normals, stage: f32, elevation_m: Meters) -> i32 {
    (COUNT_FROM..=365)
        .find(|&d| cold_at(normals, d, elevation_m) >= stage)
        .unwrap_or(365)
}

/// Stage at which most leaves have colored (the coloring date of the Japan Meteorological Agency;
/// set to match November 20 at Mito).
pub const COLOURED: f32 = 0.8;

/// Elevation taken for lowland trees (m), that of the weather station at Tsukuba. Urban warming is
/// not included.
pub const LOWLAND_M: Meters = Meters(25.0);

/// Coloring stage, as [`stage`], of deciduous trees at the lowland elevation [`LOWLAND_M`] on the
/// day of year `day_of_year` (1 to 366). A table for the whole year is built once, so the sum from
/// September is not repeated at every call.
#[must_use]
pub fn lowland(day_of_year: i32) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 367]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| std::array::from_fn(|i| stage(i32::try_from(i).unwrap_or(1).max(1), LOWLAND_M)));
    table[usize::try_from(day_of_year.clamp(1, 366)).unwrap_or(1)]
}

/// Coloring stage of each band (0, 125, …, 875 m).
#[must_use]
pub fn bands(day_of_year: i32) -> [f32; BANDS] {
    std::array::from_fn(|i| {
        let h = f32::from(u8::try_from(i).unwrap_or(0)) * BAND_STEP;
        stage(day_of_year, h)
    })
}

/// State of the leaves at a coloring stage: the fraction of chlorophyll lost (0 to 1), the fraction
/// turned brown and the fraction fallen. Browning and falling are fitted to the 17 days at Mito
/// from the coloring date (stage 0.8) to the leaf-fall date (most leaves have fallen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub colour: f32,
    pub brown: f32,
    pub fallen: f32,
}

impl Turn {
    #[must_use]
    pub fn of(stage: f32) -> Self {
        Self {
            colour: stage.clamp(0.0, 1.0),
            brown: smoothstep(BROWN.0, BROWN.1, stage),
            fallen: smoothstep(FALL.0, FALL.1, stage),
        }
    }
}

/// Stages between which leaves turn brown, and between which they fall.
pub const BROWN: (f32, f32) = (1.2, 2.0);
pub const FALL: (f32, f32) = (1.4, 2.4);

/// Pigment colors (sRGB): the yellow of carotenoids, the red of anthocyanins and the brown of dead
/// leaves. Chosen by eye, not measured from leaves.
pub const YELLOW: Srgb = Srgb::new(0.675, 0.573, 0.361);
pub const RED: Srgb = Srgb::new(0.737, 0.243, 0.196);
pub const BROWN_LEAF: Srgb = Srgb::new(0.573, 0.361, 0.243);

/// Fraction of trees that turn red, by forest type (estimates): foothill woods of oaks such as
/// *Quercus serrata*, which turn from yellow to brown, mixed with cherry, maple, lacquer and sumac
/// trees; and summit woods of beech, which turn from yellow to brown, with hornbeams (*Carpinus
/// laxiflora*) that turn red. The main trees that color on Mount Tsukuba are oaks, beeches, maples
/// and ivy (tenki.jp). In photographs taken from the south foot (Tsukuba Tourism and Convention
/// Association, Walkerplus), the foothill woods are a patchwork of orange, yellow and red, and the
/// summit is reddish brown.
pub const RED_SHARE: [f32; 2] = [0.3, 0.08];
