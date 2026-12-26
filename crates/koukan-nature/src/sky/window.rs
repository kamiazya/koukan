//! The part of the sky that a camera sees. From the direction and field of view of the camera it finds
//! where a bearing and elevation in the sky fall in the image. This can be used, for example, to tell
//! whether the sun, the moon or a rainbow is in view. Directions are bearings clockwise from north
//! ([`Bearing`]).

use koukan_util::units::{Bearing, Degrees, Radians};
/// The part of the sky in view: bearing of the camera, pitch (radians, up is positive), and the tangents of
/// half the horizontal and vertical field of view.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct SkyWindow {
    pub toward: Bearing,
    pub pitch: f32,
    pub half_h: f32,
    pub half_v: f32,
}

/// Step along the rainbow arc (degrees), and the length of arc in view (degrees) that counts as a full
/// rainbow.
const ARC_STEP: f32 = 1.0;
const ARC_FULL: f32 = 12.0;

impl SkyWindow {
    /// Image position of the direction with the bearing `at` and the elevation `elevation` (right and up
    /// are positive; values outside −1 to 1 are outside the image). `None` if it is behind the camera.
    #[must_use]
    pub fn screen(&self, at: Bearing, elevation: Degrees) -> Option<(f32, f32)> {
        let elevation = elevation.0;
        let el = elevation.to_radians();
        let turn = Radians::from(self.toward.turn_to(at)).0;
        let (right, rise, front) = (el.cos() * turn.sin(), el.sin(), el.cos() * turn.cos());
        let (sp, cp) = self.pitch.sin_cos();
        let ahead = rise * sp + front * cp;
        if ahead <= 1e-4 {
            return None;
        }
        let up = rise * cp - front * sp;
        Some((right / ahead / self.half_h, up / ahead / self.half_v))
    }

    /// Whether the direction is inside the image, at least the share `margin` in from the edge. A negative
    /// margin extends the area beyond the edge.
    #[must_use]
    pub fn sees(&self, at: Bearing, elevation: Degrees, margin: f32) -> bool {
        let edge = 1.0 - margin;
        self.screen(at, elevation)
            .is_some_and(|(x, y)| x.abs() <= edge && y.abs() <= edge)
    }

    /// For the sun at the bearing `sun` and the elevation `sun_elevation`, how much of the primary bow (42°
    /// from the antisolar point) is above the horizon and in view: length of arc in view ÷ `ARC_FULL`, at
    /// most 1.
    #[must_use]
    pub fn rainbow(&self, sun: Bearing, sun_elevation: Degrees) -> f32 {
        let sun_elevation = sun_elevation.0;
        // The arc is computed with radians from south (west positive)
        let sun_azimuth = Radians::from(Bearing::SOUTH.turn_to(sun)).0;
        let anti_az = sun_azimuth + std::f32::consts::PI;
        let anti_el = (-sun_elevation).to_radians();
        // Direction of the antisolar point, and two directions perpendicular to it for following the arc
        let dir = |az: f32, el: f32| [el.cos() * az.sin(), el.sin(), el.cos() * az.cos()];
        let centre = dir(anti_az, anti_el);
        let side = dir(anti_az, anti_el + std::f32::consts::FRAC_PI_2);
        let across = [
            centre[1] * side[2] - centre[2] * side[1],
            centre[2] * side[0] - centre[0] * side[2],
            centre[0] * side[1] - centre[1] * side[0],
        ];
        let (sr, cr) = crate::sky::rainbow::PRIMARY_RADIUS.to_radians().sin_cos();
        let mut seen = 0.0;
        let mut around = 0.0_f32;
        while around < 360.0 {
            let (st, ct) = around.to_radians().sin_cos();
            let point: [f32; 3] = std::array::from_fn(|i| centre[i] * cr + (side[i] * ct + across[i] * st) * sr);
            let el = point[1].clamp(-1.0, 1.0).asin().to_degrees();
            if el > 0.0
                && self.sees(
                    Bearing::SOUTH + Degrees::from(Radians(point[0].atan2(point[2]))),
                    Degrees(el),
                    0.0,
                )
            {
                seen += ARC_STEP;
            }
            around += ARC_STEP;
        }
        (seen / ARC_FULL).min(1.0)
    }
}
