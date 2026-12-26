//! Patches of gusts moving over water (cat's paws).
//!
//! Where a gust raises capillary waves, the water stops mirroring the bright sky near the horizon and looks dark
//! (American Meteorological Society glossary, "cat's paw": a dark-looking patch on a lake or sea where a gust has
//! raised capillary waves). Patches move downwind with the gust and vanish soon after it passes. The caller
//! supplies the gust field and the view (`Sight`: eye height, and the distance and width of the visible water).
//!
//! A renderer maps each water pixel to a point on the surface and reads the patch strength at its downwind
//! position from [`SAMPLES`] samples; noise that moves with the wind can shape the patches. In light wind only
//! the gusts raise ripples (dark patches on calm water). In strong wind the whole surface is rippled, so gusts
//! above the mean look darker.

use crate::wind as gust;
use koukan_util::units::{Meters, MetersPerSecond};

/// Number of samples of patch strength.
pub const SAMPLES: usize = 16;
/// Height above the surface at which the wind that raises fine waves is taken.
pub const HEIGHT: Meters = Meters(0.5);
/// In strong wind, how far a gust must exceed the mean for full darkness, in standard deviations of the wind
/// speed.
const EXCESS: f32 = 1.5;

/// The view: eye height above the water (m), near and far ends of the visible water (m), and its half-width as a
/// fraction of the distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub eye: Meters,
    pub near: Meters,
    pub far: Meters,
    pub side: f32,
}

/// Gust patches: first downwind position (m, from the point below the eye) and spacing of the samples, speed at
/// which gusts move downwind (m/s), eye height (m), and patch strength at each sample (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paws {
    pub start: Meters,
    pub step: Meters,
    pub carry: MetersPerSecond,
    pub eye: Meters,
    pub strength: [f32; SAMPLES],
}

/// Gust patches on the water visible from `sight` in a wind of `u10` (m/s at 10 m) that blows toward `downwind`
/// (rad from the viewing direction; 0 is away from the viewer, positive to the right). `speed_at` returns the
/// current wind speed (m/s at height [`HEIGHT`]) at a downwind position (m).
#[must_use]
pub fn over(u10: MetersPerSecond, downwind: f32, sight: &Sight, speed_at: impl Fn(Meters) -> MetersPerSecond) -> Paws {
    let (side, away) = downwind.sin_cos();
    // The downwind positions of the 4 corners of the visible water give the range of the samples.
    let corners = [sight.near.0, sight.far.0].map(|d| {
        [
            d * (away - sight.side * side.abs()),
            d * (away + sight.side * side.abs()),
        ]
    });
    let lo = corners.iter().flatten().copied().fold(f32::INFINITY, f32::min);
    let hi = corners.iter().flatten().copied().fold(f32::NEG_INFINITY, f32::max);
    let step = (hi - lo) / count(SAMPLES - 1);
    let u10 = u10.max(MetersPerSecond::ZERO);
    let mean = gust::mean_at(u10, HEIGHT, 0.0).0;
    let calm = 1.0 - gust::ruffle(MetersPerSecond(mean)).get();
    let spread = mean * gust::intensity(HEIGHT) * EXCESS;
    let strength = std::array::from_fn(|k| {
        let speed = speed_at(Meters(lo + step * count(k))).0;
        let stronger = ((speed - mean) / spread.max(f32::EPSILON)).clamp(0.0, 1.0);
        gust::ruffle(MetersPerSecond(speed)).get() * calm + stronger * (1.0 - calm)
    });
    Paws {
        start: Meters(lo),
        step: Meters(step),
        carry: MetersPerSecond(mean * gust::CARRY),
        eye: sight.eye,
        strength,
    }
}

/// Converts `n` to `f32` without loss of precision; values above 65535 become 65535.
fn count(n: usize) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}
