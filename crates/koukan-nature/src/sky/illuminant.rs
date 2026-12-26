//! Colour of the light that reaches the ground outdoors in twilight. As the sun gets low, the light on the
//! ground turns bluer, not redder. Most of the light on a level surface comes from the sky: near sunset the
//! low red sun only grazes the ground, and skylight stays blue after sunset because it has passed a long
//! way through the Chappuis band of ozone, which absorbs green to red. It is bluest in nautical twilight
//! (−12° to −6°) and returns to the grey of night by the end of astronomical twilight (−18°). The warmth of
//! a sunset is the colour of surfaces that face the sun, not of the ground as a whole.
//!
//! Source: Spitschan, Aguirre, Brainard, Sweeney, "Variation of outdoor illumination as a function of solar
//! elevation and light pollution", Scientific Reports 6:26756 (2016). They fitted the spectral irradiance
//! on a level surface at Cherry Springs (Pennsylvania, USA, little light pollution) with the three CIE
//! daylight basis functions plus three twilight ones (CIE+3R). The table here takes their weights
//! (supplementary tables S4 and S6, averages per 2° of solar elevation), converts them with the CIE 1931
//! colour matching functions to XYZ and linear sRGB, and scales them to luminance 1 (Rec. 709), computed
//! with the Python package colour-science. The chromaticity is x 0.279, y 0.296 at 0° (correlated colour
//! temperature about 9,700 K) and bluest at −10° with 0.215, 0.226. Daytime (around 20°) is 6,200 K.

use crate::sky::Rgb;
use koukan_util::units::Degrees;

/// Colour of the light on the ground by solar elevation in degrees (linear sRGB, luminance 1). Data below
/// −16° is left out because light pollution, airglow and moonlight are mixed in (4,300 to 5,300 K at −18°).
pub const TABLE: [(f32, [f32; 3]); 19] = [
    (-16.0, [0.906, 0.978, 1.495]),
    (-14.0, [0.474, 1.026, 2.290]),
    (-12.0, [0.340, 1.048, 2.467]),
    (-10.0, [0.3182, 1.055, 2.460]),
    (-8.0, [0.418, 1.047, 2.251]),
    (-6.0, [0.567, 1.037, 1.906]),
    (-4.0, [0.697, 1.028, 1.616]),
    (-2.0, [0.764, 1.023, 1.466]),
    (0.0, [0.809, 1.020, 1.367]),
    (2.0, [0.855, 1.015, 1.278]),
    (4.0, [0.890, 1.014, 1.190]),
    (6.0, [0.941, 1.005, 1.125]),
    (8.0, [1.019, 0.993, 1.015]),
    (10.0, [1.037, 0.991, 0.978]),
    (12.0, [1.061, 0.989, 0.931]),
    (14.0, [1.097, 0.981, 0.898]),
    (16.0, [1.097, 0.984, 0.873]),
    (18.0, [1.065, 0.992, 0.887]),
    (20.0, [1.025, 0.997, 0.957]),
];

/// Solar elevations at which the colour starts and finishes returning to the white of night (degrees).
const NIGHT_FROM: Degrees = Degrees(-12.0);
const NIGHT_WHITE: Degrees = Degrees(-20.0);

/// Daytime colour (average of the table from 10° to 20°). [`tint`] treats it as white.
const DAY: [f32; 3] = [1.062, 0.990, 0.920];

/// Colour of the light on the ground at the solar elevation `sun_el`, relative to the daytime colour
/// (luminance is about 1). It is white from 20° up and from −20° down, and close to white between 10° and
/// 20°. Multiply it with a daylight colour that was chosen as white.
#[must_use]
pub fn tint(sun_el: Degrees) -> Rgb {
    let rel = |c: [f32; 3]| Rgb::new(c[0] / DAY[0], c[1] / DAY[1], c[2] / DAY[2]);
    let white = Rgb::new(1.0, 1.0, 1.0);
    let (first, last) = (TABLE[0], TABLE[TABLE.len() - 1]);
    if sun_el < NIGHT_FROM {
        // Return smoothly to the white of night from −12° to −20°. The table at −14° and −16° already
        // contains light pollution and airglow, and a transition over only 2° would change the colour too
        // abruptly
        let t = crate::sky::math::smoothstep(NIGHT_FROM, NIGHT_WHITE, sun_el);
        return rel(at(sun_el.max(Degrees(first.0)))).mix(white, t);
    }
    if sun_el >= Degrees(10.0) {
        let t = ((sun_el - Degrees(10.0)) / Degrees(last.0 - 10.0)).clamp(0.0, 1.0);
        return rel(at(Degrees(10.0))).mix(white, t);
    }
    rel(at(sun_el))
}

/// Reads the table at the solar elevation `sun_el` with linear interpolation. It is clamped at both ends.
fn at(sun_el: Degrees) -> [f32; 3] {
    let sun_el = sun_el.0;
    let i = TABLE
        .iter()
        .rposition(|(e, _)| *e <= sun_el)
        .unwrap_or(0)
        .min(TABLE.len() - 2);
    let ((e0, c0), (e1, c1)) = (TABLE[i], TABLE[i + 1]);
    let t = ((sun_el - e0) / (e1 - e0)).clamp(0.0, 1.0);
    [0, 1, 2].map(|k| c0[k] + (c1[k] - c0[k]) * t)
}
