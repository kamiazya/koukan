//! Shadows of drifting clouds.
//!
//! A view a few meters wide is much smaller than a cloud (hundreds of meters to kilometers), so a shadow covers all
//! of it at once. Under broken clouds, the share of time in shadow is roughly the cloud cover. One cloud takes its
//! size divided by the wind speed at cloud height to pass, which is tens of seconds to minutes, and less in
//! stronger wind. The edge of the shadow passes in a few seconds. The model thresholds a non-periodic 1/f noise at
//! a level set by the cloud cover. An overcast or rainy sky casts no distinct shadows, and the mean cloud cover is
//! assumed to have dimmed the light already. A nearly cloudless sky has no shadows either.

use koukan_util::units::Share;

/// Range of cloud cover that casts shadows. Outside it there are none, and both ends fade smoothly.
const BROKEN: (f32, f32) = (0.08, 0.85);
/// Range of noise periods (seconds, in calm air), which sets how long clouds take to pass, and the slope of the
/// noise spectrum (1/f^1.5).
pub const PASSES: (f32, f32) = (300.0, 20.0);
pub const SLOPE: f32 = 1.5;
/// Softness of the shadow edge, in standard deviations of the noise (the edge passes in a few seconds).
const EDGE: f32 = 0.35;
/// Upper limit of the sunlight factor in gaps between clouds, relative to the average for the cloud cover. It
/// prevents overexposure.
const SUNNY_MOST: f32 = 1.1;
/// How much the wind speeds up the clouds, per m/s of ground wind (2 times at 5 m/s). Wind at cloud height is
/// several times the ground wind.
const WIND_PACE: f32 = 0.2;

/// How far the sky counts as broken clouds, from 0 (no shadows) to 1. It fades smoothly at both ends of the range.
fn broken(cloud: Share) -> Share {
    let cloud = cloud.get();
    Share::smoothstep(BROKEN.0, BROKEN.0 + 0.1, cloud) * Share::smoothstep(BROKEN.1 - 0.1, BROKEN.1, cloud).rest()
}

/// Speed factor of the cloud drift for a ground wind `wind` (m/s). Multiply the time at which the noise is sampled
/// by it.
#[must_use]
pub fn pace(wind: koukan_util::units::MetersPerSecond) -> f32 {
    let wind = wind.0;
    1.0 + WIND_PACE * wind.max(0.0)
}

/// Share of the sun hidden by cloud, from 0 (gap) to 1 (shadow), under cloud cover `cloud`. `drift` is the current
/// value of a 1/f noise with standard deviation 1, supplied by the caller: periods in the range [`PASSES`], slope
/// [`SLOPE`], sampled at time × [`pace`]. Returns 0 when there is too little cloud or the sky is overcast.
#[must_use]
pub fn shade(cloud: Share, drift: f32) -> Share {
    let broken = broken(cloud);
    if broken <= Share::NONE {
        return Share::NONE;
    }
    // Level at which the share of time in shadow equals the cloud cover (a logistic approximation to the quantile
    // of the standard normal distribution).
    let c = cloud.get().clamp(0.01, 0.99);
    let level = 0.55 * ((1.0 - c) / c).ln();
    broken * Share::smoothstep(level - EDGE, level + EDGE, drift)
}

/// Factor for direct sunlight under the shadow `shade` from [`shade`]. `depth` is the depth of the shadow (at 1, no
/// direct sunlight arrives in full shadow). Without the limit the time average would be about 1. Gaps are limited
/// to 1.1, so the average falls below 1 where that limit applies.
#[must_use]
pub fn sun_factor(cloud: Share, shade: Share, depth: Share) -> f32 {
    let c = cloud.get().min(0.95);
    let full = shade.rest().get() / (1.0 - c * broken(cloud));
    (1.0 + depth * (full - 1.0)).min(SUNNY_MOST)
}
