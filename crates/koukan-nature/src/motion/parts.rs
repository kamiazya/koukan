//! Parts of minds, and the interfaces through which they read their context.
//!
//! Each interface (trait) covers one need: the body itself [`Sense`], nearby companions [`Flock`],
//! where the school is heading [`Goal`], the region to stay in [`Bounds`], random numbers
//! [`Chance`], and a target [`Target`]. A context implements only the interfaces it can answer.

use super::body::Fish;
use super::draw::Draw;
use super::mind::{Mind, Steer, Want};
use super::v3::{V3, Vec3};
use crate::motion::swim;
use koukan_util::units::Seconds;

/// A region to stay in (center and half extents).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub center: V3,
    pub half: V3,
}

/// The body itself, the length of this step in seconds, the slowest and fastest speed (body lengths
/// per second; the first must not exceed the second), and the pitch limit (radians).
pub trait Sense {
    fn me(&self) -> &Fish;
    fn dt(&self) -> Seconds;
    fn speeds(&self) -> (f32, f32);
    fn max_pitch(&self) -> f32;
}

/// A summary of nearby companions.
pub trait Flock {
    fn near(&self) -> &Near;
}

/// Where the school is heading.
pub trait Goal {
    fn goal(&self) -> V3;
}

/// The region to stay in.
pub trait Bounds {
    fn region(&self) -> Region;
}

/// Random numbers.
pub trait Chance {
    type Dice: Draw;
    fn rng(&mut self) -> &mut Self::Dice;
}

/// A target, and the usual speed (body lengths per second).
pub trait Target {
    fn target(&self) -> V3;
    fn cruise(&self) -> f32;
}

/// A summary of nearby companions. It is counted once and read by the separation, alignment and
/// cohesion parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Near {
    /// Direction away from companions that are too close (stronger when closer), then the sum of
    /// the companions' velocities, the sum of their positions, and their number.
    pub away: V3,
    pub vel: V3,
    pub pos: V3,
    pub n: u16,
}

impl Near {
    /// Counts the companions of fish number `me` in `all` that are nearer than `see` body lengths.
    /// Those nearer than `apart` body lengths also add to the direction away. Fish at exactly the
    /// same position are skipped. Panics if `me` is out of range.
    #[must_use]
    pub fn around(me: usize, all: &[Fish], see: f32, apart: f32) -> Self {
        let f = &all[me];
        let (see, apart) = (see * f.length, apart * f.length);
        let mut near = Self::default();
        for (k, o) in all.iter().enumerate() {
            if k == me {
                continue;
            }
            let d = f.pos.sub(o.pos);
            let dist = d.length();
            if dist >= see || dist <= 0.0 {
                continue;
            }
            if dist < apart {
                near.away = near.away.add(d.scale((apart - dist) / (dist * apart)));
            }
            near.vel = near.vel.add(o.vel);
            near.pos = near.pos.add(o.pos);
            near.n = near.n.saturating_add(1);
        }
        near
    }
}

/// Moves away from companions that are too close (strength, times the body length).
#[derive(Clone, Copy, Debug)]
pub struct Separate(pub f32);

impl<C: Sense + Flock> Steer<C> for Separate {
    fn urge(&self, c: &mut C) -> Option<V3> {
        Some(c.near().away.scale(self.0 * c.me().length))
    }
}

/// Matches the mean velocity of nearby companions (strength).
#[derive(Clone, Copy, Debug)]
pub struct Align(pub f32);

impl<C: Sense + Flock> Steer<C> for Align {
    fn urge(&self, c: &mut C) -> Option<V3> {
        let n = c.near();
        (n.n > 0).then(|| n.vel.scale(1.0 / f32::from(n.n)).sub(c.me().vel).scale(self.0))
    }
}

/// Moves toward the mean position of nearby companions. The horizontal and vertical strengths
/// differ, because schools are flatter than they are wide.
#[derive(Clone, Copy, Debug)]
pub struct Cohere {
    pub across: f32,
    pub level: f32,
}

impl<C: Sense + Flock> Steer<C> for Cohere {
    fn urge(&self, c: &mut C) -> Option<V3> {
        let n = c.near();
        (n.n > 0).then(|| {
            n.pos
                .scale(1.0 / f32::from(n.n))
                .sub(c.me().pos)
                .mul([self.across, self.level, self.across])
        })
    }
}

/// Moves toward the school's goal (strength, times the body length).
#[derive(Clone, Copy, Debug)]
pub struct Seek(pub f32);

impl<C: Sense + Goal> Steer<C> for Seek {
    fn urge(&self, c: &mut C) -> Option<V3> {
        let me = c.me();
        c.goal().sub(me.pos).normalize().map(|g| g.scale(self.0 * me.length))
    }
}

/// Turns back when the body nears the edge of the region: outside the fraction [`edge`](Self::edge)
/// of the half extent, the urge inward grows in proportion to the excess.
#[derive(Clone, Copy, Debug)]
pub struct Contain {
    pub edge: f32,
    pub strength: f32,
}

impl<C: Sense + Bounds> Steer<C> for Contain {
    fn urge(&self, c: &mut C) -> Option<V3> {
        let (r, pos) = (c.region(), c.me().pos);
        let mut a = [0.0; 3];
        for (k, axis) in a.iter_mut().enumerate() {
            let edge = r.half[k] * self.edge;
            let off = pos[k] - r.center[k];
            if off.abs() > edge {
                *axis = -(off.signum() * (off.abs() - edge) / r.half[k].max(1e-3) * self.strength);
            }
        }
        Some(a)
    }
}

/// Damps vertical movement (cancels the vertical velocity with this strength).
#[derive(Clone, Copy, Debug)]
pub struct Level(pub f32);

impl<C: Sense> Steer<C> for Level {
    fn urge(&self, c: &mut C) -> Option<V3> {
        Some([0.0, -(c.me().vel[1] * self.0), 0.0])
    }
}

/// A slight random jitter, so that fish do not all follow the same line (amplitude per axis, times
/// the body length).
#[derive(Clone, Copy, Debug)]
pub struct Jitter(pub V3);

impl<C: Sense + Chance> Steer<C> for Jitter {
    fn urge(&self, c: &mut C) -> Option<V3> {
        let j = [
            c.rng().signed() * self.0[0],
            c.rng().signed() * self.0[1],
            c.rng().signed() * self.0[2],
        ];
        Some(j.scale(c.me().length))
    }
}

/// Speed on the way to a target: slows down within `arrive` body lengths, to `hover` body lengths
/// per second at the target.
#[derive(Clone, Copy, Debug)]
pub struct Approach {
    pub arrive: f32,
    pub hover: f32,
}

impl Approach {
    fn speed<C: Sense + Target>(self, c: &C, dist: f32) -> f32 {
        let l = c.me().length;
        l * (self.hover + (c.cruise() - self.hover) * (dist / (self.arrive * l)).min(1.0))
    }
}

/// Within [`settle`](Self::settle) body lengths of the target, keeps the heading, levels out and
/// drifts.
#[derive(Clone, Copy, Debug)]
pub struct Hover {
    pub settle: f32,
    pub pace: Approach,
}

impl<C: Sense + Target> Mind<C> for Hover {
    fn want(&self, c: &mut C) -> Option<Want> {
        let me = c.me();
        let dist = c.target().sub(me.pos).length();
        // A distance that is not a number also counts as having arrived.
        let settle = self.settle * me.length;
        (dist <= settle || dist.is_nan()).then(|| Want {
            aim: Some((me.yaw, 0.0)),
            speed: self.pace.speed(c, dist),
        })
    }
}

/// Swims toward the target, slowing down on arrival.
#[derive(Clone, Copy, Debug)]
pub struct Arrive(pub Approach);

impl<C: Sense + Target> Mind<C> for Arrive {
    fn want(&self, c: &mut C) -> Option<Want> {
        let me = c.me();
        let to = c.target().sub(me.pos);
        let aim = swim::aim(to, c.max_pitch()).unwrap_or((me.yaw, 0.0));
        Some(Want {
            aim: Some(aim),
            speed: self.0.speed(c, to.length()),
        })
    }
}
