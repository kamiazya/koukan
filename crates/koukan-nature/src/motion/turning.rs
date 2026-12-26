//! Fish turn along arcs. Every turn made through [`crate::motion::swim::Swimmer::steer`] obeys the
//! one rule given here.
//!
//! **Rule**: the path of the body's center has a smallest radius of [`Turning::radius`] body
//! lengths, which depends on the behavior ([`Turning`]). To keep to it, the heading and the pitch
//! each change by at most speed ÷ (radius × body length) radians per second ([`max_rate`]). A fish
//! at rest does not turn on the spot. A slow fish that wants to turn moves forward a little while
//! it turns ([`way_on`]).
//!
//! Values of the radius (radius of the path of the body's center ÷ body length; nearly independent
//! of speed):
//! - Escape (C-start), 0.1: fast turns are 0.05 to 0.07 for flexible fish (angelfish 0.055,
//!   knifefish 0.065) and 0.47 for the stiff tuna (Domenici & Blake 1997 and Blake et al. 1995, as
//!   cited in Walker 2000). Rainbow trout and smallmouth bass are below 0.2. In stage 1 of its
//!   C-start a goldfish bends its body by 30° to 100° in 15 to 40 ms, and in stage 2 the body's
//!   center moves 2 to 6 cm (Eaton et al. 1988), so the center moves along an arc while the body
//!   bends. Cyprinids are among the flexible fish, hence 0.1
//! - Avoiding, approaching and fast swimming, 0.2: the upper end of the small radii reported (trout
//!   and bass, below 0.2)
//! - Usual swimming, 0.25: the radius of a carp's usual turns (single-beat and cruising turns) does
//!   not depend on its speed (Wu et al. 2007). With 0.35, fish in a school more often fail to avoid
//!   their neighbors and are pushed sideways, so slow fish also get 0.25
//!
//! **Check** [`observe`]: compares a fish before and after one step ([`Track`]) and panics if it
//! turned by more than the distance swum ÷ (radius × body length) allows. It runs only with the
//! feature `watch`, meant for tests and development tools. [`crate::motion::school::School`] calls
//! it at every step; other code that moves a body can call it too.

use koukan_util::units::Seconds;
/// Kinds of turn; each behavior has its own smallest turning radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Turning {
    /// Usual swimming (wandering, schooling, following a wall, resting).
    #[default]
    Cruise,
    /// Avoiding, approaching, darting at food, swimming fast.
    Maneuver,
    /// Escaping when startled (C-start).
    Escape,
}

impl Turning {
    pub const ALL: [Self; 3] = [Self::Cruise, Self::Maneuver, Self::Escape];

    /// Smallest turning radius (of the path of the body's center, in body lengths).
    #[must_use]
    pub const fn radius(self) -> f32 {
        match self {
            Self::Cruise => 0.25,
            Self::Maneuver => 0.2,
            Self::Escape => 0.1,
        }
    }

    /// Factor from the remaining angle to the turning rate (1/s). It is large for an escape, so
    /// that the turn is completed quickly.
    #[must_use]
    pub const fn gain(self) -> f32 {
        match self {
            Self::Cruise | Self::Maneuver => 2.5,
            Self::Escape => 8.0,
        }
    }

    /// Rate at which the turning rate approaches the wanted one (1/s). An escape bends the body at
    /// once (stage 1 of a C-start takes tens of milliseconds).
    #[must_use]
    pub const fn ease(self) -> f32 {
        match self {
            Self::Cruise | Self::Maneuver => 4.0,
            Self::Escape => 30.0,
        }
    }
}

/// Fastest turning rate (radians per second) of a fish of length `length` swimming at `speed` (m/s,
/// relative to the water) in a turn of the kind `turning`. Zero if the speed or the length is not
/// positive.
#[must_use]
pub fn max_rate(speed: f32, length: f32, turning: Turning) -> f32 {
    let r = turning.radius() * length;
    if r > 0.0 && speed > 0.0 { speed / r } else { 0.0 }
}

/// The least swimming speed when a fish wants to turn by 90° or more (body lengths per second). A
/// nearly stopped fish thus moves forward while it turns. A higher value leaves slow fish little
/// time at rest.
pub const TURN_WAY: f32 = 0.1;

/// Raises the wanted speed `want` to the speed needed to turn by the angle `off` (radians), for a
/// body of length `length`.
#[must_use]
pub fn way_on(want: f32, off: f32, length: f32) -> f32 {
    let need = TURN_WAY * length * (off.abs() / std::f32::consts::FRAC_PI_2).min(1.0);
    want.max(need)
}

/// The pose of a fish before or after one step (compared by the check).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Track {
    pub heading: f32,
    pub pitch: f32,
    /// Swimming speed relative to the water (in m/s, or any unit that matches the body length).
    pub speed: f32,
    pub length: f32,
    pub turning: Turning,
    /// Position of the body's center relative to the water (without drift from a current).
    pub pos: [f32; 3],
}

/// A turn that was not along an arc, as found by the check.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Spin {
    /// Angle turned (radians; the larger of heading and pitch), and the angle allowed in that step.
    pub turned: f32,
    pub allowed: f32,
    pub before: Track,
    pub after: Track,
    pub dt: Seconds,
}

/// Tolerances for `f32` rounding and for wrapping the heading difference to −π to π.
const SLACK: f32 = 1e-3;
const TINY: f32 = 1e-5;
/// Tolerance on the distance actually moved. A fish pushed back by plants, walls or other fish can
/// move less than it swam; as long as the body moves, it is still on an arc. In crowded simulations
/// a factor of 4 allowed path radii down to 0.035 body lengths, and a factor of 2 down to 0.094.
const HELD_BACK: f32 = 2.0;

/// Checks that a fish that went from `before` to `after` in `dt` seconds turned along an arc. The
/// radius is the smaller of those of the two poses, and the speed is the larger, because a step may
/// change speed before it turns. The distance is the smaller of speed × time and `HELD_BACK` × the
/// distance the body's center moved. If either is zero, almost no turn is allowed, which catches
/// both turning at rest and turning while held in place. Passes if `dt` is not positive or the
/// angle is not finite.
///
/// # Errors
/// When the angle turned exceeds distance ÷ (smallest radius × body length).
pub fn check(before: Track, after: Track, dt: Seconds) -> Result<(), Spin> {
    if dt.0.is_nan() || dt.0 <= 0.0 {
        return Ok(());
    }
    let turning = if before.turning.radius() < after.turning.radius() {
        before.turning
    } else {
        after.turning
    };
    let speed = before.speed.max(after.speed).max(0.0);
    let length = before.length.max(after.length);
    let moved = distance(before.pos, after.pos);
    let by_speed = max_rate(speed * dt.0, length, turning) * (1.0 + SLACK) + TINY;
    let by_ground = max_rate(moved * HELD_BACK, length, turning) * (1.0 + SLACK) + TINY;
    let allowed = by_speed.min(by_ground);
    let yaw = crate::motion::swim::wrap(after.heading - before.heading).abs();
    let pitch = (after.pitch - before.pitch).abs();
    let turned = yaw.max(pitch);
    if turned <= allowed || !turned.is_finite() {
        Ok(())
    } else {
        Err(Spin {
            turned,
            allowed,
            before,
            after,
            dt,
        })
    }
}

/// Reduces the turn of a step in which the body was pushed back and hardly moved, to what
/// `HELD_BACK` × the distance moved allows. Returns the new `(heading, pitch)`. This keeps a fish
/// held by plants, walls or other fish from turning on the spot. It looks only at the distance
/// moved; the limit from the swimming speed is the task of [`crate::motion::swim::Swimmer::steer`],
/// and breaking it is not hidden here.
#[must_use]
pub fn hold(before: Track, after: Track) -> (f32, f32) {
    let turning = if before.turning.radius() < after.turning.radius() {
        before.turning
    } else {
        after.turning
    };
    let moved = distance(before.pos, after.pos);
    let room = max_rate(moved * HELD_BACK, before.length.max(after.length), turning);
    let yaw = crate::motion::swim::wrap(after.heading - before.heading);
    let pitch = after.pitch - before.pitch;
    let turned = yaw.abs().max(pitch.abs());
    if turned <= room || !turned.is_finite() {
        (after.heading, after.pitch)
    } else {
        let k = room / turned;
        (
            crate::motion::swim::wrap(before.heading + yaw * k),
            before.pitch + pitch * k,
        )
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let [dx, dy, dz] = std::array::from_fn::<f32, 3, _>(|k| b[k] - a[k]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// The check. With the feature `watch`, panics when it finds a turn that is not along an arc, and
/// names the fish with `what`. Without the feature it does nothing.
///
/// # Panics
/// With the feature `watch`, when [`check`] finds a turn that is not along an arc.
#[inline]
pub fn observe(what: &dyn Fn() -> String, before: Track, after: Track, dt: Seconds) {
    #[cfg(feature = "watch")]
    if let Err(s) = check(before, after, dt) {
        panic!(
            "the fish turned on the spot ({}): {:.4} radians in {:.4} seconds (allowed {:.4}, radius {} body lengths). before {:?} after {:?}",
            what(),
            s.turned,
            s.dt,
            s.allowed,
            s.after.turning.radius().min(s.before.turning.radius()),
            s.before,
            s.after
        );
    }
    #[cfg(not(feature = "watch"))]
    let _ = (what, before, after, dt.0);
}

/// Whether the check is active (the feature `watch`).
#[must_use]
pub const fn watching() -> bool {
    cfg!(feature = "watch")
}
