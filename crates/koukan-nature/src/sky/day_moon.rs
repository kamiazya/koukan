//! The moon in daytime. The moon is often up during the day, and the luminance of its surface adds to the
//! blue sky in that direction, so it looks like a pale white disc. The moon is behind the atmosphere, so
//! the light of the sky in front of it (its blue tint) and clouds lie over it.
//!
//! Luminance of the moon: the full-moon illuminance of 0.32 lx, with the same phase formula and extinction
//! as `sky_light::moon`, divided by the solid angle of the moon and the illuminated fraction (about 5000
//! cd/m² at full moon). Luminance of the sky: the clear-sky zenith luminance Lz = ((1.376 T − 1.81) tan h +
//! 0.38) kcd/m², where T is turbidity and h is the solar elevation (Karayel et al. 1984, "Zenith luminance
//! and sky luminance distributions for daylighting calculations"). A first-quarter moon in daytime is about
//! half as bright as the zenith sky, and it stands out more as the sun gets lower and the sky darkens.

use crate::sky::air_mass;
use crate::sky::moon_shape;
use koukan_util::units::Degrees;

/// Solid angle of the moon (sr, radius 0.26°).
const MOON_SOLID_ANGLE: f32 = 6.47e-5;
/// Illuminance of the full moon on a surface facing it (lx, same as in `sky_light::moon`).
const FULL_MOON_LUX: f32 = 0.32;
/// Lower limit of the illuminated fraction, so that the division stays bounded near new moon.
const LIT_MIN: f32 = 0.02;
/// Upper limit of the solar elevation in the zenith luminance formula (degrees), because the tangent
/// diverges towards 90°.
const SUN_TOP: f32 = 80.0;

/// Ratio of the luminance of the lit part of the moon to the clear-sky zenith luminance, for the solar
/// elevation `sun_el`, lunar elevation `moon_el`, phase fraction `age` and sky turbidity `turbidity`. Zero
/// when the moon or the sun is at or below the horizon, so it does not cover the moon at night.
#[must_use]
pub fn contrast(sun_el: Degrees, moon_el: Degrees, age: f32, turbidity: f32) -> f32 {
    if moon_el <= Degrees(0.0) || sun_el <= Degrees(0.0) {
        return 0.0;
    }
    let phase = 10.0_f32.powf(
        -0.4 * {
            let alpha = (age - 0.5).abs() * 360.0;
            0.026 * alpha + 4e-9 * alpha.powi(4)
        },
    );
    let through = 10.0_f32.powf(-0.4 * 0.15 * air_mass(moon_el));
    let surface = FULL_MOON_LUX * phase * through / (MOON_SOLID_ANGLE * moon_shape::illumination(age).max(LIT_MIN));
    let zenith =
        1000.0 * ((1.376 * turbidity - 1.81).max(0.0) * sun_el.min(Degrees(SUN_TOP)).to_radians().tan() + 0.38);
    surface / zenith
}
