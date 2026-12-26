//! Minds: parts that give a wanted direction and speed, and ways to combine them.
//!
//! There are two kinds of part.
//! - [`Steer`]: an urge (an acceleration, such as the separation, alignment and cohesion of
//!   Reynolds' boids). [`All`] adds them up
//! - [`Mind`]: a wanted direction and speed ([`Want`]). With [`First`], the first part that answers
//!   wins (for example, drift once arrived, else swim to the target). [`Accelerate`] makes a mind
//!   out of urges, heading for the present velocity + urge × time
//!
//! A part asks its context `C` only for the interfaces it reads (such as `Sense` and `Flock`), so
//! the same part works in any context that has them. Parts are combined in tuples: nothing is
//! allocated, and the type states the combination (`type SchoolMind = Accelerate<All<(Separate,
//! Align, …)>>`).

use super::v3::{V3, Vec3};

/// A wanted direction (heading and pitch in radians; None means do not turn) and speed (m/s).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Want {
    pub aim: Option<(f32, f32)>,
    pub speed: f32,
}

/// A part that gives an urge, or None if it has nothing to say.
pub trait Steer<C: ?Sized> {
    fn urge(&self, c: &mut C) -> Option<V3>;
}

/// A part that gives a wanted direction and speed, or None if it has nothing to say.
pub trait Mind<C: ?Sized> {
    fn want(&self, c: &mut C) -> Option<Want>;
}

/// Adds up all the urges, in the order given; parts that say nothing are skipped.
#[derive(Clone, Copy, Debug, Default)]
pub struct All<T>(pub T);

/// The first part that answers wins.
#[derive(Clone, Copy, Debug, Default)]
pub struct First<T>(pub T);

macro_rules! tuples {
    ($($t:ident $i:tt),+) => {
        impl<C: ?Sized, $($t: Steer<C>),+> Steer<C> for All<($($t,)+)> {
            fn urge(&self, c: &mut C) -> Option<V3> {
                let mut sum: Option<V3> = None;
                $(
                    if let Some(v) = self.0.$i.urge(c) {
                        sum = Some(match sum { Some(s) => s.add(v), None => v });
                    }
                )+
                sum
            }
        }

        impl<C: ?Sized, $($t: Mind<C>),+> Mind<C> for First<($($t,)+)> {
            fn want(&self, c: &mut C) -> Option<Want> {
                $(
                    if let Some(w) = self.0.$i.want(c) {
                        return Some(w);
                    }
                )+
                None
            }
        }
    };
}
tuples!(A 0);
tuples!(A 0, B 1);
tuples!(A 0, B 1, D 2);
tuples!(A 0, B 1, D 2, E 3);
tuples!(A 0, B 1, D 2, E 3, F 4);
tuples!(A 0, B 1, D 2, E 3, F 4, G 5);
tuples!(A 0, B 1, D 2, E 3, F 4, G 5, H 6);
tuples!(A 0, B 1, D 2, E 3, F 4, G 5, H 6, I 7);

/// Makes a mind of the urge `S`: heads for the present velocity + urge × time, at that speed (cut
/// to the speed range of the context).
#[derive(Clone, Copy, Debug, Default)]
pub struct Accelerate<S>(pub S);

impl<C: super::parts::Sense + ?Sized, S: Steer<C>> Mind<C> for Accelerate<S> {
    fn want(&self, c: &mut C) -> Option<Want> {
        let accel = self.0.urge(c).unwrap_or([0.0; 3]);
        let (me, dt, gait) = (c.me(), c.dt(), c.speeds());
        let wanted = me.vel.add(accel.scale(dt.0));
        Some(Want {
            aim: crate::motion::swim::aim(wanted, c.max_pitch()),
            speed: wanted.length().clamp(gait.0 * me.length, gait.1 * me.length),
        })
    }
}
