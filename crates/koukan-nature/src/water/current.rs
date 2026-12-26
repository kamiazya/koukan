//! Slow current through a pond, from an inlet inside it to an outlet on its shore.
//!
//! - **Shape**: the pond is a circle of radius [`Current::radius`]. The flow is irrotational and averaged over
//!   depth (2D), with a source at the inlet and a sink at the outlet on the shore. To keep water from crossing
//!   the shore, an image source of equal strength is placed at the inverse point A·R²/|A|² outside it, and the
//!   sink on the shore coincides with its own image and counts twice. The velocity at r is q/2π · ((r − A)/|r −
//!   A|² + (r − A*)/|r − A*|²) − q/π · (r − B)/|r − B|², where A is the inlet, A* its image, B the outlet and q
//!   the volume flow per metre of depth.
//! - **Push at the inlet**: falling water pushes the surface outward around the inlet ([`JET`], [`JET_REACH`];
//!   estimates).
//! - **Speed**: 0.75 L/s into a pond about 4 m across and 0.6 m deep gives well under 1 mm/s in the middle, so
//!   floating objects are moved mostly by wind, except near the inlet. The surface is taken to move [`SURFACE`]
//!   times faster than the depth average (estimate). Within [`NEAR`] of the inlet, its image or the outlet, that
//!   point's contribution falls linearly to zero instead of diverging.
//! - **Fish**: in slow flow, fish turn to face the current using the lateral line, reported from about 4 cm/s in
//!   other species (Montgomery et al. 1997, a sculpin relative). A current this slow should not align them.

/// Slow flow from an inlet inside a pond to an outlet on its shore. Lengths are in the caller's coordinate units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Current {
    inlet: [f32; 2],
    image: [f32; 2],
    outlet: [f32; 2],
    radius: f32,
    /// q/2π (coordinate units² / s) times the surface factor.
    strength: f32,
    /// Distance within which the contribution of the inlet, its image or the outlet falls linearly to zero.
    near: f32,
    /// Speed of the push at the inlet (coordinate units / s) and its reach (coordinate units).
    jet: f32,
    jet_reach: f32,
}

/// Surface speed relative to the depth-averaged speed (estimate).
pub const SURFACE: f32 = 1.5;
/// Distance from the inlet and the outlet within which the speed is limited (m).
pub const NEAR: f32 = 0.25;
/// Wind-driven surface drift as a fraction of the wind speed just above the water. Surface drift is about 3% of
/// the wind at 10 m (a guide value, e.g. Wu 1983). This factor applies to the weaker wind near the surface and is
/// set to 2% (estimate).
pub const WIND_DRIFT: f32 = 0.02;
/// Speed at which the surface is pushed outward around the inlet (m/s), and the distance over which it falls to
/// 1/e (m). Estimated from 0.75 L/s entering as a thin sheet about 5 cm wide at 0.1 to 0.3 m/s; no measurement
/// was found.
pub const JET: f32 = 0.008;
pub const JET_REACH: f32 = 0.12;

impl Current {
    /// The same current without the push at the inlet.
    #[must_use]
    pub const fn without_jet(self) -> Self {
        Self { jet: 0.0, ..self }
    }

    /// Current in a pond of radius `radius` (m) from `inlet` (x and z in m, inside the pond but not at its exact
    /// centre) to an outlet on the shore in direction `outlet` (rad, from x toward z). `flow` is in m³/s and
    /// `depth` in m. One metre is `meter` coordinate units.
    #[must_use]
    pub fn new(radius: f32, (inlet, outlet): ([f32; 2], f32), flow: f32, depth: f32, meter: f32) -> Self {
        let r2 = radius * radius;
        let len2 = (inlet[0] * inlet[0] + inlet[1] * inlet[1]).max(f32::EPSILON);
        let q = flow / depth.max(f32::EPSILON);
        Self {
            inlet: inlet.map(|v| v * meter),
            image: inlet.map(|v| v * r2 / len2 * meter),
            outlet: [outlet.cos() * radius * meter, outlet.sin() * radius * meter],
            radius: radius * meter,
            strength: q / std::f32::consts::TAU * SURFACE * meter * meter,
            near: NEAR * meter,
            jet: JET * meter,
            jet_reach: JET_REACH * meter,
        }
    }

    /// Surface velocity (x and z, coordinate units / s) at the point (`x`, `z`).
    #[must_use]
    pub fn at(&self, x: f32, z: f32) -> [f32; 2] {
        let pull = |[px, pz]: [f32; 2]| {
            let (dx, dz) = (x - px, z - pz);
            let d = dx.hypot(dz).max(self.near);
            [dx / (d * d), dz / (d * d)]
        };
        let (from, mirror, to) = (pull(self.inlet), pull(self.image), pull(self.outlet));
        // Push at the inlet: outward, weaker with distance.
        let (dx, dz) = (x - self.inlet[0], z - self.inlet[1]);
        let d = dx.hypot(dz);
        let push = if d > 0.0 && self.jet_reach > 0.0 {
            self.jet * (-d / self.jet_reach).exp() / d
        } else {
            0.0
        };
        [
            self.strength * (from[0] + mirror[0] - 2.0 * to[0]) + dx * push,
            self.strength * (from[1] + mirror[1] - 2.0 * to[1]) + dz * push,
        ]
    }

    /// Position of the inlet (coordinate units).
    #[must_use]
    pub const fn inlet(&self) -> [f32; 2] {
        self.inlet
    }

    /// Position of the outlet (coordinate units).
    #[must_use]
    pub const fn outlet(&self) -> [f32; 2] {
        self.outlet
    }

    /// Radius of the pond (coordinate units).
    #[must_use]
    pub const fn radius(&self) -> f32 {
        self.radius
    }
}
