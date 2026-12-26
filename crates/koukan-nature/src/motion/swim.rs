//! How a swimming body changes direction.
//!
//! The direction is held as two angles: a horizontal heading (`heading`; 0 is +x, π/2 is +z) and a
//! pitch (`pitch`; positive is head up). Aligning the body axis with the velocity would flip the
//! whole body over when the vertical direction changes. Fish pitch slowly and slightly, and change
//! direction by turning sideways, so:
//! - The turning and pitching rates are limited, by the behavior and by the arc rule of
//!   [`crate::motion::turning`] (swimming speed ÷ (smallest radius × body length)). Turns start and
//!   stop smoothly: the rate moves gradually toward one proportional to the remaining angle
//! - The caller passes a pitch already cut to its own limit
//! - The body turns about a point ahead of its center, near the head, so the tail swings outward
//!
//! A type that has a body lends its heading and position through [`Swimmer`].

use crate::motion::clock::ease;
use crate::motion::turning::{Turning, max_rate};
use koukan_util::units::Seconds;
use std::f32::consts::PI;

/// Wraps a finite angle to −π to π. Takes time proportional to its size, and does not return for an
/// infinite one.
#[must_use]
pub fn wrap(a: f32) -> f32 {
    let mut d = a;
    while d > PI {
        d -= 2.0 * PI;
    }
    while d < -PI {
        d += 2.0 * PI;
    }
    d
}

/// What a body lends while turning: heading, pitch, the rate of change of each, and the position
/// (moved because the body turns about a point ahead of its center).
#[derive(bon::Builder)]
#[non_exhaustive]
pub struct Helm<'a> {
    pub heading: &'a mut f32,
    pub pitch: &'a mut f32,
    pub turn_rate: &'a mut f32,
    pub pitch_rate: &'a mut f32,
    pub pos: [&'a mut f32; 3],
}

/// Limits on one turn: the turning and pitching rates of the behavior (radians per second), how far
/// ahead of the body's center the turning axis lies (a length), and the swimming speed, body length
/// and kind of turn for the arc rule ([`crate::motion::turning`]). Neither rate exceeds speed ÷
/// (radius × body length), so a fish at rest does not turn.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct TurnLimits {
    pub turn: f32,
    pub pitch: f32,
    pub pivot: f32,
    pub speed: f32,
    pub length: f32,
    pub turning: Turning,
}

/// A swimming body. Lending its heading and position as a [`Helm`] is enough to turn with
/// [`Swimmer::steer`] and to read the facing direction with [`Swimmer::facing`].
pub trait Swimmer {
    fn helm(&mut self) -> Helm<'_>;

    /// Turns toward the heading `want_heading` and the pitch `want_pitch` for `dt` seconds, within
    /// `limits`.
    fn steer(&mut self, want_heading: f32, want_pitch: f32, limits: TurnLimits, dt: Seconds) {
        let h = self.helm();
        let arc = max_rate(limits.speed, limits.length, limits.turning);
        let (gain, rate_ease) = (limits.turning.gain(), limits.turning.ease());
        let max_turn = limits.turn.min(arc).max(0.0);
        let want_rate = (wrap(want_heading - *h.heading) * gain).clamp(-max_turn, max_turn);
        ease(h.turn_rate, want_rate, rate_ease, dt);
        *h.turn_rate = h.turn_rate.clamp(-max_turn, max_turn);
        let before_x = h.heading.cos() * h.pitch.cos();
        let before_y = h.pitch.sin();
        let before_z = h.heading.sin() * h.pitch.cos();
        *h.heading = wrap(*h.heading + *h.turn_rate * dt.0);
        let max_pitch = limits.pitch.min(arc).max(0.0);
        let want_pitch_rate = ((want_pitch - *h.pitch) * gain).clamp(-max_pitch, max_pitch);
        ease(h.pitch_rate, want_pitch_rate, rate_ease, dt);
        *h.pitch_rate = h.pitch_rate.clamp(-max_pitch, max_pitch);
        *h.pitch += *h.pitch_rate * dt.0;
        let arm = limits.pivot;
        let [x, y, z] = h.pos;
        *x += (before_x - h.heading.cos() * h.pitch.cos()) * arm;
        *y += (before_y - h.pitch.sin()) * arm;
        *z += (before_z - h.heading.sin() * h.pitch.cos()) * arm;
    }

    /// The facing direction (length 1).
    fn facing(&mut self) -> [f32; 3] {
        let h = self.helm();
        facing(*h.heading, *h.pitch)
    }
}

/// The direction with the given `heading` and `pitch` (length 1).
#[must_use]
pub fn facing(heading: f32, pitch: f32) -> [f32; 3] {
    [heading.cos() * pitch.cos(), pitch.sin(), heading.sin() * pitch.cos()]
}

/// Heading and pitch of the direction `d`, with the pitch cut to ±`max_pitch`. None if `d` is
/// nearly zero.
#[must_use]
pub fn aim(d: [f32; 3], max_pitch: f32) -> Option<(f32, f32)> {
    let horizontal = d[0].hypot(d[2]);
    if horizontal <= 1e-6 && d[1].abs() <= 1e-6 {
        return None;
    }
    Some((d[2].atan2(d[0]), d[1].atan2(horizontal).clamp(-max_pitch, max_pitch)))
}
