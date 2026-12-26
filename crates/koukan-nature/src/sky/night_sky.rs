//! Background colour of the night sky.
//!
//! There are two sources of light:
//! - **Background light on a moonless night**: airglow (green oxygen light at 557.7 nm from 90 to 100 km,
//!   red at 630 nm from 250 km, and sodium at 589 nm) plus scattered starlight and zodiacal light. It is
//!   not blue, and photographs show it as green to ochre (Leinert et al. 1998, "The 1997 reference of
//!   diffuse night sky brightness"). To the eye it looks almost grey, because night vision does not
//!   distinguish colours.
//! - **Moonlit sky**: moonlight (reflected sunlight) scattered by the air. This is the same Rayleigh
//!   scattering as in daytime, so it looks like a dim daytime sky in the colour of moonlight: bluest at the
//!   zenith, whiter near the horizon and brighter around the moon. Moonlight is redder than sunlight
//!   because the lunar surface reflects more at longer wavelengths (colour temperature about 4100 K,
//!   against 5800 K for sunlight; Ciocca and Wang 2013, "By the light of the moon"). In long exposures the
//!   moonlit sky is blue.
//!
//! Brightness values are scene values before exposure, chosen for appearance rather than measured. The loss
//! of colour in night vision is not applied here. The shader `shaders/sky/moon_sky.wgsl` holds the same
//! colour values and must be kept in step.

use super::Rgb;
use koukan_util::units::{Degrees, Share};

/// Background light on a moonless night (linear, before exposure): the grey of airglow and starlight with a
/// little green. It has the same luminance as [`TWILIGHT_BLUE`], 0.0226.
pub const AIRGLOW: Rgb = Rgb::new(0.0215, 0.0232, 0.0212);

/// Brightness of the moonlit sky at the zenith with a full moon up (before exposure). Chosen for
/// appearance: the pale physical colour looks too dark at lower values.
pub const MOON_SKY: f32 = 0.08;

/// Colour of moonlight relative to sunlight (linear sRGB, luminance 1; approximately the ratio of black
/// bodies at 4100 K and 5800 K).
pub const MOONLIGHT_TINT: Rgb = Rgb::new(1.14, 0.98, 0.78);

/// Colour of the twilight sky in the blue hour (linear, before exposure, with the luminance of the moonless
/// background). After sunset, sunlight reaching the upper sky has passed a long way through the ozone
/// layer, where the Chappuis band absorbs orange and yellow, so the sky is blue (Hulburt 1953).
pub const TWILIGHT_BLUE: Rgb = Rgb::new(0.012, 0.022, 0.06);

/// Share of twilight left in the night-sky background at the solar elevation `sun_el`. It is 1 at
/// [`TWILIGHT_FULL`] and above, and 0 where the twilight illuminance (`sky_light::sun`, 0.4 decades per
/// degree) has dropped to starlight (`sky_light::STARLIGHT`), at about −13°, near the end of nautical
/// twilight. The mix follows the logarithm of illuminance, because the eye responds to ratios of
/// brightness.
#[must_use]
pub fn twilight(sun_el: Degrees) -> Share {
    use super::sky_light;
    let star = sky_light::STARLIGHT.log10();
    let top = sky_light::sun(Degrees(TWILIGHT_FULL)).log10();
    Share::new((sky_light::sun(sun_el).log10() - star) / (top - star))
}

/// Solar elevation at which the daytime sky model is expected to have handed over to the night-sky
/// background (degrees; the sine is −0.12).
pub const TWILIGHT_FULL: f32 = -7.0;

/// Night-sky background colour at the solar elevation `sun_el`: the grey of airglow mixed with the blue of
/// twilight by the logarithm of illuminance.
#[must_use]
pub fn ground(sun_el: Degrees) -> Rgb {
    let t = twilight(sun_el);
    AIRGLOW.zip(TWILIGHT_BLUE, |a, b| a + (b - a) * t)
}

/// The colour `hue` scaled to the luminance `luma`.
fn at_luma(hue: Rgb, luma: f32) -> Rgb {
    let l = hue.luma().max(1e-6);
    hue.map(|c| c * luma / l)
}

/// Moonlight falling on a scene, with luminance `luma` (the colour that replaces white sunlight).
#[must_use]
pub fn moonlight(luma: f32) -> Rgb {
    at_luma(MOONLIGHT_TINT, luma)
}

/// Hue of a clear daytime sky (linear). Multiplied by the colour of moonlight it gives the moonlit sky.
const DAY_SKY_HUE: Rgb = Rgb::new(0.3, 0.55, 0.95);

/// Colour of the moonlit sky with luminance `luma` (daytime sky × moonlight). A single colour for uses that
/// do not evaluate the sky model per pixel.
#[must_use]
pub fn moonlit_sky(luma: f32) -> Rgb {
    at_luma(DAY_SKY_HUE.times(MOONLIGHT_TINT), luma)
}

/// Colour of the moonlit sky with luminance 1. Same value as `MOON_SKY_HUE` in the shader.
#[must_use]
pub fn moon_sky_hue() -> Rgb {
    moonlit_sky(1.0)
}

/// Night-sky background colour at the solar elevation `sun_el`, scaled to the luminance `luma` (the colour
/// of `ground` with another brightness).
#[must_use]
pub fn ground_at(sun_el: Degrees, luma: f32) -> Rgb {
    at_luma(ground(sun_el), luma)
}

/// Zenith brightness of the moonlit sky for the moon brightness `moon`, which is higher when the moon is
/// fuller, up, and less covered by cloud.
#[must_use]
pub fn moon_sky(moon: Share) -> f32 {
    MOON_SKY * moon
}
