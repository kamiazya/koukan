//! Schools of fish ([`School`]). The mind is [`SCHOOL_MIND`], a combination of parts, and the body
//! is [`super::body::Fish`].
//!
//! A school follows three rules (the boids of Reynolds 1987): move away from companions that are
//! too close, match the direction of nearby companions, and move toward their center. Fish see
//! companions only within a few body lengths. A school is not one mass but several groups that
//! split and merge (Pitcher's fission and fusion of schools). Each fish belongs to one of up to
//! [`GROUPS`] groups, and each group has its own goal. A fish joins another group when most of its
//! nearby companions belong to it, and now and then a large group splits in two. Coordinates are in
//! meters with y up.

use super::body::{Fish, Gait};
use super::clock::{Stepping, Timer, spread};
use koukan_util::units::Seconds;

use super::mind::{Accelerate, All, Mind};
use super::parts::{
    Align, Bounds, Chance, Cohere, Contain, Flock, Goal, Jitter, Level, Near, Region, Seek, Sense, Separate,
};
use super::v3::{V3, Vec3};
use koukan_util::rng::Rng;

/// How a schooling species moves: typical body length (m) and usual speed (body lengths per
/// second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schooling {
    pub length: f32,
    pub cruise: f32,
}
use crate::motion::turning::{Turning, observe};

/// Largest number of groups.
pub const GROUPS: usize = 4;

/// Distances within which a fish sees companions, and within which it moves away from them (body
/// lengths).
const SEE: f32 = 4.0;
const APART: f32 = 1.8;
/// Slowest and fastest swimming speeds (body lengths per second) of a species whose usual speed is
/// [`REFERENCE_CRUISE`]. Other species scale them by the ratio of the usual speeds.
pub const MIN_SPEED: f32 = 0.8;
pub const MAX_SPEED: f32 = 2.2;
/// The usual speed (body lengths per second) for which [`MIN_SPEED`] and [`MAX_SPEED`] are given.
pub const REFERENCE_CRUISE: f32 = 1.5;
pub const TURN_RATE: f32 = 2.4;
pub const SCHOOL_PITCH: f32 = 0.35;
/// How a schooling fish swims (the same for every species).
pub const SCHOOL_GAIT: Gait = Gait {
    turn: TURN_RATE,
    pitch_rate: 0.8,
    max_pitch: SCHOOL_PITCH,
    pivot: 0.25,
    speed_ease: 2.0,
    beats_per_length: 1.2,
    turning: Turning::Cruise,
};
/// Longest single step in seconds. Longer times are divided equally, up to 50 steps, so that motion
/// does not jump after a pause.
pub const MAX_STEP: f32 = 0.1;
pub const STEPPING: Stepping = Stepping::Subdivide {
    max: Seconds(MAX_STEP),
    cap: Seconds(MAX_STEP * 50.0),
};

/// The mind of a school: separate, align, cohere (more strongly in the vertical, as schools are
/// flat), seek the group's goal, turn back at the edge of the region, damp vertical movement, and
/// jitter.
pub type SchoolMind = Accelerate<All<(Separate, Align, Cohere, Seek, Contain, Level, Jitter)>>;
pub const SCHOOL_MIND: SchoolMind = Accelerate(All((
    Separate(1.6),
    Align(1.1),
    Cohere {
        across: 0.35,
        level: 1.4,
    },
    Seek(0.3),
    Contain {
        edge: 0.8,
        strength: 8.0,
    },
    Level(0.8),
    Jitter([0.05, 0.02, 0.05]),
)));

/// Seconds between regroupings; shortest time between splits and its random extra (seconds);
/// smallest group that splits; and how many companions nearby are needed to join their group.
const REGROUP: Seconds = Seconds(1.0);
const SPLIT_MIN: f32 = 15.0;
const SPLIT_SPREAD: f32 = 25.0;
const SPLIT_SIZE: usize = 20;
const JOIN: usize = 3;
/// Rates at which a group's goal circles the region on each axis (radians per second), and how much
/// they grow from group to group.
const GOAL_SPEED: [f32; 3] = [0.05, 0.07, 0.04];
const GOAL_SPREAD: f32 = 0.35;

/// A school, made of groups that split and merge.
#[derive(Clone, Debug)]
pub struct School {
    fish: Vec<Fish>,
    /// The fish before this step, used to look at companions (kept to avoid allocating at every
    /// step).
    before: Vec<Fish>,
    /// Group number of each fish.
    group: Vec<usize>,
    region: Region,
    rng: Rng,
    time: f32,
    /// Phase of each group's goal, which moves slowly around the region. The rates differ, so the
    /// groups drift apart and together.
    phase: [[f32; 3]; GROUPS],
    /// Seconds until the next regrouping and the next split.
    regroup: Timer,
    split: Timer,
    /// Ratio of this species' usual speed to [`REFERENCE_CRUISE`].
    pace: f32,
    /// Activity by day and night (see [`super::diel`]; 1 is awake). A resting school swims slower
    /// and lower in the region.
    activity: f32,
    /// Water current (m/s), which carries the fish while they swim.
    current: V3,
    /// Shelter to retreat to when at rest. Without one, the school only sinks toward the bottom of
    /// the region.
    shelter: Option<V3>,
}

/// How much the region shrinks when the school is fully at rest at its shelter, as a fraction.
const SHELTER_SHRINK: f32 = 0.6;

/// How far below the center a resting school settles, as a fraction of the region's half height.
const REST_LOW: f32 = 0.8;

/// The context as one fish of the school sees it (read by the parts of the mind).
struct Schooler<'a> {
    me: &'a Fish,
    pace: f32,
    near: Near,
    goal: V3,
    region: Region,
    rng: &'a mut Rng,
    dt: Seconds,
}

impl Sense for Schooler<'_> {
    fn me(&self) -> &Fish {
        self.me
    }

    fn dt(&self) -> Seconds {
        self.dt
    }

    fn speeds(&self) -> (f32, f32) {
        (MIN_SPEED * self.pace, MAX_SPEED * self.pace)
    }

    fn max_pitch(&self) -> f32 {
        SCHOOL_GAIT.max_pitch
    }
}

impl Flock for Schooler<'_> {
    fn near(&self) -> &Near {
        &self.near
    }
}

impl Goal for Schooler<'_> {
    fn goal(&self) -> V3 {
        self.goal
    }
}

impl Bounds for Schooler<'_> {
    fn region(&self) -> Region {
        self.region
    }
}

impl Chance for Schooler<'_> {
    type Dice = Rng;

    fn rng(&mut self) -> &mut Rng {
        self.rng
    }
}

impl School {
    /// Creates a school of `count` fish of the species `kind` near the middle of `region`, from the
    /// seed `seed`. Body lengths vary around the typical one. The fish start in two groups.
    #[must_use]
    pub fn new(seed: u64, count: usize, region: Region, kind: &Schooling) -> Self {
        let length = kind.length;
        let pace = kind.cruise / REFERENCE_CRUISE;
        let mut rng = Rng::new(seed);
        let heading = rng.next_f32() * std::f32::consts::TAU;
        let mut fish = Vec::with_capacity(count);
        let mut group = Vec::with_capacity(count);
        let mut phase = [[0.0; 3]; GROUPS];
        for p in &mut phase {
            *p = [rng.next_f32() * 6.0, rng.next_f32() * 6.0, rng.next_f32() * 6.0];
        }
        for i in 0..count {
            let g = i % 2;
            // The two groups start on the left and right sides of the region.
            let side = if g == 0 { -0.4 } else { 0.4 };
            let r = [rng.signed(), rng.signed() * 0.4, rng.signed()];
            let pos = region.center.add([
                (side + r[0] * 0.3) * region.half[0],
                r[1] * region.half[1],
                r[2] * region.half[2] * 0.4,
            ]);
            let l = length * (0.85 + 0.3 * rng.next_f32());
            let beat = rng.next_f32();
            fish.push(Fish::new(
                pos,
                heading + if g == 0 { 0.0 } else { 1.0 },
                l,
                l * 1.2 * pace,
                beat,
            ));
            group.push(g);
        }
        let split = Timer::new(Seconds(spread(&mut rng, SPLIT_MIN, SPLIT_SPREAD)));
        Self {
            before: Vec::with_capacity(fish.len()),
            fish,
            group,
            region,
            rng,
            time: 0.0,
            phase,
            regroup: Timer::new(REGROUP),
            split,
            pace,
            activity: 1.0,
            current: [0.0; 3],
            shelter: None,
        }
    }

    /// Puts the school in a current `current` (m/s). The current carries the fish while they swim.
    /// The rules of the mind are unchanged, so to hold its place a fish has to head into the
    /// current and swim at its speed (the rheotaxis of river fish). A mind that adds up
    /// accelerations ([`Accelerate`]) builds up the speed that cancels the current. The current
    /// acting on the fish is scaled by the activity: a resting school stays low, where the flow is
    /// weaker, and its top speed falls by the same factor.
    #[must_use]
    pub fn in_current(mut self, current: V3) -> Self {
        self.current = current;
        self
    }

    /// The region the fish swim in now. A school with a shelter moves to a smaller region around it
    /// as it comes to rest; otherwise the edge of the daytime region would keep it from reaching
    /// the shelter.
    fn resting_region(&self) -> Region {
        let Some(s) = self.shelter else {
            return self.region;
        };
        let rest = super::diel::rest(self.activity);
        let (c, h) = (self.region.center, self.region.half);
        Region {
            center: std::array::from_fn(|k| c[k] + (s[k] - c[k]) * rest),
            half: std::array::from_fn(|k| h[k] * (1.0 - SHELTER_SHRINK * rest)),
        }
    }

    /// Lets the school retreat to `shelter` when it rests, as damselfish that hover above a reef by
    /// day do among corals and rocks at night.
    #[must_use]
    pub fn sheltering(mut self, shelter: V3) -> Self {
        self.shelter = Some(shelter);
        self
    }

    /// Sets the activity (see [`super::diel::activity`]; 1 is awake). Clamped to
    /// [`super::diel::RESTING`] to 1.
    pub fn set_activity(&mut self, activity: f32) {
        self.activity = activity.clamp(super::diel::RESTING, 1.0);
    }

    #[must_use]
    pub fn fish(&self) -> &[Fish] {
        &self.fish
    }

    /// Mutable access to the fish, for placing them from outside.
    pub fn fish_mut(&mut self) -> &mut [Fish] {
        &mut self.fish
    }

    #[must_use]
    pub fn region(&self) -> Region {
        self.region
    }

    #[must_use]
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Group number of fish `i`, from 0 to [`GROUPS`] − 1, or None if there is no such fish.
    #[must_use]
    pub fn group_of(&self, i: usize) -> Option<usize> {
        self.group.get(i).copied()
    }

    /// How well group `g` is aligned: 1 when all of its fish face the same way, and 0 when it is
    /// empty.
    #[must_use]
    pub fn polarization_of(&self, g: usize) -> f32 {
        let mut n = 0u16;
        let mut sum = [0.0; 3];
        for (f, _) in self.fish.iter().zip(&self.group).filter(|(_, k)| **k == g) {
            sum = sum.add(f.heading());
            n = n.saturating_add(1);
        }
        if n == 0 { 0.0 } else { sum.length() / f32::from(n) }
    }

    /// Advances by `dt` seconds. Long times are divided equally into steps of at most [`MAX_STEP`]
    /// (see [`STEPPING`]). Does nothing if `dt` is zero, negative or not finite.
    pub fn update(&mut self, dt: Seconds) {
        STEPPING.run(dt, |step| self.step(step));
    }

    /// The goal of group `g`: a slow Lissajous path in the region, at a rate that differs a little
    /// between groups.
    #[expect(clippy::many_single_char_names, reason = "symbols of the path formula")]
    fn goal(&self, g: usize) -> V3 {
        let (c, h) = (self.region.center, self.region.half);
        let p = self.phase[g];
        #[expect(clippy::cast_precision_loss, reason = "from 0 to 3")]
        let k = 1.0 + GOAL_SPREAD * g as f32 / GROUPS as f32;
        let t = self.time * k;
        let y = c[1] + h[1] * 0.3 * (t * GOAL_SPEED[1] + p[1]).sin();
        // A resting school moves toward the bottom of the region, or to its shelter if it has one.
        let rest = super::diel::rest(self.activity);
        let low = c[1] - h[1] * REST_LOW;
        let roam = [
            c[0] + h[0] * 0.6 * (t * GOAL_SPEED[0] + p[0]).sin(),
            y + (low - y) * rest,
            c[2] + h[2] * 0.6 * (t * GOAL_SPEED[2] + p[2]).cos(),
        ];
        match self.shelter {
            Some(s) => {
                let day = [roam[0], y, roam[2]];
                std::array::from_fn(|k| day[k] + (s[k] - day[k]) * rest)
            }
            None => roam,
        }
    }

    fn step(&mut self, dt: Seconds) {
        // The goals also move more slowly while the school rests.
        self.time += dt.0 * self.activity;
        let goals: [V3; GROUPS] = std::array::from_fn(|g| self.goal(g));
        let region = self.resting_region();
        self.before.clone_from(&self.fish);
        for (i, f) in self.fish.iter_mut().enumerate() {
            let mut c = Schooler {
                me: &self.before[i],
                pace: self.pace * self.activity,
                near: Near::around(i, &self.before, SEE, APART),
                goal: goals[self.group[i].min(GROUPS - 1)],
                region,
                rng: &mut self.rng,
                dt,
            };
            if let Some(want) = SCHOOL_MIND.want(&mut c) {
                f.follow(want, &SCHOOL_GAIT, dt);
            }
            // Arc check. The body's direction is relative to the water, so drift with the current
            // is left out.
            let turning = SCHOOL_GAIT.turning;
            observe(
                &|| format!("fish {i} of the school"),
                self.before[i].track(turning),
                f.track(turning),
                dt,
            );
            // A resting fish stays where the flow is weak, so the current is scaled by the same
            // factor as its swimming speed.
            f.pos = f.pos.add(self.current.scale(dt.0 * self.activity));
        }
        if self.regroup.tick(dt, || REGROUP) {
            self.regroup();
        }
        let rng = &mut self.rng;
        if self.split.tick(dt, || Seconds(spread(rng, SPLIT_MIN, SPLIT_SPREAD))) {
            self.split();
        }
    }

    /// Merging: a fish joins another group when more of its nearby companions belong to it than to
    /// its own.
    fn regroup(&mut self) {
        let next: Vec<usize> = (0..self.fish.len())
            .map(|i| {
                let f = &self.fish[i];
                let mut near = [0usize; GROUPS];
                for (k, o) in self.fish.iter().enumerate() {
                    if k != i && f.pos.sub(o.pos).length() < SEE * f.length {
                        near[self.group[k].min(GROUPS - 1)] += 1;
                    }
                }
                let own = self.group[i].min(GROUPS - 1);
                let (best, n) = near
                    .iter()
                    .enumerate()
                    .max_by_key(|(g, n)| (**n, usize::from(*g == own)))
                    .unwrap_or((own, &0));
                if best != own && *n >= JOIN && *n > near[own] {
                    best
                } else {
                    own
                }
            })
            .collect();
        self.group = next;
    }

    /// Splitting: if the largest group has at least [`SPLIT_SIZE`] fish and a group number is free,
    /// divides it in half along a random horizontal direction and gives one half a goal of its own.
    fn split(&mut self) {
        let mut count = [0usize; GROUPS];
        for &g in &self.group {
            count[g.min(GROUPS - 1)] += 1;
        }
        let Some((big, &n)) = count.iter().enumerate().max_by_key(|(_, n)| **n) else {
            return;
        };
        let Some(free) = count.iter().position(|&n| n == 0) else {
            return;
        };
        if n < SPLIT_SIZE {
            return;
        }
        let a = self.rng.next_f32() * std::f32::consts::TAU;
        let axis = [a.cos(), 0.0, a.sin()];
        let members: Vec<usize> = (0..self.fish.len()).filter(|&i| self.group[i] == big).collect();
        let mut along: Vec<f32> = members.iter().map(|&i| self.fish[i].pos.dot(axis)).collect();
        along.sort_by(f32::total_cmp);
        let middle = along[along.len() / 2];
        for &i in &members {
            if self.fish[i].pos.dot(axis) > middle {
                self.group[i] = free;
            }
        }
        // The new group's goal starts half a turn out of phase with that of the group it left.
        let p = self.phase[big];
        self.phase[free] = [p[0] + std::f32::consts::PI, p[1], p[2] + std::f32::consts::PI];
    }

    /// A digest of the state of the motion (the same seed and the same inputs give the same value).
    #[must_use]
    pub fn digest(&self) -> u64 {
        koukan_util::digest::debug_digest(self)
    }
}
