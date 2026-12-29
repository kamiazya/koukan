//! The fish of a school turn along arcs (`motion::turning`), looked at from outside: the pose of every fish before and after
//! each step goes to `turning::check`. This does not need the feature `watch`.
#![cfg(feature = "motion")]

use koukan_nature::motion::{
    diel::RESTING,
    parts::Region,
    school::{MAX_STEP, SCHOOL_GAIT, School, Schooling},
    turning::{Track, check, max_rate},
};
use koukan_util::units::Seconds;

/// Runs a school for `seconds` in steps of `dt` and checks every fish at every step. Returns the largest share of the
/// allowed turn that was used, to show that the limit was reached.
fn swim(what: &str, mut school: School, current: [f32; 3], activity: f32, dt: f32, seconds: f32) -> f32 {
    // One call is then one step, so the poses around the call are the poses around the step
    assert!(dt <= MAX_STEP);
    school.set_activity(activity);
    let turning = SCHOOL_GAIT.turning;
    let poses = |school: &School| -> Vec<Track> { school.fish().iter().map(|f| f.track(turning)).collect() };
    let mut before = poses(&school);
    let (mut time, mut most) = (0.0, 0.0_f32);
    while time < seconds {
        school.update(Seconds(dt));
        time += dt;
        let after = poses(&school);
        for (i, (&before, &moved)) in before.iter().zip(&after).enumerate() {
            // The position relative to the water: without the drift
            let mut after = moved;
            for (p, c) in after.pos.iter_mut().zip(current) {
                *p -= c * dt * activity;
            }
            if let Err(spin) = check(before, after, Seconds(dt)) {
                panic!("{what}: fish {i} turned on the spot at {time} s: {spin:?}");
            }
            // Either angle can be the one at the limit; a heading that wraps around is left out
            let yaw = (after.heading - before.heading).abs();
            let turned = if yaw < std::f32::consts::PI { yaw } else { 0.0 }.max((after.pitch - before.pitch).abs());
            most = most.max(turned / dt / max_rate(before.speed.max(after.speed), before.length, turning));
        }
        before = after;
    }
    most
}

const SMALL_FISH: Schooling = Schooling {
    length: 0.05,
    cruise: 1.5,
};

fn region(half: [f32; 3]) -> Region {
    Region { center: [0.0; 3], half }
}

/// Awake, the fish are fast, and the turning rate of the gait is the lower limit: they stay below the limit of the arc.
#[test]
fn a_school_turns_along_arcs() {
    for seed in 0..3 {
        for (what, half) in [("roomy", [1.0, 0.4, 0.6]), ("crowded", [0.15, 0.08, 0.1])] {
            for dt in [1.0 / 120.0, 1.0 / 30.0, MAX_STEP] {
                let school = School::new(seed, 40, region(half), &SMALL_FISH);
                swim(
                    &format!("{what}, seed {seed}, step {dt}"),
                    school,
                    [0.0; 3],
                    1.0,
                    dt,
                    60.0,
                );
            }
        }
    }
}

/// Slow fish are the ones that could turn without moving forward, and they do reach the limit.
#[test]
fn a_resting_school_turns_along_arcs() {
    let mut most = 0.0_f32;
    for seed in 0..8 {
        for current in [[0.0; 3], [0.05, 0.0, 0.02]] {
            let school = School::new(seed, 40, region([0.5, 0.2, 0.3]), &SMALL_FISH)
                .in_current(current)
                .sheltering([0.1, -0.1, 0.0]);
            most = most.max(swim(
                &format!("seed {seed}, current {current:?}"),
                school,
                current,
                RESTING,
                1.0 / 30.0,
                60.0,
            ));
        }
    }
    println!("largest share of the allowed turn: {most}");
    assert!(
        most > 0.9,
        "no fish turned near the limit ({most}), so the check says little"
    );
}
