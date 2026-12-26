//! A swimming body ([`Fish`]) and the limits on how its kind swims ([`Gait`]). [`Fish::follow`]
//! turns the [`Want`] of a mind ([`super::mind::Mind`]) into movement, within the limits on turning
//! speed and pitch.

use super::clock::{beat, ease};
use super::mind::Want;
use super::v3::{V3, Vec3};
use crate::motion::swim::{self, Helm, Swimmer, TurnLimits};
use crate::motion::turning::{Track, Turning, way_on};
use koukan_util::units::Seconds;

/// One fish. It swims by heading, pitch and speed; [`Fish::new`] and [`Fish::follow`] derive
/// [`Fish::vel`] from them.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Fish {
    pub pos: V3,
    /// Facing direction × speed (m/s).
    pub vel: V3,
    /// Body length (m), and the phase of the tail beat (0 to 1, for animation; it advances faster
    /// at higher speed).
    pub length: f32,
    pub beat: f32,
    /// Horizontal heading (0 is +x, π/2 is +z) and pitch (positive is head up), and the rate at
    /// which each is changing (radians, radians per second).
    pub yaw: f32,
    pub pitch: f32,
    turn_rate: f32,
    pitch_rate: f32,
    /// Present speed (m/s).
    pub speed: f32,
}

/// Limits on how a kind swims (in body lengths and radians per second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// Largest turning rate and pitching rate (radians per second), and largest pitch (radians).
    pub turn: f32,
    pub pitch_rate: f32,
    pub max_pitch: f32,
    /// How far ahead of the body's center the turning axis lies (body lengths).
    pub pivot: f32,
    /// Rate at which the speed approaches the wanted speed (1/s).
    pub speed_ease: f32,
    /// Tail beats per body length travelled.
    pub beats_per_length: f32,
    /// Kind of turn, which sets the smallest turning radius (see [`crate::motion::turning`]).
    pub turning: Turning,
}

impl Fish {
    #[must_use]
    pub fn new(pos: V3, yaw: f32, length: f32, speed: f32, beat: f32) -> Self {
        let mut f = Self {
            pos,
            vel: [0.0; 3],
            length,
            beat,
            yaw,
            pitch: 0.0,
            turn_rate: 0.0,
            pitch_rate: 0.0,
            speed,
        };
        f.vel = f.heading().scale(speed);
        f
    }

    /// The facing direction (length 1).
    #[must_use]
    pub fn heading(&self) -> V3 {
        swim::facing(self.yaw, self.pitch)
    }

    /// Turns toward `want` within the limits of `gait` for `dt` seconds, moves the speed toward the
    /// wanted speed, and advances (the tail beat too). The turning rate also obeys the arc rule
    /// ([`crate::motion::turning`]): a slow fish that wants to turn speeds up a little and turns
    /// while moving forward.
    pub fn follow(&mut self, want: Want, gait: &Gait, dt: Seconds) {
        let mut want_speed = want.speed;
        if let Some((yaw, pitch)) = want.aim {
            want_speed = way_on(
                want_speed,
                swim::wrap(yaw - self.yaw).abs().max((pitch - self.pitch).abs()),
                self.length,
            );
            let limits = TurnLimits {
                turn: gait.turn,
                pitch: gait.pitch_rate,
                pivot: gait.pivot * self.length,
                speed: self.speed,
                length: self.length,
                turning: gait.turning,
            };
            self.steer(yaw, pitch, limits, dt);
        }
        ease(&mut self.speed, want_speed, gait.speed_ease, dt);
        self.vel = self.heading().scale(self.speed);
        self.pos = self.pos.add(self.vel.scale(dt.0));
        self.beat = beat(self.beat, self.speed, self.length, gait.beats_per_length, dt);
    }

    /// The pose to pass to the arc check ([`crate::motion::turning::observe`]).
    #[must_use]
    pub fn track(&self, turning: Turning) -> Track {
        Track {
            heading: self.yaw,
            pitch: self.pitch,
            speed: self.speed,
            length: self.length,
            turning,
            pos: self.pos,
        }
    }
}

impl Swimmer for Fish {
    fn helm(&mut self) -> Helm<'_> {
        let [x, y, z] = &mut self.pos;
        Helm {
            heading: &mut self.yaw,
            pitch: &mut self.pitch,
            turn_rate: &mut self.turn_rate,
            pitch_rate: &mut self.pitch_rate,
            pos: [x, y, z],
        }
    }
}
