//! Crepuscular rays: air in which sunlit parts and cloud shadows lie side by side scatters light towards
//! the eye. It is the same effect as shafts of light under water, but the shadows come from clouds and the
//! Earth instead of surface waves. Rays are clearest with a low sun (forward peak of the phase function and
//! a long path through the layer), slight haze and broken cloud. They are hardly visible with the sun
//! overhead, under overcast or in very clear air (Lynch and Livingston, "Color and Light in Nature", 2nd
//! edition, chapter 1; atoptics.co.uk, Crepuscular rays).
//!
//! This module gives the properties of the air and the skylight that fills the shadows ([`Slab`]). A
//! renderer has to march along the view ray and sample the shadows. Low cloud with many small gaps gives
//! almost no visible rays, because clouds and gaps average out along the long path towards the sun. Clear
//! rays need one large shadow in front of a low sun, such as a big cloud mass, a cloud bank, a tall cloud
//! or a mountain.

use crate::sky::aerial;
use koukan_util::units::{Degrees, Km, Meters, Share};

/// The air that scatters crepuscular rays (extinction near the ground and aerosol share), the cloud base,
/// and the skylight in the shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Slab {
    /// Extinction of the air near the ground (1/m, green light).
    pub beta: f32,
    /// The share of it that is due to aerosol (0 to 1).
    pub aerosol: f32,
    /// Height of the cloud base (m).
    pub base: f32,
    /// Skylight on the air in shadow, relative to direct sunlight as 1, in units where the mean of the
    /// phase function is 1.
    pub fill: f32,
}

impl Slab {
    /// The layer for the visibility `visibility_km`, cloud base `base` (m), solar elevation `sun_el` and
    /// low cloud cover `cover`. Sunlit clouds also light the air in shadow: diffuse light under a cloudy
    /// sky is 2 to 3 times that of a clear one.
    #[must_use]
    pub fn of(visibility_km: Km, base: Meters, sun_el: Degrees, cover: Share) -> Self {
        Self {
            beta: aerial::extinction(visibility_km)[1],
            aerosol: aerial::aerosol_share(visibility_km).get(),
            base: base.0.max(1.0),
            fill: fill(sun_el.max(Degrees(TWILIGHT_EL))) * (1.0 + CLOUD_FILL * cover.get()),
        }
    }

    /// The four values for a shader: extinction, aerosol share, cloud base and skylight.
    #[must_use]
    pub fn uniform(&self) -> [f32; 4] {
        [self.beta, self.aerosol, self.base, self.fill]
    }
}

/// Ratio of skylight to direct sunlight on the air at the solar elevation `sun_el`, in units where the mean
/// of the phase function is 1. Skylight comes from the upper half of the sphere, so the mean over all
/// directions is taken as twice the horizontal sky irradiance E (from the direct and sky parts of
/// `aerial::light`). Elevations below 0.5° are treated as 0.5°, and the result has an upper limit of 4.
#[must_use]
pub fn fill(sun_el: Degrees) -> f32 {
    let light = aerial::light(sun_el.max(Degrees(0.5)), 0.0, crate::sky::Rgb::new(1.0, 1.0, 1.0));
    let sun = light.sun.g.max(1e-4);
    (2.0 * light.sky.g / sun).min(FILL_MAX)
}

/// Lowest solar elevation used for the skylight ratio of a slab (degrees). The high air where rays form
/// gets direct sunlight that has not crossed the dense air near the ground, so the ratio measured at the
/// ground for a very low sun does not apply.
const TWILIGHT_EL: f32 = 2.0;

/// Extra light on the air in shadow per unit of cloud cover, relative to a clear sky (the increase of
/// diffuse light with cloud in Calbó et al. 2005).
const CLOUD_FILL: f32 = 2.0;

/// Upper limit on the skylight ratio, for a sun just above the horizon when hardly any direct light
/// arrives.
const FILL_MAX: f32 = 4.0;

/// Default height of the cloud base (m), typical of low cloud (stratocumulus and cumulus).
pub const CLOUD_BASE: Meters = Meters(1300.0);
