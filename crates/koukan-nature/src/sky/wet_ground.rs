//! Ground after rain. During rain, paving is completely wet and water collects in hollows and joints. After
//! it stops, the surface dries in about an hour and a half (paving in the sun looks dry after 1 to 2
//! hours). Puddles take 3 to 6 hours depending on the rain intensity: they evaporate by a few mm per day,
//! so one that is a few mm deep lasts for hours, and heavier rain leaves deeper puddles. The caller keeps
//! the time of the last rain and passes it in.

use koukan_util::units::{EpochMillis, Millis, Seconds, Share};
/// The last report of rain: its time (epoch milliseconds) and the hourly rain then (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastRain {
    pub at_millis: EpochMillis,
    pub mm: f32,
}

/// Water on the ground: wetness of the surface `damp`, and amount of water in puddles `puddles`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundWater {
    pub damp: Share,
    pub puddles: Share,
}

/// Rates per second for getting wet and for drying in [`GroundWater::eased`]. Ground looks wet within
/// seconds of steady rain. The drying rate is fast enough to follow the target, which itself changes over
/// minutes to hours, and catches up with a jump in time within about a minute.
const WET_UP: f32 = 0.2;
const WET_DOWN: f32 = 1.0 / 60.0;

impl GroundWater {
    /// Moves the current state `now` towards `target` over `dt` seconds, by at most `WET_UP` per second
    /// upwards and `WET_DOWN` per second downwards. If `now` is `None`, the result is `target`. The real
    /// drying curve is in the target that the caller passes. Meant to be called once per frame.
    #[must_use]
    pub fn eased(now: Option<Self>, target: Self, dt: Seconds) -> Self {
        let dt = dt.0;
        let Some(now) = now else { return target };
        let dt = dt.max(0.0);
        let toward = |from: Share, to: Share| {
            let (from, to) = (from.get(), to.get());
            Share::new(if to > from {
                (from + WET_UP * dt).min(to)
            } else {
                (from - WET_DOWN * dt).max(to)
            })
        };
        Self {
            damp: toward(now.damp, target.damp),
            puddles: toward(now.puddles, target.puddles),
        }
    }
}

/// Time for the surface to dry (hours).
pub const DAMP_HOURS: f32 = 1.5;
/// Rain intensity that fills puddles (mm/h), and the amount that collects even in light rain.
const FULL_MM: f32 = 4.0;
const MIN_FILL: f32 = 0.3;
/// Time for puddles to dry: hours for a shallow one (light rain), and hours added for a full one.
const SHALLOW_HOURS: f32 = 2.0;
const DEEP_HOURS: f32 = 4.0;
const MINUTE_MILLIS: Millis = Millis::MINUTE;

/// Amount of water in puddles for a rain intensity `mm` (mm/h). It is at least 0.3, even for an intensity
/// of 0.
#[must_use]
pub fn fill(mm: f32) -> Share {
    Share::new((mm.max(0.0) / FULL_MM).max(MIN_FILL))
}

/// Hours until puddles of the amount `fill` are gone.
#[must_use]
pub fn dry_hours(fill: Share) -> f32 {
    SHALLOW_HOURS + DEEP_HOURS * fill
}

/// Water on the ground at `epoch_millis`. If it is raining now, `raining` is the hourly rain (mm). `last`
/// is the last report of rain.
#[must_use]
pub fn at(epoch_millis: EpochMillis, raining: Option<f32>, last: Option<LastRain>) -> GroundWater {
    if let Some(mm) = raining {
        return GroundWater {
            damp: Share::FULL,
            puddles: fill(mm),
        };
    }
    let Some(last) = last else {
        return GroundWater::default();
    };
    // Minutes since the rain (capped at 45 days, when everything is long dry)
    let minutes = u16::try_from(((epoch_millis - last.at_millis) / MINUTE_MILLIS).clamp(0, i64::from(u16::MAX)))
        .unwrap_or(u16::MAX);
    let hours = f32::from(minutes) / 60.0;
    let full = fill(last.mm);
    GroundWater {
        damp: Share::new(1.0 - hours / DAMP_HOURS),
        puddles: full * Share::new(1.0 - hours / dry_hours(full)),
    }
}
