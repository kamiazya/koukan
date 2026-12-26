//! Antitwilight: the bands seen above the horizon opposite the sun around sunset and sunrise. From the
//! bottom up they are the horizon band (optically thick low air, grey to pink), the blue band (air in the
//! shadow of the Earth, lit by light scattered many times), the Belt of Venus (air above the shadow, lit by
//! the low red sun, pink) and the sky above (daytime blue). The upper edge of the shadow, between the blue
//! band and the Belt of Venus, rises about 8° for each degree the sun sinks. The atmosphere is thin
//! compared with the radius of the Earth, so the point where the view ray meets the shadow boundary climbs
//! quickly.
//!
//! Source: Lynch, Dearborn, Richtsmeier, "Antitwilight I: structure and optics", Applied Optics 56(19) G156
//! (2017): band heights in table 2, figure 16 (the height of the edge is nearly linear in solar elevation),
//! figure 5 (width of the blurred edge: 8° at −3°, 0.9° at 0°), section 4.A (blue is brightest from −6° to
//! −3°, red above −3°) and section 4.C (the Belt of Venus appears at −6°, is brightest at −2° and remains
//! after sunrise). For the spread in azimuth, the shadow boundary is taken as a cylinder: the edge is lower
//! away from the antisolar point and reaches the horizon at ±90°, which gives an arch.
//!
//! The shader `shaders/sky/twilight.wgsl` holds the same table and must be kept in step.

use crate::sky::math::smooth;
use koukan_util::units::{Degrees, Share};

/// Bands by solar elevation (degrees): upper edge of the shadow (top of the blue band, degrees), top of the
/// Belt of Venus (degrees), strength of the belt (0 to 1) and strength of the shadow (0 to 1). Interpolate
/// linearly between rows. From table 2 of Lynch et al.: at −6° the bottom of the blue band cannot be made
/// out; −5°: blue to 35°, belt 35 to 80°; −4°: 25°, 25 to 60°; −3°: 13°, 13 to 50°; −2°: 8°, 8 to 40°,
/// brightest; −1°: 2°, 2 to 30°; 0°: no blue, belt 0 to 25°; +1°: the belt touches the horizon.
pub const TABLE: [[f32; 5]; 10] = [
    [-8.0, 60.0, 90.0, 0.0, 0.0],
    [-6.0, 42.0, 85.0, 0.15, 0.3],
    [-5.0, 35.0, 80.0, 0.5, 0.8],
    [-4.0, 25.0, 60.0, 0.9, 1.0],
    [-3.0, 13.0, 50.0, 1.0, 1.0],
    [-2.0, 8.0, 40.0, 1.0, 1.0],
    [-1.0, 2.0, 30.0, 0.9, 0.6],
    [0.0, 0.0, 25.0, 0.8, 0.0],
    [1.0, 0.0, 25.0, 0.6, 0.0],
    [3.0, 0.0, 25.0, 0.0, 0.0],
];

/// Width of the blurred edge (degrees): 0.9° with the sun on the horizon (about twice the apparent diameter
/// of the sun), the increase per degree below the horizon (8° at −3°), and the upper limit.
pub const WIDTH_AT_HORIZON: f32 = 0.9;
pub const WIDTH_PER_DEGREE: f32 = 2.37;
pub const WIDTH_MAX: f32 = 12.0;
/// Azimuth from the antisolar point (degrees) at which the bands start to weaken, and at which they are
/// gone.
pub const ACROSS_FULL: f32 = 60.0;
pub const ACROSS_GONE: f32 = 120.0;

/// The bands at one solar elevation.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Antitwilight {
    /// Upper edge of the shadow, between the blue band and the Belt of Venus (degrees above the horizon).
    pub boundary: f32,
    /// Top of the Belt of Venus (degrees).
    pub belt_top: f32,
    /// Width of the blurred edge (degrees).
    pub width: f32,
    /// Strength of the Belt of Venus.
    pub belt: Share,
    /// Strength of the shadow of the Earth (the blue band).
    pub shadow: Share,
}

/// The bands at the solar elevation `sun_el` (negative below the horizon).
#[must_use]
pub fn antitwilight(sun_el: Degrees) -> Antitwilight {
    let e = sun_el.clamp(Degrees(TABLE[0][0]), Degrees(TABLE[TABLE.len() - 1][0]));
    let mut row = [TABLE[0][1], TABLE[0][2], TABLE[0][3], TABLE[0][4]];
    for pair in TABLE.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if e >= Degrees(a[0]) && e <= Degrees(b[0]) {
            let t = if b[0] > a[0] {
                (e - Degrees(a[0])) / Degrees(b[0] - a[0])
            } else {
                0.0
            };
            row = [1, 2, 3, 4].map(|k| a[k] + (b[k] - a[k]) * t);
            break;
        }
    }
    Antitwilight {
        boundary: row[0],
        belt_top: row[1],
        width: (WIDTH_AT_HORIZON + WIDTH_PER_DEGREE * (-sun_el).max(Degrees(0.0)).0).min(WIDTH_MAX),
        belt: Share::new(row[2]),
        shadow: Share::new(row[3]),
    }
}

/// Factor on the band heights (lower to the sides, 0 at ±90° and beyond) and strength, for the azimuth
/// difference `delta_az` from the antisolar point.
#[must_use]
pub fn across(delta_az: Degrees) -> (f32, Share) {
    let d = delta_az.abs().min(Degrees(180.0));
    let height = d.to_radians().cos().max(0.0);
    (
        height,
        Share::smoothstep(Degrees(ACROSS_FULL), Degrees(ACROSS_GONE), d).rest(),
    )
}

/// For the view elevation `alt`, the azimuth difference `delta_az` from the antisolar point and the solar
/// elevation `sun_el`: the share of the shadow of the Earth over that part of the sky, and the share of the
/// Belt of Venus to add. The shadow lies below the edge. The belt is strongest just above it and fades
/// towards its top.
#[must_use]
pub fn weights(alt: Degrees, delta_az: Degrees, sun_el: Degrees) -> (Share, Share) {
    let a = antitwilight(sun_el);
    let (height, strength) = across(delta_az);
    let boundary = a.boundary * height;
    let top = a.belt_top * height;
    let half = a.width * 0.5;
    let above = Share::new(smooth(
        (alt - Degrees(boundary - half)) / Degrees((2.0 * half).max(1e-3)),
    ));
    let shadow = a.shadow * strength * above.rest();
    let fade = Share::new(1.0 - (alt - Degrees(boundary)) / Degrees((top - boundary).max(1.0)));
    let belt = a.belt * strength * above * fade;
    (shadow, belt)
}
