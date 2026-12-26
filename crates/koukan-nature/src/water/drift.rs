//! Things carried by a shallow stream: floating leaves, sunken leaves and bubbles.
//!
//! The flow, [`Channel`]:
//! - Speed follows a 1/6 power law over depth, `u(y) = U_s (y/h)^(1/6)`. Its depth average is 6/7 of the surface
//!   speed `U_s`, so the surface moves at 7/6 of the mean. (The coefficient that turns a float's speed into the
//!   mean speed is 0.66 to 0.85 for shallow streams; USBR Water Measurement Manual, chapter 13.)
//! - Turbulence intensity follows Nezu (1977): u'/u* = 2.3 e^(−y/h) streamwise, 1.27 e^(−y/h) vertical and 1.63
//!   e^(−y/h) transverse. The vertical part is also multiplied by √(1 − y/h) so that it vanishes at the surface.
//!   u* is taken as 10% of the mean speed (gravel bed). Each object has its own fluctuation, a Langevin
//!   (Ornstein–Uhlenbeck) process whose correlation time is that of a large eddy passing by (depth ÷ speed).
//! - Behind a rock upstream, eddies of alternating sign are shed (a Kármán vortex street; Strouhal number 0.2 =
//!   frequency × rock width ÷ speed). Each is a Lamb–Oseen vortex, carried more slowly than the flow and
//!   weakening with age. A small floating object spins at half the local vorticity.
//!
//! The objects:
//! - [`floating_leaf`]: follows the surface flow with a short lag from inertia and drag (only the drag term of
//!   the Maxey–Riley equation).
//! - [`sunk_leaf`]: rests on the bed, starts to move when turbulence speeds up the flow, then tumbles along
//!   slightly above the bed. At a stone it slides around the edge. (Leaves in streams are retained by stones,
//!   hollows and eddies; Pretty and Dobson 2004.)
//! - [`bubble`]: rises at a speed set by its size while being carried along (approximate values read for a rigid
//!   sphere, as for bubbles in contaminated water; Clift et al. 1978), drifts briefly at the surface, then
//!   disappears. Turbulence shakes it up and down.
//!
//! Motion is integrated from the time of birth in steps of [`STEP`] seconds, so the same start, waters and time
//! give the same pose, and any time can be queried.

use koukan_util::rng::Rng;
use koukan_util::units::Seconds;
use std::f32::consts::PI;

/// Integration step (s).
pub const STEP: f32 = 1.0 / 30.0;

/// A stream of uniform depth and mean speed, flowing along +x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    /// Water depth (m) and depth-averaged speed (m/s).
    pub depth: f32,
    pub mean: f32,
    /// Height of the water surface (y). The bed is `depth` below it.
    pub surface: f32,
}

/// Friction velocity u* as a fraction of the mean speed (gravel bed).
const FRICTION: f32 = 0.1;
/// Nezu's turbulence coefficients (streamwise, vertical, transverse).
const NEZU: [f32; 3] = [2.3, 1.27, 1.63];

impl Channel {
    /// Surface speed (m/s): 7/6 of the mean for the 1/6 power law.
    #[must_use]
    pub fn surface_speed(&self) -> f32 {
        self.mean * 7.0 / 6.0
    }

    /// Flow speed (m/s) at height `y`; slower near the bed.
    #[must_use]
    pub fn speed_at(&self, y: f32) -> f32 {
        self.surface_speed() * self.above_bed(y).powf(1.0 / 6.0)
    }

    /// Height of `y` above the bed as a fraction of the depth, clamped to 0.01 to 1.
    fn above_bed(&self, y: f32) -> f32 {
        ((y - (self.surface - self.depth)) / self.depth.max(f32::EPSILON)).clamp(0.01, 1.0)
    }

    /// Turbulence at height `y`: standard deviations in m/s (streamwise, vertical, transverse). The vertical part
    /// is 0 at the surface.
    #[must_use]
    pub fn turbulence_at(&self, y: f32) -> [f32; 3] {
        let r = self.above_bed(y);
        let u = FRICTION * self.mean * (-r).exp();
        [NEZU[0] * u, NEZU[1] * u * (1.0 - r).max(0.0).sqrt(), NEZU[2] * u]
    }

    /// Correlation time of the turbulence (s): the time a large eddy takes to pass, depth ÷ surface speed.
    #[must_use]
    pub fn eddy_time(&self) -> f32 {
        self.depth / self.surface_speed().max(f32::EPSILON)
    }
}

/// A vortex street shed by a rock upstream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wake {
    /// Position of the rock (x along the stream, z across it) and its width (m).
    pub at: [f32; 2],
    pub width: f32,
    /// Speed at which eddies are carried, as a fraction of the surface speed.
    pub carry: f32,
    /// Core radius of an eddy (m), and its peak swirl speed as a fraction of the surface speed.
    pub core: f32,
    pub spin: f32,
    /// Lifetime of an eddy (s).
    pub life: f32,
}

/// Strouhal number of vortex shedding.
const STROUHAL: f32 = 0.2;
/// Offset of the eddies from the centre line, as a fraction of the rock width; the two signs lie on opposite
/// sides.
const WAKE_SPREAD: f32 = 0.3;
/// Time for a new eddy to reach full strength (s).
const WAKE_GROW: f32 = 1.0;

impl Wake {
    /// Time between eddies (s): half the Strouhal period, because the two sides alternate.
    fn interval(&self, channel: &Channel) -> f32 {
        0.5 * self.width / (STROUHAL * channel.surface_speed()).max(f32::EPSILON)
    }

    /// Eddy flow (m/s) and vorticity (1/s, positive counter-clockwise seen from above) at the surface point
    /// (`px`, `pz`) at time `now`.
    #[must_use]
    pub fn flow(&self, channel: &Channel, (px, pz): (f32, f32), now: f32) -> ([f32; 2], f32) {
        let every = self.interval(channel);
        let last = (now / every).floor();
        let count = (self.life / every).ceil();
        let gamma = super::vortex::strength_for(self.core, self.spin, channel.surface_speed());
        let (mut flow, mut vorticity) = ([0.0_f32; 2], 0.0_f32);
        let mut nth = last;
        while nth > last - count {
            let age = now - nth * every;
            if (0.0..self.life).contains(&age) {
                let sign = if nth.rem_euclid(2.0) < 0.5 { 1.0 } else { -1.0 };
                let strength = sign * gamma * crate::math::smoothstep(0.0, WAKE_GROW, age) * (1.0 - age / self.life);
                let cx = self.at[0] + self.carry * channel.surface_speed() * age;
                let cz = self.at[1] + sign * WAKE_SPREAD * self.width;
                let ([ux, uz], w) = super::vortex::lamb_oseen(strength, self.core, (px - cx, pz - cz));
                flow[0] += ux;
                flow[1] += uz;
                vorticity += w;
            }
            nth -= 1.0;
        }
        (flow, vorticity)
    }
}

/// Roughly normal random number with standard deviation 1 (the sum of three uniform ones).
fn normal(rng: &mut Rng) -> f32 {
    rng.signed() + rng.signed() + rng.signed()
}

/// Advances an Ornstein–Uhlenbeck fluctuation `v` by `dt` (standard deviation `sigma`, correlation time `time` in
/// s).
fn wander(v: f32, sigma: f32, time: f32, dt: Seconds, rng: &mut Rng) -> f32 {
    let dt = dt.0;
    let keep = (-dt / time.max(f32::EPSILON)).exp();
    v * keep + sigma * (1.0 - keep * keep).max(0.0).sqrt() * normal(rng)
}

/// Relaxes `v` toward `target` over `dt` with time constant `lag` (s).
fn follow(v: f32, target: f32, lag: f32, dt: Seconds) -> f32 {
    let dt = dt.0;
    target + (v - target) * (-dt / lag.max(f32::EPSILON)).exp()
}

/// Pose of a drifting object at one moment.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Pose {
    /// Position: x along the stream, y up, z across.
    pub at: [f32; 3],
    /// Heading seen from above, and pitch (rad).
    pub yaw: f32,
    pub pitch: f32,
    /// Size factor: shrinks as a bubble disappears at the surface, otherwise 1.
    pub size: f32,
}

/// Lag of a floating leaf behind the surface flow (s), from its mass and drag.
const LEAF_LAG: f32 = 0.4;
/// Random turning of a floating leaf besides the eddies: standard deviation (rad/s) and correlation time (s).
const LEAF_SPIN: f32 = 0.25;
const LEAF_SPIN_TIME: f32 = 2.5;

/// Origin of a drifting object: random seed, time of birth (s), position, heading (rad), and size (bubble
/// diameter in mm; 1 for leaves).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Start {
    pub seed: u64,
    pub born: f32,
    pub at: [f32; 3],
    pub yaw: f32,
    pub size: f32,
}

/// Height of a resting leaf's centre above the bed (m), and the sinking speed of a waterlogged leaf (m/s).
const SUNK_REST: f32 = 0.01;
const SUNK_SETTLE: f32 = 0.04;
/// Height above the bed at which a sunken leaf feels the flow (m).
const SUNK_FLOW_AT: f32 = 0.03;
/// Flow speed at which a resting leaf starts to move and a moving leaf stops, relative to the mean speed near the
/// bed (turbulence varies it by about ±0.26). In reality the threshold depends on the leaf's weight; a relative
/// value keeps the stop-and-go motion in slow flows as well.
const SUNK_GO: f32 = 1.18;
const SUNK_STOP: f32 = 0.84;
/// Lag of a moving leaf behind the flow, and lag while it stops (s).
const SUNK_LAG: f32 = 0.6;
const SUNK_BRAKE: f32 = 0.25;
/// Amplitude of tumbling (rad), and leaf length (m), which turns distance travelled into tumbling phase.
const SUNK_FLIP: f32 = 0.9;
const SUNK_CHORD: f32 = 0.06;
/// Maximum height of a hop above the bed (m), and turning per metre of sideways drift (rad/m).
const SUNK_HOP: f32 = 0.08;
const SUNK_TURN: f32 = 4.0;

/// Bubble diameter (mm) and rise speed (m/s) in contaminated water, where the surface is immobile and drag is
/// that of a rigid sphere (approximate values read from the figure in Clift, Grace and Weber 1978).
const RISE: [(f32, f32); 6] = [
    (0.2, 0.016),
    (0.5, 0.06),
    (1.0, 0.1),
    (2.0, 0.17),
    (3.0, 0.21),
    (5.0, 0.23),
];
/// Time a bubble stays at the surface before it bursts (s; range), and the time over which it shrinks away (s).
const BUBBLE_STAY: (f32, f32) = (0.8, 3.0);
const BUBBLE_POP: f32 = 0.15;

/// Rise speed (m/s) of a bubble of diameter `mm` (mm). Interpolates the table, scales with the square of the
/// diameter below 0.2 mm, and stays constant above 5 mm.
#[must_use]
pub fn rise_speed(mm: f32) -> f32 {
    let first = RISE[0];
    if mm <= first.0 {
        return first.1 * (mm / first.0).powi(2);
    }
    RISE.windows(2)
        .find(|w| mm <= w[1].0)
        .map_or(RISE[RISE.len() - 1].1, |w| {
            let k = (mm - w[0].0) / (w[1].0 - w[0].0);
            w[0].1 + (w[1].1 - w[0].1) * k
        })
}

/// Kind of drifting object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kind {
    /// A leaf on the surface: follows the surface flow with a short lag and spins in eddies.
    Floating,
    /// A leaf on the bed: rests, starts to move when turbulence speeds up the flow, tumbles along, and slides
    /// around stones.
    Sunk,
    /// A bubble: rises at a speed set by its size, drifts briefly at the surface, then disappears.
    Bubble,
}

/// Surroundings: the stream, the vortex streets, the bed height as a function of (x, z), and the stones that
/// sunken leaves slide around, as ([x, z], radius).
#[derive(Clone, Copy, bon::Builder)]
#[non_exhaustive]
pub struct Waters<'a> {
    pub channel: &'a Channel,
    pub wakes: &'a [Wake],
    pub floor: &'a dyn Fn(f32, f32) -> f32,
    pub stones: &'a [([f32; 2], f32)],
}

/// One drifting object. It integrates from birth in steps of [`STEP`] seconds and remembers the state at the last
/// whole step, so querying increasing times is cheap; an earlier time restarts from birth. Both ways use the same
/// steps, so the same time and waters give the same pose.
#[derive(Clone, Debug)]
pub struct Drifter {
    kind: Kind,
    start: Start,
    rng: Rng,
    /// Time of the last whole step.
    clock: f32,
    at: [f32; 3],
    velocity: [f32; 2],
    turb: [f32; 3],
    spin: f32,
    yaw: f32,
    lift: f32,
    moving: bool,
    roll: f32,
    /// Seconds since the bubble reached the surface, and seconds until it bursts.
    afloat: Option<f32>,
    stay: f32,
}

impl Drifter {
    /// Creates an object of `kind` at `start`, with initial fluctuations drawn from the turbulence of `channel`.
    #[must_use]
    pub fn new(kind: Kind, channel: &Channel, start: Start) -> Self {
        let mut rng = Rng::new(start.seed);
        let stay = BUBBLE_STAY.0 + (BUBBLE_STAY.1 - BUBBLE_STAY.0) * rng.next_f32();
        let height = match kind {
            Kind::Floating => channel.surface,
            Kind::Sunk => channel.surface - channel.depth + SUNK_FLOW_AT,
            Kind::Bubble => start.at[1],
        };
        let sigma = channel.turbulence_at(height);
        let turb = [
            sigma[0] * normal(&mut rng),
            sigma[1] * normal(&mut rng),
            sigma[2] * normal(&mut rng),
        ];
        let at = match kind {
            Kind::Floating => [start.at[0], channel.surface, start.at[2]],
            _ => start.at,
        };
        let velocity = if kind == Kind::Floating {
            [channel.surface_speed(), 0.0]
        } else {
            [0.0; 2]
        };
        Self {
            kind,
            start,
            rng,
            clock: start.born,
            at,
            velocity,
            turb,
            spin: 0.0,
            yaw: start.yaw,
            lift: 0.0,
            moving: false,
            roll: 0.0,
            afloat: None,
            stay,
        }
    }

    /// Where and when the object started.
    #[must_use]
    pub fn start(&self) -> &Start {
        &self.start
    }

    /// Pose at time `now`, or `None` once a bubble has burst.
    pub fn pose(&mut self, waters: &Waters, now: f32) -> Option<Pose> {
        if now < self.clock {
            *self = Self::new(self.kind, waters.channel, self.start);
        }
        while self.clock + STEP <= now {
            self.step(waters, Seconds(STEP));
            self.clock += STEP;
        }
        let mut last = self.clone();
        last.step(waters, Seconds((now - self.clock).max(0.0)));
        last.shown(waters)
    }

    fn step(&mut self, waters: &Waters, dt: Seconds) {
        match self.kind {
            Kind::Floating => self.float(waters, dt),
            Kind::Sunk => self.creep(waters, dt),
            Kind::Bubble => self.rise(waters, dt),
        }
    }

    /// Advances the turbulent fluctuation by `dt` with the intensity at `height`; the vertical part decorrelates
    /// faster.
    fn stir(&mut self, channel: &Channel, height: f32, dt: Seconds) {
        let sigma = channel.turbulence_at(height);
        let time = channel.eddy_time();
        self.turb = [
            wander(self.turb[0], sigma[0], time, dt, &mut self.rng),
            wander(self.turb[1], sigma[1], 0.5 * time, dt, &mut self.rng),
            wander(self.turb[2], sigma[2], time, dt, &mut self.rng),
        ];
    }

    /// Flow and vorticity of the vortex streets at the current position.
    fn swirl(&self, waters: &Waters) -> ([f32; 2], f32) {
        waters.wakes.iter().fold(([0.0; 2], 0.0), |(v, o), w| {
            let (flow, vorticity) = w.flow(waters.channel, (self.at[0], self.at[2]), self.clock);
            ([v[0] + flow[0], v[1] + flow[1]], o + vorticity)
        })
    }

    fn float(&mut self, waters: &Waters, dt: Seconds) {
        let channel = waters.channel;
        self.stir(channel, channel.surface, dt);
        self.spin = wander(self.spin, LEAF_SPIN, LEAF_SPIN_TIME, dt, &mut self.rng);
        let (swirl, vorticity) = self.swirl(waters);
        let target = [
            channel.surface_speed() + self.turb[0] + swirl[0],
            self.turb[2] + swirl[1],
        ];
        self.velocity = [
            follow(self.velocity[0], target[0], LEAF_LAG, dt),
            follow(self.velocity[1], target[1], LEAF_LAG, dt),
        ];
        self.at[0] += self.velocity[0] * dt.0;
        self.at[2] += self.velocity[1] * dt.0;
        // A small floating object spins at half the vorticity of the surrounding water.
        self.yaw += (0.5 * vorticity + self.spin) * dt.0;
    }

    fn creep(&mut self, waters: &Waters, dt: Seconds) {
        let channel = waters.channel;
        let near = channel.surface - channel.depth + SUNK_FLOW_AT;
        self.stir(channel, near, dt);
        let mean = channel.speed_at(near);
        let flow = mean + self.turb[0];
        self.moving = if self.moving {
            flow > SUNK_STOP * mean
        } else {
            flow > SUNK_GO * mean
        };
        let [mut vx, mut vz] = self.velocity;
        if self.moving {
            vx = follow(vx, flow, SUNK_LAG, dt);
            vz = follow(vz, self.turb[2], SUNK_LAG, dt);
            // Upward turbulence lifts the leaf; its waterlogged weight sinks it.
            self.lift = (self.lift + (self.turb[1] - SUNK_SETTLE) * dt.0).clamp(0.0, SUNK_HOP);
        } else {
            vx = follow(vx, 0.0, SUNK_BRAKE, dt);
            vz = follow(vz, 0.0, SUNK_BRAKE, dt);
            self.lift = (self.lift - SUNK_SETTLE * dt.0).max(0.0);
        }
        self.at[0] += vx * dt.0;
        self.at[2] += vz * dt.0;
        // On hitting a stone, push back to the edge and keep only the velocity along it.
        for &(c, r) in waters.stones {
            let (dx, dz) = (self.at[0] - c[0], self.at[2] - c[1]);
            let d = (dx * dx + dz * dz).sqrt();
            if d < r && d > f32::EPSILON {
                let (nx, nz) = (dx / d, dz / d);
                self.at[0] = c[0] + nx * r;
                self.at[2] = c[1] + nz * r;
                let inward = (vx * nx + vz * nz).min(0.0);
                vx -= inward * nx;
                vz -= inward * nz;
            }
        }
        self.velocity = [vx, vz];
        self.roll += (vx * vx + vz * vz).sqrt() * dt.0 / SUNK_CHORD * PI;
        // Sideways drift also turns the leaf a little.
        self.yaw += vz * dt.0 * SUNK_TURN;
    }

    fn rise(&mut self, waters: &Waters, dt: Seconds) {
        let channel = waters.channel;
        let top = channel.surface - 0.0005 * self.start.size;
        self.stir(channel, self.at[1], dt);
        // A small bubble has little inertia and follows the surrounding water at once.
        let mut vx = channel.speed_at(self.at[1]) + self.turb[0];
        let mut vz = self.turb[2];
        if let Some(since) = self.afloat.as_mut() {
            *since += dt.0;
            let (swirl, _) = self.swirl(waters);
            vx += swirl[0];
            vz += swirl[1];
        } else {
            self.at[1] = (self.at[1] + (rise_speed(self.start.size) + self.turb[1]) * dt.0).min(top);
            if self.at[1] >= top {
                self.afloat = Some(0.0);
            }
        }
        self.at[0] += vx * dt.0;
        self.at[2] += vz * dt.0;
    }

    fn shown(&self, waters: &Waters) -> Option<Pose> {
        match self.kind {
            Kind::Floating => Some(Pose {
                at: self.at,
                yaw: self.yaw,
                pitch: 0.0,
                size: 1.0,
            }),
            Kind::Sunk => {
                let channel = waters.channel;
                let mean = channel.speed_at(channel.surface - channel.depth + SUNK_FLOW_AT);
                let speed = (self.velocity[0] * self.velocity[0] + self.velocity[1] * self.velocity[1]).sqrt();
                let flip = SUNK_FLIP * (speed / mean.max(f32::EPSILON)).min(1.0) * self.roll.sin();
                let floor = (waters.floor)(self.at[0], self.at[2]);
                Some(Pose {
                    at: [self.at[0], floor + SUNK_REST + self.lift, self.at[2]],
                    yaw: self.yaw,
                    pitch: flip,
                    size: 1.0,
                })
            }
            Kind::Bubble => {
                let size = match self.afloat {
                    Some(since) if since >= self.stay => return None,
                    Some(since) => ((self.stay - since) / BUBBLE_POP).min(1.0),
                    None => 1.0,
                };
                Some(Pose {
                    at: self.at,
                    yaw: 0.0,
                    pitch: 0.0,
                    size,
                })
            }
        }
    }
}

/// Waters without stones.
fn open_waters<'a>(channel: &'a Channel, wakes: &'a [Wake], floor: &'a dyn Fn(f32, f32) -> f32) -> Waters<'a> {
    Waters {
        channel,
        wakes,
        floor,
        stones: &[],
    }
}

/// Pose at time `now` of a floating leaf released at `start`, carried through the vortex streets `wakes`.
#[must_use]
pub fn floating_leaf(channel: &Channel, wakes: &[Wake], start: &Start, now: f32) -> Pose {
    let flat = |_: f32, _: f32| 0.0;
    Drifter::new(Kind::Floating, channel, *start)
        .pose(&open_waters(channel, wakes, &flat), now)
        .unwrap_or(Pose {
            at: start.at,
            yaw: start.yaw,
            pitch: 0.0,
            size: 1.0,
        })
}

/// Pose at time `now` of a sunken leaf released at `start`, over the bed height `floor` and among `stones`.
#[must_use]
pub fn sunk_leaf(
    channel: &Channel,
    start: &Start,
    floor: &dyn Fn(f32, f32) -> f32,
    stones: &[([f32; 2], f32)],
    now: f32,
) -> Pose {
    let waters = Waters {
        stones,
        ..open_waters(channel, &[], floor)
    };
    Drifter::new(Kind::Sunk, channel, *start)
        .pose(&waters, now)
        .unwrap_or(Pose {
            at: start.at,
            yaw: start.yaw,
            pitch: 0.0,
            size: 1.0,
        })
}

/// Pose at time `now` of a bubble of diameter `start.size` mm released at `start`; `None` once it has burst.
#[must_use]
pub fn bubble(channel: &Channel, wakes: &[Wake], start: &Start, now: f32) -> Option<Pose> {
    let flat = |_: f32, _: f32| 0.0;
    Drifter::new(Kind::Bubble, channel, *start).pose(&open_waters(channel, wakes, &flat), now)
}
