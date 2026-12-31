//! Fog.
//!
//! - Radiation fog ([`radiation`]): on a clear, calm night the ground loses heat, and the moist air near it
//!   cools to the dew point. The fog forms between midnight and morning and clears once the sun warms the
//!   ground. Cloud stops the heat loss and wind stirs the cold air, so either one prevents it. When the
//!   weather itself is reported as fog, the strength is 1. The caller decides the season, which depends on
//!   how moist the ground is.
//! - Fog layer ([`layer`]): fog from the ground to the top `top`, with extinction `density` (1/m).
//!   Meteorological visibility is V = 3 / σ (Koschmieder), and fog is defined as V < 1 km (Japan
//!   Meteorological Agency). Dense radiation fog has 100 to 200 m. It is some tens of metres to about 200 m
//!   thick (fully developed fog in the Cardington observations of Roach et al. 1976 was around 100 m; Price
//!   2011). Droplets are sparse near the top, so the density falls to 0 over the top [`TAPER`] share of the
//!   layer, which avoids a sharp upper edge.
//! - Optical depth ([`Fog::depth`]): extinction summed along a view ray from the ground. Air nearer than
//!   the start of the fog (such as a lake shore) is taken as clear, because radiation fog in autumn and
//!   winter forms over cold land and rarely over warmer water.

use crate::sky::math::smoothstep;
use koukan_util::units::{Celsius, Degrees, Meters, MetersPerSecond, Share};

/// Solar elevation at which radiation fog starts to clear and is gone (degrees).
const SUN: (f32, f32) = (4.0, 14.0);
/// Cooling since the previous afternoon (°C) at which fog starts and is fully formed. Clear, calm nights
/// cool by 10 °C or more, which brings moist air near the ground to its dew point.
const COOLED: (Celsius, Celsius) = (Celsius(8.0), Celsius(13.0));
/// Wind that disperses the fog (10 m above ground, m/s), and the cloud cover that prevents it by stopping
/// the heat loss.
const CALM: (MetersPerSecond, MetersPerSecond) = (MetersPerSecond(2.0), MetersPerSecond(4.0));
const CLOUD: (f32, f32) = (0.3, 0.6);

/// Night-time conditions that decide whether radiation fog forms.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Night {
    /// Whether the weather is reported as fog. The strength is then 1 whatever the other values.
    pub foggy: bool,
    /// Temperature drop since the previous afternoon (°C). `None` if unknown, which gives no fog.
    pub cooled: Option<Celsius>,
    /// Whether it is the season for fog (decided by the caller for the place).
    pub in_season: bool,
    /// Whether it is raining.
    pub rain: bool,
    /// Local clock time.
    pub clock: koukan_util::units::ClockTime,
    /// Solar elevation.
    pub sun_elevation: Degrees,
    /// Wind 10 m above ground (m/s).
    pub wind: MetersPerSecond,
    /// Cloud cover.
    pub cloud: Share,
}

/// Strength of radiation fog. It is 1 when the weather is reported as fog.
#[must_use]
pub fn radiation(air: &Night) -> Share {
    if air.foggy {
        return Share::FULL;
    }
    let Some(cooled) = air.cooled else { return Share::NONE };
    if !air.in_season || air.rain {
        return Share::NONE;
    }
    // From midnight to morning only, not in the afternoon or evening. It clears as the sun warms the ground
    let night = if air.clock.hours() < 12.0 { 1.0 } else { 0.0 };
    let dawn = 1.0 - smoothstep(SUN.0, SUN.1, air.sun_elevation.0);
    let calm = 1.0 - smoothstep(CALM.0, CALM.1, air.wind);
    let clear = 1.0 - smoothstep(CLOUD.0, CLOUD.1, air.cloud.get());
    Share::new(smoothstep(COOLED.0, COOLED.1, cooled) * dawn * night * calm * clear)
}

/// Visibility (m) and thickness (m) at the thin and dense ends of the strength range.
pub const SEEN_M: (Meters, Meters) = (Meters(1000.0), Meters(200.0));
pub const TOP_M: (Meters, Meters) = (Meters(40.0), Meters(140.0));
/// Share of the layer, below the top, over which the fog thins out.
pub const TAPER: f32 = 0.4;
/// Converts visibility to extinction (Koschmieder, for a contrast of 5%).
const KOSCHMIEDER: f32 = crate::sky::atmosphere::KOSCHMIEDER;

/// A fog layer from the ground to the top `top` (m), with extinction `density` (1/m) inside.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fog {
    pub density: f32,
    pub top: Meters,
}

/// The fog layer for a strength. 0 gives no fog (zero extinction); higher values give lower visibility and
/// a thicker layer. The extinction is also multiplied by the strength, so that fog appears and clears
/// smoothly.
#[must_use]
pub fn layer(strength: Share) -> Fog {
    let s = strength.get();
    if s <= 0.0 {
        return Fog::default();
    }
    // Visibility shrinks on a logarithmic scale, by equal ratios from thin to dense fog
    let seen = SEEN_M.0 * (SEEN_M.1 / SEEN_M.0).powf(s);
    Fog {
        density: s * KOSCHMIEDER / seen.0,
        top: TOP_M.0 + (TOP_M.1 - TOP_M.0) * s,
    }
}

impl Fog {
    /// Extinction summed from height 0 to the height `z` (m), without unit. In the top [`TAPER`] share of
    /// the layer the density falls linearly to 0.
    #[must_use]
    pub fn column(self, z: Meters) -> f32 {
        let z = z.0;
        let h = self.top.0.max(1e-3);
        let core = (1.0 - TAPER) * h;
        let z = z.clamp(0.0, h);
        let thin = (z - core).max(0.0);
        self.density * (z.min(core) + thin - thin * thin / (2.0 * TAPER * h))
    }

    /// Optical depth for an eye at ground level looking along an elevation whose tangent is `slope` (up is
    /// positive, straight up is infinite), from the start of the fog `from` (m) to `to` (m, infinite for the
    /// sky). Both are horizontal distances, and the extinction is summed along the ray, which is longer. Level
    /// and downward rays are taken to stay in the dense part below the taper, which assumes that the eye is far
    /// lower than the fog top. For such rays an infinite `to` gives an infinite depth. The layer is flat and the
    /// same everywhere, so the curve of the Earth is left out.
    #[must_use]
    pub fn depth(self, slope: f32, from: Meters, to: Meters) -> f32 {
        let (from, to) = (from.0, to.0);
        if self.density <= 0.0 || to <= from {
            return 0.0;
        }
        // Straight up, the slope is infinite, and 0 × ∞ is not a number
        let slope = slope.clamp(f32::MIN, f32::MAX);
        if slope <= 1e-6 {
            return self.density * (to - from) * slope.hypot(1.0);
        }
        (self.column(Meters(to * slope)) - self.column(Meters(from * slope))) * slope.recip().hypot(1.0)
    }
}
