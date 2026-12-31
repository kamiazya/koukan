//! How fish turn, what they want, and how a school splits and merges (`motion`), against what their documentation says. The
//! arc rule over whole swims is in `school.rs`.
#![cfg(feature = "motion")]

use koukan_nature::motion::{
    body::Fish,
    clock::{FRAME, FRAME_LIMIT, PAUSE_LIMIT, Stepping, Timer, beat, ease, ease_over, per_frame, spread},
    diel::RESTING,
    mind::{Accelerate, All, First, Mind, Steer, Want},
    parts::{
        Align, Approach, Arrive, Bounds, Chance, Cohere, Contain, Flock, Goal, Hover, Jitter, Level, Near, Region, Seek, Sense,
        Separate, Target,
    },
    rule::{Flow, Rule, Seq},
    school::{GROUPS, SCHOOL_GAIT, School, Schooling},
    swim::{Swimmer, aim, facing},
    turning::{TURN_WAY, Track, Turning, check, hold, max_rate, way_on},
};
use koukan_util::{rng::Rng, units::Seconds};
use std::f32::consts::{FRAC_PI_2, PI};

fn close(a: [f32; 3], b: [f32; 3], within: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= within)
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// Heading 0 is +x, a quarter turn is +z, and a positive pitch is head up.
#[test]
fn headings_and_directions() {
    assert!(close(facing(0.0, 0.0), [1.0, 0.0, 0.0], 1e-6));
    assert!(close(facing(FRAC_PI_2, 0.0), [0.0, 0.0, 1.0], 1e-6));
    assert!(close(facing(0.3, FRAC_PI_2), [0.0, 1.0, 0.0], 1e-6));
    for heading in [-3.0, -1.2, 0.0, 0.7, 2.9] {
        for pitch in [-1.4, -0.3, 0.0, 0.5, 1.5] {
            let d = facing(heading, pitch);
            assert!((far(d, [0.0; 3]) - 1.0).abs() < 1e-6);
            let (h, p) = aim(d.map(|v| v * 3.0), 2.0).unwrap();
            assert!((h - heading).abs() < 1e-5 && (p - pitch).abs() < 1e-5);
            let (h, p) = aim(d, 0.35).unwrap();
            assert!((h - heading).abs() < 1e-5 && (p - pitch.clamp(-0.35, 0.35)).abs() < 1e-5);
        }
    }
    assert_eq!(aim([0.0; 3], 1.0), None);
    assert_eq!(aim([1e-7, -1e-7, 0.0], 1.0), None);
    assert!(aim([0.0, 1e-3, 0.0], 1.0).is_some() && aim([0.0, 0.0, 1e-3], 1.0).is_some());
}

/// To turn by 90° or more, a fish wants at least `TURN_WAY` body lengths per second, and less for a smaller turn.
#[test]
fn a_slow_fish_moves_forward_to_turn() {
    for length in [0.05, 0.4] {
        for (off, share) in [(0.0, 0.0), (FRAC_PI_2 / 2.0, 0.5), (FRAC_PI_2, 1.0), (3.0, 1.0)] {
            for off in [off, -off] {
                assert!((way_on(0.0, off, length) - share * TURN_WAY * length).abs() < 1e-7);
                assert!((way_on(1.0, off, length) - 1.0).abs() < 1e-7);
            }
        }
    }
    // A fish at rest that wants to turn does so, on an arc, and not on the spot
    let mut fish = Fish::new([0.0; 3], 1.0, 0.1, 0.0, 0.0);
    // It speeds up for the angle that is left, also for the pitch alone. Here half a quarter turn
    for (heading, pitch) in [(1.0 + PI / 4.0, 0.0), (1.0 - PI / 4.0, 0.0), (1.0, PI / 4.0)] {
        let want = Want::builder().aim((heading, pitch)).speed(0.0).build();
        let (mut one, step) = (fish, 0.01);
        one.follow(want, &SCHOOL_GAIT, Seconds(step));
        let speed = 0.5 * TURN_WAY * one.length * SCHOOL_GAIT.speed_ease * step;
        assert!((one.speed / speed - 1.0).abs() < 1e-4, "{one:?}");
        let mut pitched = fish;
        pitched.pitch = 0.2;
        let want = Want::builder().aim((heading, pitch + 0.2)).speed(0.0).build();
        pitched.follow(want, &SCHOOL_GAIT, Seconds(step));
        assert!((pitched.speed / speed - 1.0).abs() < 1e-4, "{pitched:?}");
    }
    let want = Want::builder().aim((3.0, 0.0)).speed(0.0).build();
    for _ in 0..3000 {
        let before = fish.track(Turning::Cruise);
        fish.follow(want, &SCHOOL_GAIT, Seconds(1.0 / 60.0));
        check(before, fish.track(Turning::Cruise), Seconds(1.0 / 60.0)).unwrap();
    }
    assert!((fish.yaw - 3.0).abs() < 0.05, "{fish:?}");
    assert!(far(fish.pos, [0.0; 3]) > 0.25 * fish.length, "{fish:?}");
    assert!(close(Swimmer::facing(&mut fish), facing(fish.yaw, fish.pitch), 0.0));
    for (speed, length) in [(0.0, 0.1), (-1.0, 0.1), (1.0, 0.0), (1.0, -0.1)] {
        assert!(max_rate(speed, length, Turning::Cruise).abs() < 1e-9);
    }
}

fn track(heading: f32, pitch: f32, x: f32) -> Track {
    Track::builder()
        .heading(heading)
        .pitch(pitch)
        .speed(0.2)
        .length(0.1)
        .turning(Turning::Cruise)
        .pos([x, 0.0, 0.0])
        .build()
}

/// The check allows distance ÷ (radius × length), and `hold` reduces a turn to it: a fish that hardly moved hardly turns.
#[test]
fn a_held_fish_does_not_turn_on_the_spot() {
    let dt = Seconds(0.1);
    // At 0.2 m/s for 0.1 s and a radius of 0.25 × 0.1 m, 0.8 radians
    let allowed = max_rate(0.2, 0.1, Turning::Cruise) * dt.0;
    assert!((allowed - 0.8).abs() < 1e-6);
    let from = track(3.0, 0.1, 0.0);
    for sign in [1.0, -1.0] {
        assert!(check(from, track(3.0 + sign * 0.79, 0.1, 0.02), dt).is_ok());
        let spin = check(from, track(3.0 + sign * 0.82, 0.1, 0.02), dt).unwrap_err();
        assert!((spin.turned - 0.82).abs() < 1e-5 && (spin.allowed - 0.8).abs() < 2e-3);
        // The heading may wrap around
        assert!(check(from, track(3.0 + sign * 0.79 - 2.0 * PI, 0.1, 0.02), dt).is_ok());
        assert!(check(from, track(3.0, 0.1 + sign * 0.82, 0.02), dt).is_err());
    }
    // Twice the distance moved also limits it: 0.4 radians for 5 mm
    assert!(check(from, track(3.39, 0.1, 0.005), dt).is_ok());
    assert!(check(from, track(3.41, 0.1, 0.005), dt).is_err());
    assert!(check(from, track(3.41, 0.1, 0.005), Seconds(0.0)).is_ok());
    // A sharper kind of turn in either pose counts
    let mut sharp = track(3.41, 0.1, 0.005);
    sharp.turning = Turning::Escape;
    assert!(check(from, sharp, dt).is_ok() && check(sharp, from, dt).is_ok());

    // Free turns stay as they are
    let free = track(3.3, 0.2, 0.005);
    assert_eq!(hold(from, free), (3.3, 0.2));
    // One that is too large keeps the ratio of heading and pitch
    for (yaw, pitch) in [(1.0, 0.0), (-1.0, 0.3), (0.2, -0.9), (1.2, 1.2)] {
        let after = track(3.0 + yaw, 0.1 + pitch, 0.005);
        let (h, p) = hold(from, after);
        let turned = [(h - 3.0 + PI).rem_euclid(2.0 * PI) - PI, p - 0.1];
        let k = 0.4 / f32::max(f32::abs(yaw), f32::abs(pitch));
        assert!((turned[0] - k * yaw).abs() < 1e-5 && (turned[1] - k * pitch).abs() < 1e-5, "{turned:?}");
        assert!(h.abs() <= PI);
        let held = track(h, p, 0.005);
        assert!(check(from, held, dt).is_ok());
    }
    assert_eq!(hold(from, track(4.0, 0.5, 0.0)), (3.0, 0.1));
    // The sharper kind of turn, in either pose, leaves 1 radian for 5 mm. So does the way moved, not the place
    let mut sharp = from;
    sharp.turning = Turning::Escape;
    for (mut a, mut b) in [(from, track(4.5, 0.1, 0.005)), (sharp, track(4.5, 0.1, 0.005))] {
        if a.turning == Turning::Cruise {
            b.turning = Turning::Escape;
        }
        for track in [&mut a, &mut b] {
            track.pos = track.pos.map(|v| v + 0.7);
        }
        assert!((hold(a, b).0 - (4.0 - 2.0 * PI)).abs() < 1e-4, "{:?}", hold(a, b));
    }
}

/// With the feature `watch`, a turn on the spot stops the program, and the message names the fish.
#[cfg(feature = "watch")]
#[test]
#[should_panic(expected = "the fish turned on the spot (the small one)")]
fn a_turn_on_the_spot_is_reported() {
    use koukan_nature::motion::turning::observe;
    observe(&|| "one on an arc".to_owned(), track(3.0, 0.1, 0.0), track(3.1, 0.1, 0.02), Seconds(0.1));
    observe(&|| "the small one".to_owned(), track(3.0, 0.1, 0.0), track(4.0, 0.1, 0.0), Seconds(0.1));
}

/// Frames are cut after a pause, and divided into equal steps.
#[test]
fn time_is_cut_and_divided() {
    let cut = Stepping::Truncate { max: Seconds(0.1) };
    let parts = |how: Stepping, dt: f32| {
        let mut all = Vec::new();
        how.run(Seconds(dt), |s| all.push(s.0));
        all
    };
    for (dt, short, long) in [(0.04, 0.04, 0.04), (0.2, 0.1, 0.2), (3.0, 0.1, PAUSE_LIMIT.0)] {
        assert_eq!(cut.clip(Seconds(dt)), Some(Seconds(short)));
        assert_eq!(FRAME.clip(Seconds(dt)), Some(Seconds(long)));
        assert_eq!(FRAME.frame(Seconds(dt)), Seconds(long));
        assert_eq!(parts(cut, dt), [short]);
        let steps = parts(FRAME, dt);
        assert!((steps.iter().sum::<f32>() - long).abs() < 1e-6);
        assert!(steps.iter().all(|s| s.to_bits() == steps[0].to_bits() && *s <= FRAME_LIMIT.0 + 1e-6));
        assert!(steps.len() < 4);
    }
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        for how in [cut, FRAME] {
            assert_eq!(how.clip(Seconds(dt)), None);
            assert_eq!(how.frame(Seconds(dt)), Seconds::ZERO);
            assert!(parts(how, dt).is_empty());
        }
    }
}

/// A timer rings once each time it runs out. Easing approaches exponentially and does not overshoot. A tail beats
/// `per_length` times in each body length.
#[test]
fn timers_easing_and_tail_beats() {
    let mut timer = Timer::new(Seconds(1.0));
    let rings = (0..80)
        .filter(|_| timer.tick(Seconds(0.125), || Seconds(2.0)))
        .collect::<Vec<_>>();
    assert_eq!(rings, [7, 23, 39, 55, 71]);

    let (mut a, mut b) = (5.0, 5.0);
    for _ in 0..2000 {
        ease_over(&mut a, 1.0, Seconds(0.5), Seconds(0.0005));
        ease(&mut b, 1.0, 2.0, Seconds(0.0005));
    }
    let want = 1.0 + 4.0 * (-2.0_f32).exp();
    assert!((a - want).abs() < 2e-3 && (b - want).abs() < 2e-3, "{a} {b} {want}");
    ease_over(&mut a, 3.0, Seconds(0.5), Seconds(9.0));
    ease(&mut b, 3.0, 2.0, Seconds(9.0));
    assert!((a - 3.0).abs() < 1e-6 && (b - 3.0).abs() < 1e-6);

    // No time, no movement; a frame of 1/30 s moves by just `k`, also when its length is slightly rounded
    for k in [0.1_f32, 0.35, 0.8] {
        assert!(per_frame(k, Seconds(0.0)).abs() < 1e-9);
        for dt in [1.0 / 30.0, 0.033_32, 0.033_35] {
            assert_eq!(per_frame(k, Seconds(dt)).to_bits(), k.to_bits());
        }
    }
    let (mut rng, mut same) = (Rng::new(9), Rng::new(9));
    for _ in 0..100 {
        let want = 15.0 + 25.0 * same.next_f32();
        assert!((spread(&mut rng, 15.0, 25.0) - want).abs() < 1e-5);
    }

    // 3 body lengths at 1.2 beats each
    let mut phase = 0.0;
    for _ in 0..100 {
        phase = beat(phase, 0.15, 0.1, 1.2, Seconds(0.02));
        assert!((0.0..1.0).contains(&phase));
    }
    assert!((phase - 0.6).abs() < 1e-4, "{phase}");
}

/// Everything a part of a mind can ask for.
struct Scene {
    me: Fish,
    near: Near,
    goal: [f32; 3],
    region: Region,
    rng: Rng,
}

impl Scene {
    fn new(me: Fish, others: &[Fish]) -> Self {
        let mut all = vec![me];
        all.extend(others);
        Self {
            me,
            near: Near::around(0, &all, 4.0, 1.8),
            goal: [0.0; 3],
            region: Region {
                center: [1.0, 2.0, 3.0],
                half: [2.0, 1.0, 4.0],
            },
            rng: Rng::new(1),
        }
    }
}

impl Sense for Scene {
    fn me(&self) -> &Fish {
        &self.me
    }
    fn dt(&self) -> Seconds {
        Seconds(0.5)
    }
    fn speeds(&self) -> (f32, f32) {
        (0.8, 2.2)
    }
    fn max_pitch(&self) -> f32 {
        0.35
    }
}
impl Flock for Scene {
    fn near(&self) -> &Near {
        &self.near
    }
}
impl Goal for Scene {
    fn goal(&self) -> [f32; 3] {
        self.goal
    }
}
impl Bounds for Scene {
    fn region(&self) -> Region {
        self.region
    }
}
impl Chance for Scene {
    type Dice = Rng;
    fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }
}
impl Target for Scene {
    fn target(&self) -> [f32; 3] {
        self.goal
    }
    fn cruise(&self) -> f32 {
        1.5
    }
}

/// The rules of Reynolds: away from those too close, with the mean velocity and toward the mean position of those in sight.
#[test]
fn the_three_rules_of_a_school() {
    let fish = |pos: [f32; 3], yaw: f32| Fish::new(pos, yaw, 0.1, 0.2, 0.0);
    let me = fish([1.0, 1.0, 1.0], 0.0);
    // One within 1.8 lengths, one within 4, one out of sight, and one at the same place, which is skipped
    let others = [
        fish([1.09, 1.0, 1.0], FRAC_PI_2),
        fish([1.0, 1.3, 1.0], FRAC_PI_2),
        fish([1.0, 1.0, 0.5], 0.0),
        me,
    ];
    let mut s = Scene::new(me, &others);
    assert_eq!(s.near.n, 2);
    // Half the distance APART gives half the greatest push
    assert!(close(s.near.away, [-0.5, 0.0, 0.0], 1e-5), "{:?}", s.near);
    assert!(close(Separate(1.6).urge(&mut s).unwrap(), [-0.08, 0.0, 0.0], 1e-6));
    assert!(close(Align(1.1).urge(&mut s).unwrap(), [-0.22, 0.0, 0.22], 1e-6));
    let cohere = Cohere {
        across: 2.0,
        level: 3.0,
    };
    assert!(close(cohere.urge(&mut s).unwrap(), [0.09, 0.45, 0.0], 1e-6));

    let mut alone = Scene::new(me, &[]);
    assert_eq!(alone.near, Near::default());
    assert_eq!(Align(1.1).urge(&mut alone), None);
    assert_eq!(cohere.urge(&mut alone), None);
}

/// An urge that is always the same.
struct Push([f32; 3]);
impl Steer<Scene> for Push {
    fn urge(&self, _: &mut Scene) -> Option<[f32; 3]> {
        Some(self.0)
    }
}

/// The other urges, their sum, and the mind made of them.
#[test]
fn goals_edges_and_the_sum_of_urges() {
    let mut s = Scene::new(Fish::new([1.0, 2.0, 3.0], 0.0, 0.1, 0.2, 0.0), &[]);
    s.goal = [1.0, 2.0, 8.0];
    assert!(close(Seek(0.3).urge(&mut s).unwrap(), [0.0, 0.0, 0.03], 1e-6));
    s.goal = s.me.pos;
    assert_eq!(Seek(0.3).urge(&mut s), None);

    let contain = Contain {
        edge: 0.8,
        strength: 8.0,
    };
    // Nothing within 80% of the half extents; beyond, 8 × the excess as a share of the half extent
    for (off, share) in [(0.0, 0.0), (0.79, 0.0), (0.9, 0.1), (1.3, 0.5)] {
        for sign in [1.0_f32, -1.0] {
            let (c, h) = (s.region.center, s.region.half);
            s.me.pos = [0, 1, 2].map(|k| c[k] + sign * off * h[k]);
            let want = -sign * 8.0 * share;
            assert!(close(contain.urge(&mut s).unwrap(), [want; 3], 1e-4));
        }
    }
    s.me.vel = [0.1, 0.05, 0.0];
    assert!(close(Level(0.8).urge(&mut s).unwrap(), [0.0, -0.04, 0.0], 1e-6));
    let (mut least, mut most, mut sum) = ([0.0_f32; 3], [0.0_f32; 3], [0.0_f32; 3]);
    for _ in 0..4000 {
        let j = Jitter([3.0, 2.0, 1.0]).urge(&mut s).unwrap();
        for k in 0..3 {
            (least[k], most[k], sum[k]) = (least[k].min(j[k]), most[k].max(j[k]), sum[k] + j[k] / 4000.0);
        }
    }
    assert!(close(least, [-0.3, -0.2, -0.1], 1e-3) && close(most, [0.3, 0.2, 0.1], 1e-3));
    assert!(close(sum, [0.0; 3], 0.01), "{sum:?}");

    // Seek has nothing to say at the goal
    s.goal = s.me.pos;
    let sum = All((Push([1.0, 2.0, 3.0]), Seek(1.0), Push([0.5, -1.0, 0.0])));
    assert_eq!(sum.urge(&mut s), Some([1.5, 1.0, 3.0]));
    assert_eq!(All((Seek(1.0),)).urge(&mut s), None);
    // Velocity (0.1, 0.05, 0) and half a second of the urge give (0.1, 0.05, 0.1), within the speeds of 0.08 to 0.22
    let want = Accelerate(Push([0.0, 0.0, 0.2])).want(&mut s).unwrap();
    let (heading, pitch) = want.aim.unwrap();
    assert!((heading - PI / 4.0).abs() < 1e-5 && (pitch - 0.339_837).abs() < 1e-5);
    assert!((want.speed - 0.15).abs() < 1e-6);
    assert!((Accelerate(Push([9.0; 3])).want(&mut s).unwrap().speed - 0.22).abs() < 1e-6);
    assert!((Accelerate(Push([-0.2, -0.1, 0.0])).want(&mut s).unwrap().speed - 0.08).abs() < 1e-6);
}

/// On the way to a target a fish slows down within `arrive` lengths, to `hover` at the target. Close to it, it keeps its
/// heading.
#[test]
fn a_fish_arrives_and_hovers() {
    let pace = Approach {
        arrive: 5.0,
        hover: 0.3,
    };
    let mind = First((Hover { settle: 1.0, pace }, Arrive(pace)));
    let mut s = Scene::new(Fish::new([0.0; 3], 0.4, 0.1, 0.2, 0.0), &[]);
    for (dist, speed) in [(9.0, 0.15), (0.5, 0.15), (0.25, 0.09), (0.11, 0.0564)] {
        s.goal = [0.0, 0.0, -dist];
        let want = mind.want(&mut s).unwrap();
        assert!((want.speed - speed).abs() < 1e-6, "{dist}: {want:?}");
        let (heading, pitch) = want.aim.unwrap();
        assert!((heading + FRAC_PI_2).abs() < 1e-6 && pitch.abs() < 1e-6);
    }
    s.goal = [0.0, 0.0, -0.05];
    let want = mind.want(&mut s).unwrap();
    assert_eq!(want.aim, Some((0.4, 0.0)));
    assert!((want.speed - 0.042).abs() < 1e-6, "{want:?}");
    s.goal = [f32::NAN; 3];
    assert_eq!(mind.want(&mut s).unwrap().aim, Some((0.4, 0.0)));
}

/// Rules are applied in order until one stops the rest.
#[test]
fn rules_stop_the_rest() {
    struct Note(u8, Flow);
    impl Rule<Vec<u8>> for Note {
        fn apply(&self, c: &mut Vec<u8>) -> Flow {
            c.push(self.0);
            self.1
        }
    }
    let mut seen = Vec::new();
    let go = Seq((Note(1, Flow::Go), Note(2, Flow::Go))).apply(&mut seen);
    let stop = Seq((Note(3, Flow::Go), Note(4, Flow::Stop), Note(5, Flow::Go))).apply(&mut seen);
    assert_eq!((go, stop), (Flow::Go, Flow::Stop));
    assert_eq!(seen, [1, 2, 3, 4]);
}

const KIND: Schooling = Schooling {
    length: 0.1,
    cruise: 1.5,
};
const WIDE: Region = Region {
    center: [0.0, 1.0, 0.0],
    half: [3.0, 0.8, 2.0],
};

fn groups(school: &School) -> [usize; GROUPS] {
    let mut count = [0; GROUPS];
    for i in 0..school.fish().len() {
        count[school.group_of(i).unwrap()] += 1;
    }
    count
}

/// Alignment is 1 when all fish of a group face the same way, and 0 when they cancel or there are none.
#[test]
fn how_well_a_group_is_aligned() {
    let mut school = School::new(3, 8, WIDE, &KIND);
    assert_eq!(groups(&school), [4, 4, 0, 0]);
    assert_eq!(school.group_of(8), None);
    // At birth, the fish of each group face the same way, and the groups do not
    for g in 0..2 {
        assert!((school.polarization_of(g) - 1.0).abs() < 1e-6);
    }
    for g in 2..=GROUPS {
        assert!(school.polarization_of(g).abs() < 1e-9);
    }
    // Four directions that cancel, then three of one and one of the opposite
    for (yaws, want) in [([0.0, 0.5, 1.0, 1.5], 0.0), ([0.0, 0.0, 0.0, 1.0], 0.5)] {
        let mut yaws = yaws.into_iter();
        let mine: Vec<bool> = (0..8).map(|i| school.group_of(i) == Some(1)).collect();
        for (fish, mine) in school.fish_mut().iter_mut().zip(mine) {
            if mine {
                fish.yaw = yaws.next().unwrap() * PI;
            }
        }
        assert!((school.polarization_of(1) - want).abs() < 1e-5);
        assert!((school.polarization_of(0) - 1.0).abs() < 1e-6);
    }
}

/// A fish among those of another group joins it within a second or so. One that sees only two of them does not.
#[test]
fn a_fish_joins_the_group_around_it() {
    for (company, joins) in [(2_u8, false), (3, true)] {
        let mut school = School::new(5, 12, WIDE, &KIND);
        // Fish 1 of group 1 with `company` fish of group 0; the others far apart
        let mut left = company;
        for (i, fish) in school.fish_mut().iter_mut().enumerate() {
            let n = f32::from(u8::try_from(i).unwrap());
            fish.yaw = 0.0;
            fish.speed = 0.15;
            fish.vel = [0.15, 0.0, 0.0];
            fish.length = 0.1;
            fish.pos = if i == 1 {
                [0.0, 1.0, 0.0]
            } else if i % 2 == 0 && left > 0 {
                left -= 1;
                [0.0, 1.0, 0.15 * f32::from(left + 1) - 0.3 - 0.075]
            } else {
                [-2.5 + 0.45 * n, 1.0, if n > 5.0 { 1.9 } else { -1.9 }]
            };
        }
        school.update(Seconds(1.2));
        assert_eq!(school.group_of(1) == Some(0), joins, "{company}");
        assert_eq!(groups(&school)[0], 6 + usize::from(joins));
    }
}

/// Places the fish so far apart that none joins the others.
fn spread_out(school: &mut School) {
    for (i, fish) in school.fish_mut().iter_mut().enumerate() {
        let n = u8::try_from(i).unwrap();
        fish.pos = [f32::from(n % 8) * 0.7 - 2.5, 1.0, f32::from(n / 8) * 0.5 - 1.8];
    }
}

/// A group of just 20 splits too, along a line: the middles of the halves lie far apart.
#[test]
fn a_group_splits_along_a_line() {
    let mut least = School::new(1, 40, WIDE, &KIND);
    let mut places = Vec::new();
    for _ in 0..405 {
        if groups(&least) == [20, 20, 0, 0] {
            spread_out(&mut least);
            places = least.fish().iter().map(|f| f.pos).collect();
        }
        least.update(Seconds(0.1));
        if groups(&least) != [20, 20, 0, 0] {
            break;
        }
    }
    let new: Vec<usize> = (0..40).filter(|i| least.group_of(*i) == Some(2)).collect();
    assert!((8..=10).contains(&new.len()), "{new:?}");
    let from = usize::from(groups(&least)[0] == 20);
    let middle = |g: usize| {
        let mine: Vec<_> = (0..40).filter(|i| least.group_of(*i) == Some(g)).map(|i| places[i]).collect();
        let n = f32::from(u8::try_from(mine.len()).unwrap());
        mine.iter().fold([0.0; 3], |s, p| [0, 1, 2].map(|k| s[k] + p[k] / n))
    };
    let apart = far(middle(2), middle(from));
    assert!(apart > 1.0, "{apart}");
}

/// A group of 20 or more splits in half after 15 to 40 s, while a number is free. A smaller one does not.
#[test]
fn a_large_group_splits() {
    // Of 38 fish, neither group has 20
    let mut small = School::new(1, 38, WIDE, &KIND);
    let mut large = School::new(1, 60, WIDE, &KIND);
    let (mut split, mut time) = (None, 0.0);
    while time < 40.5 {
        for school in [&mut small, &mut large] {
            spread_out(school);
            school.update(Seconds(0.1));
        }
        time += 0.1;
        let now = groups(&large);
        if now != [30, 30, 0, 0] && split.is_none() {
            split = Some((time, now));
        }
    }
    assert_eq!(groups(&small), [19, 19, 0, 0]);
    let (when, now) = split.expect("no split");
    assert!((15.0..40.2).contains(&when), "{when}");
    assert_eq!(now.iter().sum::<usize>(), 60);
    assert!(now.contains(&30) && now[2] >= 10 && now[2] <= 15 && now[3] == 0, "{now:?}");
}

/// Awake, a school stays in its region, also in a current: the urge back inward grows with the excess, so a fish may pass
/// the edge by a little. At rest it goes to its shelter, or to the bottom.
#[test]
fn where_a_school_stays() {
    let mean = |school: &School| {
        let n = f32::from(u8::try_from(school.fish().len()).unwrap());
        let sum = school.fish().iter().fold([0.0; 3], |s, f| [0, 1, 2].map(|k| s[k] + f.pos[k]));
        sum.map(|v| v / n)
    };
    let run = |school: School, activity: f32| {
        let mut school = school;
        school.set_activity(activity);
        let activity = activity.max(RESTING);
        for i in 0..1800 {
            school.update(Seconds(0.1));
            for fish in school.fish() {
                for k in 0..3 {
                    let off = (fish.pos[k] - WIDE.center[k]).abs();
                    assert!(off < 1.2 * WIDE.half[k], "{fish:?} left the region");
                }
                let speed = fish.speed / fish.length;
                // They start at the usual speed of a fish that is awake. A turn asks for 0.1 at least.
                assert!(i < 50 || (0.79 * activity..2.21 * activity).contains(&speed), "{fish:?}");
            }
        }
        mean(&school)
    };
    for seed in 0..3 {
        let new = || School::new(seed, 24, WIDE, &KIND);
        run(new(), 1.0);
        run(new().in_current([0.06, 0.0, 0.0]), 1.0);
        let low = run(new(), RESTING)[1];
        assert!((WIDE.center[1] - 0.9 * WIDE.half[1]..WIDE.center[1] - 0.4 * WIDE.half[1]).contains(&low), "{low}");
        let shelter = [2.4, 0.5, -1.5];
        let there = run(new().sheltering(shelter), RESTING);
        assert!(far(there, shelter) < 0.6, "{there:?}");
        // An activity below RESTING counts as RESTING
        assert!(close(run(new().sheltering(shelter), 0.0), there, 0.0));
        // The shelter plays no part by day
        assert!(close(run(new().sheltering(shelter), 1.0), run(new(), 1.0), 1e-6));
    }
}

/// At rest, the current that carries the fish and the time of the goals are scaled by the activity.
#[test]
fn a_resting_school_feels_less_of_the_current() {
    let run = |current: [f32; 3], activity: f32| {
        let mut school = School::new(4, 1, WIDE, &KIND).in_current(current);
        school.set_activity(activity);
        school.update(Seconds(0.1));
        (school.fish()[0].pos, school.time())
    };
    for activity in [RESTING, 0.5, 1.0] {
        let ((still, time), (carried, _)) = (run([0.0; 3], activity), run([0.2, 0.0, -0.1], activity));
        let drift = [0, 1, 2].map(|k| carried[k] - still[k]);
        assert!(close(drift, [0.02 * activity, 0.0, -0.01 * activity], 1e-6), "{drift:?}");
        assert!((time - 0.1 * activity).abs() < 1e-6);
    }
}

/// The same seed and the same steps give the same digest, and anything else a different one. A long time is cut to five
/// seconds.
#[test]
fn digests_follow_the_state() {
    let run = |seed: u64, steps: &[f32]| {
        let mut school = School::new(seed, 10, WIDE, &KIND);
        for dt in steps {
            school.update(Seconds(*dt));
        }
        (school.digest(), school.time())
    };
    let (a, time) = run(1, &[0.1, 0.1]);
    assert_eq!((a, time), run(1, &[0.1, 0.1]));
    assert!((time - 0.2).abs() < 1e-6);
    assert_ne!(a, run(2, &[0.1, 0.1]).0);
    assert_ne!(a, run(1, &[0.1]).0);
    assert_eq!(run(1, &[60.0]), run(1, &[5.0]));
    assert!((run(1, &[60.0]).1 - 5.0).abs() < 1e-4);
    assert_eq!(run(1, &[0.1, 0.0, -1.0, f32::NAN, 0.1]).0, a);
}
