//! Stars and the Milky Way.
//!
//! The stars come from a table made from the Yale Bright Star Catalogue (`stars.bin`, about 8400 stars
//! brighter than magnitude 6.5). The sky is rotated by place and sidereal time.
//!
//! - [`star_map`]: an image on a grid of right ascension and declination with at most one star per cell,
//!   brighter stars first. A renderer converts a view direction to equatorial coordinates, reads the cell
//!   and draws the star.
//! - [`milky_way`]: brightness of the Milky Way as a band along the galactic plane. It is brightest around
//!   the centre in Sagittarius and Scorpius, with a dark rift from Cygnus to Sagittarius.
//! - [`equatorial_from_scene`]: the rotation from scene directions (x west, y up, z north) to equatorial
//!   coordinates.

use koukan_util::units::{Degrees, Share};
use std::f32::consts::{FRAC_PI_2, TAU};

const TABLE: &[u8] = include_bytes!("stars.bin");
const RECORD: usize = 6;

/// One star: right ascension and declination (J2000, radians), V magnitude, and colour index B−V.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Star {
    pub ra: f32,
    pub dec: f32,
    pub magnitude: f32,
    pub color: f32,
}

/// The star table, brightest first.
pub fn catalogue() -> impl Iterator<Item = Star> {
    TABLE.as_chunks::<RECORD>().0.iter().map(|r| Star {
        ra: f32::from(u16::from_le_bytes([r[0], r[1]])) / 65536.0 * TAU,
        dec: f32::from(i16::from_le_bytes([r[2], r[3]])) / 32767.0 * FRAC_PI_2,
        magnitude: f32::from(r[4]) / 25.0 - 1.5,
        color: f32::from(i8::from_le_bytes([r[5]])) / 50.0,
    })
}

/// Faintest and brightest magnitude that the map can hold (blue channel 0 and 255).
pub const MAP_FAINT: f32 = 6.5;
pub const MAP_BRIGHT: f32 = -1.5;
/// Range of B−V in the alpha channel of the map (0 is bluish −0.4 and 255 is red 2.0).
pub const MAP_BLUE: f32 = -0.4;
pub const MAP_RED: f32 = 2.0;

/// Converts a value from 0 to 1 to 0 to 255 (one image channel). Values outside the range are clamped.
#[must_use]
pub fn unorm8(x: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped and rounded to 0..=255 before the cast"
    )]
    let b = (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    b
}

/// A `width` × `height` RGBA8 image over right ascension (horizontal, one turn eastwards from 0) and
/// declination (vertical, north pole at the top), with at most one star per cell. R and G hold the position
/// inside the cell, B the brightness (magnitudes [`MAP_BRIGHT`] to [`MAP_FAINT`] as 255 to 1, 0 for no
/// star) and A the colour (B−V). If two stars fall into one cell, the brighter one is kept, because the
/// table is sorted by brightness. Cells are found with the integers stored in the table. `width` and
/// `height` must be greater than 0.
#[must_use]
pub fn star_map(width: usize, height: usize) -> Vec<u8> {
    const TURN: usize = 65_536;
    const POLES: usize = 65_534;
    let mut map = vec![0u8; width * height * 4];
    let frac = |fixed: usize, whole: usize| u8::try_from(fixed % whole * 256 / whole).unwrap_or(u8::MAX);
    for r in TABLE.as_chunks::<RECORD>().0 {
        let ra = usize::from(u16::from_le_bytes([r[0], r[1]])) * width;
        // Angle from the north pole (0 to 65534)
        let polar = usize::try_from(32_767 - i32::from(i16::from_le_bytes([r[2], r[3]]))).unwrap_or(0) * height;
        let (cx, cy) = ((ra / TURN).min(width - 1), (polar / POLES).min(height - 1));
        let at = (cy * width + cx) * 4;
        if map[at + 2] != 0 {
            continue;
        }
        let magnitude = f32::from(r[4]) / 25.0 - 1.5;
        let color = f32::from(i8::from_le_bytes([r[5]])) / 50.0;
        map[at] = frac(ra, TURN);
        map[at + 1] = frac(polar, POLES);
        map[at + 2] = unorm8(1.0 - (magnitude - MAP_BRIGHT) / (MAP_FAINT - MAP_BRIGHT)).max(1);
        map[at + 3] = unorm8((color - MAP_BLUE) / (MAP_RED - MAP_BLUE));
    }
    map
}

/// Converts the blue channel of the map back to a magnitude. A value of 0 means "no star" in the map, so
/// check for it first.
#[must_use]
pub fn map_magnitude(b: u8) -> f32 {
    MAP_FAINT - f32::from(b) / 255.0 * (MAP_FAINT - MAP_BRIGHT)
}

/// Converts equatorial coordinates (J2000) to galactic longitude l and latitude b (radians).
#[must_use]
pub fn galactic(ra: f32, dec: f32) -> (f32, f32) {
    // Rotation from J2000 to galactic coordinates (Hipparcos definition)
    const T: [[f32; 3]; 3] = [
        [-0.054_875_56, -0.873_437_1, -0.483_835],
        [0.494_109_43, -0.444_829_6, 0.746_982_2],
        [-0.867_666_1, -0.198_076_4, 0.455_983_8],
    ];
    let e = [dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin()];
    let g: [f32; 3] = T.map(|row| row[0] * e[0] + row[1] * e[1] + row[2] * e[2]);
    (g[1].atan2(g[0]).rem_euclid(TAU), g[2].clamp(-1.0, 1.0).asin())
}

fn bump(x: f32, at: f32, width: f32) -> f32 {
    let d = crate::sky::math::wrap_angle(x - at);
    (-(d / width) * (d / width)).exp()
}

/// Brightness of the Milky Way (0 to 1, brightest around the centre in Sagittarius). It is a band along the
/// galactic plane that is brighter and thicker towards the centre (longitude 0) and faint on the opposite
/// side (around Auriga). The region around Cygnus (longitude 80°) is also bright. A dark rift (dark
/// nebulae) runs from Cygnus to Sagittarius slightly north of the plane.
#[must_use]
pub fn milky_way(ra: f32, dec: f32) -> f32 {
    let (l, b) = galactic(ra, dec);
    let center = bump(l, 0.0, 0.6);
    let cygnus = bump(l, 80f32.to_radians(), 0.35);
    // Thickness of the band in latitude: thicker around the centre
    let thick = (6.0 + 10.0 * center).to_radians();
    let band = (-(b / thick) * (b / thick)).exp();
    let bulge = center * (-(b / 0.18) * (b / 0.18)).exp();
    let strength = 0.25 + 0.45 * center + 0.25 * cygnus;
    // The Great Rift: a narrow dark band near latitude +2°, from about longitude −10° to 80°
    let along = bump(l, 35f32.to_radians(), 0.85);
    let rift = 1.0 - 0.75 * along * (-((b - 0.035) / 0.03) * ((b - 0.035) / 0.03)).exp();
    ((strength * band + 0.4 * bulge) * rift).min(1.0)
}

/// Rotation (by rows) from scene directions (x west, y up, z north) to equatorial coordinates (x towards
/// the vernal equinox, z towards the north pole). `latitude` is in degrees and `sidereal` is the local
/// sidereal time in radians.
#[must_use]
pub fn equatorial_from_scene(latitude: f32, sidereal: f32) -> [[f32; 3]; 3] {
    let (sp, cp) = latitude.to_radians().sin_cos();
    let (sl, cl) = sidereal.sin_cos();
    // Hour-angle coordinates (cosδ cosH, cosδ sinH, sinδ) to the scene: west = cosδ sinH, up = cosφ cosδ
    // cosH + sinφ sinδ, north = −sinφ cosδ cosH + cosφ sinδ
    let m = [[0.0, 1.0, 0.0], [cp, 0.0, sp], [-sp, 0.0, cp]];
    // Equatorial to hour angle (H = sidereal time − right ascension)
    let r = [[cl, sl, 0.0], [sl, -cl, 0.0], [0.0, 0.0, 1.0]];
    // m·r maps equatorial to scene. Return its inverse (the transpose)
    let mr: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| m[i][k] * r[k][j]).sum()));
    std::array::from_fn(|i| std::array::from_fn(|j| mr[j][i]))
}

/// Right ascension and declination (radians) of the scene direction `v`, with `turn` from
/// [`equatorial_from_scene`]. `v` should have length 1.
#[must_use]
pub fn to_equatorial(turn: &[[f32; 3]; 3], v: [f32; 3]) -> (f32, f32) {
    let e: [f32; 3] = turn.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
    (e[1].atan2(e[0]).rem_euclid(TAU), e[2].clamp(-1.0, 1.0).asin())
}

/// Zenith brightness of a clear, dark, moonless night sky without light pollution (V magnitudes per square
/// arcsecond; the natural sky of Garstang 1989).
pub const DARK_SKY_MAG: f32 = 21.8;

/// Share of the moonlight illuminance (`sky_light::moon`) that becomes sky brightness, relative to the
/// ratio between starlight `sky_light::STARLIGHT` and the dark sky. It is matched so that a full moon at
/// 45° brightens the sky from 21.8 to about 18 magnitudes per square arcsecond (the moonlit sky of
/// Krisciunas and Schaefer 1991).
pub const MOON_SKY_SHARE: f32 = 0.3;

/// Extinction that dims stars near the horizon (magnitudes per air mass, visible light on a clear night).
/// The shader constant `STAR_EXTINCTION` has the same value.
pub const EXTINCTION: f32 = 0.3;

/// Magnitude of the faintest star visible to the naked eye under a sky of brightness `sky_mag` (V
/// magnitudes per square arcsecond): `7.93 − 5·log10(10^(4.316 − b/5) + 1)` from Garstang 1989 and Schaefer
/// 1990. It is about 6.5 for a dark sky of 21.8. In brighter twilight only brighter stars remain.
#[must_use]
pub fn naked_eye_limit(sky_mag: f32) -> f32 {
    7.93 - 5.0 * (10.0_f32.powf(4.316 - sky_mag / 5.0) + 1.0).log10()
}

/// Inverse of [`naked_eye_limit`]: the sky brightness (V magnitudes per square arcsecond) for the limiting
/// magnitude `limit`. Limits above 7.9 are treated as 7.9.
#[must_use]
pub fn sky_of_limit(limit: f32) -> f32 {
    let lit = (10.0_f32.powf((7.93 - limit.min(7.9)) / 5.0) - 1.0).max(1e-6);
    5.0 * (4.316 - lit.log10())
}

/// Limiting magnitude at the zenith. `base` is the limiting magnitude of the place on a clear moonless
/// night, including light pollution. The brightness of twilight (`sky_light::sun` at the solar elevation
/// `sun_el`) and of moonlight ([`MOON_SKY_SHARE`] of `sky_light::moon` for the phase fraction `moon_age`
/// and elevation `moon_el`) is added as illuminance relative to starlight. The share of light `through`
/// that passes cloud and haze dims stars by −2.5·log10 of it; at 0 the limit is so low that no star is
/// visible.
#[must_use]
pub fn limit(base: f32, sun_el: Degrees, moon_age: f32, moon_el: Degrees, through: Share) -> f32 {
    use crate::sky::sky_light;
    let own = 10.0_f32.powf(-0.4 * (sky_of_limit(base) - DARK_SKY_MAG));
    let lit = (sky_light::sun(sun_el) + MOON_SKY_SHARE * sky_light::moon(moon_age, moon_el)) / sky_light::STARLIGHT;
    let sky = DARK_SKY_MAG - 2.5 * (own + lit).log10();
    naked_eye_limit(sky) + 2.5 * through.get().max(1e-9).log10()
}

/// How much fainter a star at `elevation` looks than at the zenith, in magnitudes ([`EXTINCTION`] × (air
/// mass − 1)).
#[must_use]
pub fn dimmed(elevation: Degrees) -> f32 {
    EXTINCTION * (crate::sky::air_mass(elevation) - 1.0)
}
