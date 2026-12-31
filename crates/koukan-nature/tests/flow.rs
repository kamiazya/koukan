//! The flow around rocks in a pond (`water::flow`), and things carried by a stream (`water::drift`), against the laws that
//! their documentation names.
#![cfg(feature = "water")]

use koukan_nature::water::{
    current::Current,
    drift::{Channel, Drifter, Kind, Start, Wake, Waters, bubble, floating_leaf, rise_speed, sunk_leaf},
    flow::{CARRY, CORE, Flow, GROW, LIFE, MAX_ROCKS, SHED_RE, SPIN, SPREAD, STROUHAL, WATER_NU},
    vortex::{lamb_oseen, strength_for},
};
use koukan_util::units::Seconds;
use std::f32::consts::{PI, TAU};

/// Still water, where only the wind moves the surface.
fn pond(meter: f32) -> Flow {
    Flow::new(Current::new(5.0, ([1.0, 0.0], 0.0), 0.0, 0.5, meter).without_jet(), meter)
}

fn close(a: [f32; 2], b: [f32; 2], by: f32) -> bool {
    (a[0] - b[0]).abs() <= by && (a[1] - b[1]).abs() <= by
}

/// The potential flow around a cylinder of radius R in a flow (U, W): its velocity (u, w) is given by
/// u − i w = (U − i W) − (U + i W) R² / (x + i z)². Here for a rock of 0.2 m with 2 units per metre.
#[test]
fn the_flow_around_a_rock() {
    let (radius, [cx, cz]) = (0.4_f32, [0.6_f32, -0.2]);
    for wind in [[0.03_f32, 0.0], [-0.01, 0.02]] {
        let mut flow = pond(2.0);
        flow.blow(wind);
        flow.set_rocks(&[[cx / 2.0, cz / 2.0, radius / 2.0]]);
        for i in 0..200_u8 {
            let turn = f32::from(i) * 0.37;
            let r = radius * (1.001 + f32::from(i) * 0.02);
            let (x, z) = (r * turn.cos(), r * turn.sin());
            // R² / (x + i z)²
            let (re, im) = (
                (x * x - z * z) / (r * r) * (radius / r).powi(2),
                -2.0 * x * z / (r * r) * (radius / r).powi(2),
            );
            let want = [
                wind[0] - (wind[0] * re - wind[1] * im),
                wind[1] + (wind[0] * im + wind[1] * re),
            ];
            let got = flow.at(cx + x, cz + z);
            assert!(close(got, want, 1e-6), "{wind:?} at {x} {z}: {got:?}, not {want:?}");
        }
        assert!(close(flow.at(cx + 0.1, cz), [0.0; 2], 0.0), "inside the rock");
    }
}

/// A rock 0.4 m wide in a flow of 0.05 m/s sheds an eddy every 0.4 / (2 · 0.2 · 0.05) = 20 s, from one side and then the
/// other: half a period later, the flow is the mirror image.
#[test]
fn eddies_leave_a_rock_from_both_sides_in_turn() {
    let (width, speed) = (0.4_f32, 0.05_f32);
    let half = width / (2.0 * STROUHAL * speed);
    let mut flow = pond(1.0);
    flow.blow([speed, 0.0]);
    flow.set_rocks(&[[0.0, 0.0, width / 2.0]]);
    let steps = 200_u8;
    let dt = Seconds(half / f32::from(steps));
    let behind = |flow: &Flow, side: f32| {
        [0.3, 0.6, 0.9].map(|x| {
            let [u, w] = flow.at(x, side * 0.15);
            [u, side * w]
        })
    };
    for _ in 0..steps - 1 {
        flow.step(dt);
    }
    assert_eq!(flow.eddies(), 0);
    for _ in 0..2 {
        flow.step(dt);
    }
    assert_eq!(flow.eddies(), 1);
    // Long enough for the first eddies to end
    for _ in 0..8 {
        for _ in 0..steps {
            flow.step(dt);
        }
    }
    // Each lives for LIFE widths of the rock
    let living = LIFE * width / speed / half;
    #[expect(clippy::cast_precision_loss, reason = "at most 24")]
    let count = flow.eddies() as f32;
    assert!((count - living).abs() < 1.0, "{count} of {living}");
    let before = behind(&flow, 1.0);
    assert!(before.iter().any(|v| v[1].abs() > 0.2 * speed), "no eddies: {before:?}");
    for _ in 0..steps {
        flow.step(dt);
    }
    for (now, before) in behind(&flow, -1.0).into_iter().zip(before) {
        assert!(close(now, before, 0.03 * speed), "{now:?}, not {before:?}");
    }
}

/// The eddies behind a rock, followed one by one apart from the code, with the constants of its documentation: each starts
/// `SPREAD` widths beside the middle, and is carried at `CARRY` times the flow around the rock. On its outer side it turns
/// with the flow. The start at the edge behind the rock, the side of the first eddy, the smooth growth and the linear
/// fading are those of the source.
#[test]
fn eddies_are_carried_and_fade() {
    let (width, speed, ahead) = (0.4_f32, 0.05_f32, [0.6_f32, 0.8_f32]);
    let time = width / speed;
    // Without eddies
    let mut around = pond(1.0);
    around.blow(ahead.map(|v| v * speed));
    around.set_rocks(&[[0.0, 0.0, width / 2.0]]);
    let mut flow = around;
    let (steps, every) = (8000_u16, 1.0 / (2.0 * STROUHAL)); // times in widths of the flow from here on
    let end = 8.0;
    let dt = end / f32::from(steps);
    for _ in 0..steps {
        flow.step(Seconds(dt * time));
    }
    let mut eddies = Vec::new();
    let mut side = 1.0;
    for n in 1..=3_u8 {
        let born = f32::from(n) * every;
        let off = side * SPREAD * width;
        let mut at = [
            ahead[0] * width / 2.0 - ahead[1] * off,
            ahead[1] * width / 2.0 + ahead[0] * off,
        ];
        let mut age = 0.0;
        while born + age < end {
            let u = around.at(at[0], at[1]);
            at = [at[0] + CARRY * u[0] * dt * time, at[1] + CARRY * u[1] * dt * time];
            age += dt;
        }
        let grown = (age / GROW).min(1.0);
        let share = grown * grown * (3.0 - 2.0 * grown) * (1.0 - age / LIFE);
        if share > 0.0 {
            eddies.push((at, side * share * strength_for(CORE * width, SPIN, speed)));
        }
        side = -side;
    }
    assert_eq!(flow.eddies(), eddies.len());
    let (mut most, mut off) = (0.0_f32, 0.0_f32);
    for i in 0..400_u16 {
        let (x, z) = (f32::from(i % 20) * 0.1 - 0.2, f32::from(i / 20) * 0.1 - 0.2);
        let mut want = around.at(x, z);
        // Nothing moves in the rock, whatever turns around it
        if x.hypot(z) > width / 2.0 {
            for (at, strength) in &eddies {
                let ([u, w], _) = lamb_oseen(*strength, CORE * width, (x - at[0], z - at[1]));
                want = [want[0] + u, want[1] + w];
                most = most.max(u.hypot(w));
            }
        } else {
            assert!(close(want, [0.0; 2], 0.0));
        }
        let got = flow.at(x, z);
        off = off.max((got[0] - want[0]).hypot(got[1] - want[1]));
    }
    assert!(most > 0.2 * speed, "{most}");
    assert!(off < 0.02 * most, "{off} of {most}");
}

/// Eddies start at the Reynolds number `SHED_RE`, U D / ν with lengths in metres.
#[test]
fn a_slow_flow_sheds_no_eddies() {
    let (meter, width) = (3.0_f32, 0.01_f32);
    for (share, eddies) in [(0.9, false), (1.1, true)] {
        let speed = share * SHED_RE * WATER_NU / width;
        let mut flow = pond(meter);
        flow.blow([0.0, speed * meter]);
        flow.set_rocks(&[[0.0, 0.0, width / 2.0]]);
        // The first eddy leaves after 2.5 widths of the flow
        for _ in 0..200 {
            flow.step(Seconds(0.02 * width / speed));
        }
        assert_eq!(flow.eddies() > 0, eddies, "{share}");
        for dt in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
            let before = flow;
            flow.step(Seconds(dt));
            assert_eq!(flow, before, "{dt}");
        }
    }
}

#[test]
fn new_rocks_reset_the_eddies() {
    let rock = |i: u8| [f32::from(i), 0.0, 0.2];
    let mut flow = pond(1.0);
    flow.blow([0.05, 0.0]);
    flow.set_rocks(&[rock(0)]);
    for _ in 0..1000 {
        flow.step(Seconds(0.05));
    }
    let before = flow;
    assert!(flow.eddies() > 0);
    flow.set_rocks(&[rock(0)]);
    assert_eq!(flow, before);
    let mut moved = flow;
    moved.set_rocks(&[rock(1)]);
    assert_eq!(moved.eddies(), 0);
    let mut others = vec![rock(0)];
    others.extend((2..=u8::try_from(MAX_ROCKS).unwrap()).map(rock));
    flow.set_rocks(&others);
    assert_eq!(flow.eddies(), 0);
    // One rock too many is left out
    let full = flow;
    others.push(rock(20));
    flow.set_rocks(&others);
    assert_eq!(flow, full);
}

const STREAM: Channel = Channel {
    depth: 0.3,
    mean: 0.3,
    surface: 0.1,
};

fn start(seed: u64, y: f32) -> Start {
    Start::builder().seed(seed).born(2.0).at([1.0, y, 0.5]).yaw(0.3).size(2.0).build()
}

/// The mean over the depth is the mean speed, and the turbulence is that of Nezu (1977) with u* = 10% of the mean speed.
#[test]
fn the_speed_and_the_turbulence_of_a_stream() {
    let bed = STREAM.surface - STREAM.depth;
    let mean = (0..1000_u16)
        .map(|i| STREAM.speed_at(bed + STREAM.depth * (f32::from(i) + 0.5) / 1000.0))
        .sum::<f32>()
        / 1000.0;
    assert!((mean / STREAM.mean - 1.0).abs() < 2e-3, "{mean}");
    assert!((STREAM.speed_at(STREAM.surface) / STREAM.surface_speed() - 1.0).abs() < 1e-6);
    let half = STREAM.turbulence_at(bed + STREAM.depth / 2.0);
    // 0.03 e^(−0.5) = 0.018196, times 2.3, 1.27 √0.5 and 1.63
    for (got, want) in half.into_iter().zip([0.041_851, 0.016_341, 0.029_659]) {
        assert!((got / want - 1.0).abs() < 1e-4, "{half:?}");
    }
    assert!(STREAM.turbulence_at(STREAM.surface)[1].abs() < 1e-6);
}

/// The street behind a rock 0.2 m wide has the Strouhal period 0.2 / (0.2 · 0.35) s. Half a period later it is the mirror
/// image. Nothing swirls upstream of the rock.
#[test]
fn the_street_behind_a_rock() {
    let wake = Wake {
        at: [0.0, 0.0],
        width: 0.2,
        carry: 0.8,
        core: 0.05,
        spin: 0.4,
        life: 6.0,
    };
    let half = 0.5 * wake.width / (0.2 * STREAM.surface_speed());
    let mut most = 0.0_f32;
    for i in 0..60_u8 {
        let (x, z, now) = (0.1 + 0.02 * f32::from(i), 0.07, 50.0 + 0.3 * f32::from(i));
        let (a, spin_a) = wake.flow(&STREAM, (x, z), now);
        let (b, spin_b) = wake.flow(&STREAM, (x, -z), now + half);
        assert!(close(a, [b[0], -b[1]], 1e-4), "{x} {now}: {a:?} {b:?}");
        assert!((spin_a + spin_b).abs() < 5e-3, "{x} {now}: {spin_a} {spin_b}");
        most = most.max(a[0].hypot(a[1]));
        let (up, _) = wake.flow(&STREAM, (-3.0, z), now);
        assert!(close(up, [0.0; 2], 0.02 * STREAM.surface_speed()), "{up:?}");
    }
    assert!(most > 0.2 * wake.spin * STREAM.surface_speed(), "{most}");
}

/// One eddy of the street, while it is alone: it starts beside the rock at 0.3 widths, moves at `carry` times the surface
/// speed and turns with the flow on its outer side. It grows in the first second, and fades until the end of its life.
#[test]
fn an_eddy_of_the_street() {
    let speed = STREAM.surface_speed();
    let wake = Wake {
        at: [0.4, 0.2],
        width: 0.5,
        carry: 0.8,
        core: 0.06,
        spin: 0.4,
        life: 3.0,
    };
    let every = 0.5 * wake.width / (0.2 * speed);
    for (nth, side) in [(10.0, 1.0), (11.0, -1.0)] {
        for (age, share) in [(0.5, 0.5), (1.0, 1.0), (2.4, 1.0)] {
            let at = [
                wake.at[0] + wake.carry * speed * age,
                wake.at[1] + side * 0.3 * wake.width,
            ];
            let strength = side * share * (1.0 - age / wake.life) * strength_for(wake.core, wake.spin, speed);
            // At the core radius
            let swirl = strength / (TAU * wake.core) * (1.0 - (-1.0_f32).exp());
            for (dx, dz, want) in [
                (0.0, 0.0, [0.0, 0.0]),
                (0.0, 1.0, [swirl, 0.0]),
                (0.0, -1.0, [-swirl, 0.0]),
                (1.0, 0.0, [0.0, -swirl]),
                (-1.0, 0.0, [0.0, swirl]),
            ] {
                let place = (at[0] + dx * wake.core, at[1] + dz * wake.core);
                let (got, spin) = wake.flow(&STREAM, place, nth * every + age);
                assert!(close(got, want, 0.01 * speed * wake.spin), "{nth} {age} {dx} {dz}: {got:?}, not {want:?}");
                assert!(spin * side > 0.0, "{nth} {age}: {spin}");
            }
        }
        let (gone, spin) = wake.flow(&STREAM, (wake.at[0] + 1.0, wake.at[1]), nth * every + 3.2);
        assert!(close(gone, [0.0; 2], 0.0) && spin.abs() < 1e-9);
    }
}

/// Behind a narrow rock, several eddies live at once. Each still turns the water at its middle, until its life ends.
#[test]
fn the_eddies_of_a_narrow_rock() {
    let speed = STREAM.surface_speed();
    let wake = Wake {
        at: [0.4, 0.2],
        width: 0.1,
        carry: 0.8,
        core: 0.01,
        spin: 0.4,
        life: 3.0,
    };
    let every = 0.5 * wake.width / (0.2 * speed);
    let now = 10.4 * every;
    let mut living = 0;
    for (nth, side) in (0..=10_u8).rev().zip([1.0_f32, -1.0].into_iter().cycle()) {
        let age = now - f32::from(nth) * every;
        if age > wake.life {
            break;
        }
        living += 1;
        let share = age.min(1.0).powi(2) * (3.0 - 2.0 * age.min(1.0)) * (1.0 - age / wake.life);
        let want = side * share * strength_for(wake.core, wake.spin, speed) / (PI * wake.core * wake.core);
        let at = (
            wake.at[0] + wake.carry * speed * age,
            wake.at[1] + side * 0.3 * wake.width,
        );
        let (_, spin) = wake.flow(&STREAM, at, now);
        assert!((spin / want - 1.0).abs() < 0.01, "{nth}: {spin}, not {want}");
    }
    assert!(living > 3, "{living}");
}

/// How streets of eddies change the way of a leaf and of a bubble on the surface. The random part of the way is the same
/// with and without them. A leaf turns at half the vorticity, and follows the flow with the lag of the source, 0.4 s. A
/// bubble follows it at once, but only at the surface.
#[test]
fn eddies_move_and_turn_what_floats() {
    let street = |x: f32, z: f32| Wake {
        at: [x, z],
        width: 0.3,
        carry: 0.8,
        core: 0.1,
        spin: 0.9,
        life: 8.0,
    };
    let wakes = [street(1.2, 0.45), street(1.6, 0.6)];
    let swirl = |at: [f32; 3], now: f32| {
        wakes.iter().fold(([0.0, 0.0], 0.0), |(u, spin), w| {
            let (v, more) = w.flow(&STREAM, (at[0], at[2]), now);
            ([u[0] + v[0], u[1] + v[1]], spin + more)
        })
    };
    let floor = |_: f32, _: f32| -0.2;
    let (mut turned, mut moved) = (0.0_f32, 0.0_f32);
    for (kind, seed) in [(Kind::Floating, 1), (Kind::Floating, 2), (Kind::Bubble, 3), (Kind::Bubble, 4)] {
        let from = start(seed, 0.05);
        let calm = Waters::builder().channel(&STREAM).wakes(&[]).floor(&floor).stones(&[]).build();
        let waters = Waters::builder().channel(&STREAM).wakes(&wakes).floor(&floor).stones(&[]).build();
        let (mut a, mut b) = (Drifter::new(kind, &STREAM, from), Drifter::new(kind, &STREAM, from));
        let (mut speed, mut way, mut yaw) = ([0.0_f32; 2], [0.0_f32; 2], 0.0);
        let step = 1.0 / 30.0;
        for i in 0..150_u16 {
            let now = from.born + step * f32::from(i);
            let (Some(p), Some(q)) = (a.pose(&waters, now), b.pose(&calm, now)) else {
                break;
            };
            let gone = [p.at[0] - q.at[0], p.at[2] - q.at[2]];
            assert!(close(gone, way, 0.004), "{kind:?} {seed} {i}: {gone:?}, not {way:?}");
            assert!((p.yaw - q.yaw - yaw).abs() < 0.02, "{kind:?} {seed} {i}: {} {yaw}", p.yaw - q.yaw);
            (turned, moved) = (turned.max(yaw.abs()), moved.max(way[0].hypot(way[1])));
            let (flow, spin) = swirl(p.at, now);
            if kind == Kind::Floating {
                let keep = (-step / 0.4_f32).exp();
                speed = [0, 1].map(|k| flow[k] + (speed[k] - flow[k]) * keep);
                yaw += 0.5 * spin * step;
            } else if p.at[1] > STREAM.surface - 0.0011 {
                speed = flow;
            }
            way = [0, 1].map(|k| way[k] + speed[k] * step);
        }
    }
    assert!(turned > 0.2 && moved > 0.2, "{turned} {moved}");
}

/// The turbulence spreads leaves that start together. With the spread σ of the speed, the correlation time T and the lag L of
/// a leaf, the variance of the way after the time t ≫ T is 2 σ² T (t − T), less a part of the order of L.
#[test]
fn turbulence_spreads_the_leaves() {
    let (count, time) = (2000_u16, 40.0);
    let mut squares = [0.0_f32; 2];
    for seed in 0..count {
        let from = start(seed.into(), 0.0);
        let at = floating_leaf(&STREAM, &[], &from, from.born + time).at;
        let gone = [at[0] - from.at[0] - STREAM.surface_speed() * time, at[2] - from.at[2]];
        squares = [0, 1].map(|k| squares[k] + gone[k] * gone[k] / f32::from(count));
    }
    let [along, _, across] = STREAM.turbulence_at(STREAM.surface);
    let slow = STREAM.eddy_time();
    for (got, sigma) in squares.into_iter().zip([along, across]) {
        let want = 2.0 * sigma * sigma * slow * (time - slow);
        assert!((got / want - 1.0).abs() < 0.12, "{got}, not {want}");
    }
}

/// On average a leaf moves with the surface, and it stays on it.
#[test]
fn a_floating_leaf_moves_with_the_surface() {
    let (count, time) = (400_u16, 20.0);
    let (mut along, mut across) = (0.0, 0.0);
    for seed in 0..count {
        let from = start(seed.into(), 0.0);
        let pose = floating_leaf(&STREAM, &[], &from, from.born + time);
        assert!((pose.at[1] - STREAM.surface).abs() < 1e-6);
        along += (pose.at[0] - from.at[0]) / f32::from(count);
        across += (pose.at[2] - from.at[2]) / f32::from(count);
    }
    let want = STREAM.surface_speed() * time;
    assert!((along / want - 1.0).abs() < 0.01, "{along}, not {want}");
    assert!(across.abs() < 0.01 * want, "{across}");
}

/// A sunken leaf stays on the bed, slower than the surface, and does not enter a stone. It slides around the edge: it never
/// jumps, and passes stones on both sides.
#[test]
fn a_sunken_leaf_slides_around_stones() {
    let bed = |x: f32, _: f32| -0.2 + 0.01 * x;
    let stones = [([1.5, 0.5], 0.15), ([2.4, 0.4], 0.2)];
    let (mut touched, mut passed, mut sides) = (0, 0, [0; 2]);
    for seed in 0..40 {
        let from = start(seed, -0.2);
        let mut before = from.at;
        let mut leaf = Drifter::new(Kind::Sunk, &STREAM, from);
        let waters = Waters::builder().channel(&STREAM).wakes(&[]).floor(&bed).stones(&stones).build();
        for i in 1..=300_u16 {
            let now = from.born + 0.1 * f32::from(i);
            let pose = leaf.pose(&waters, now).unwrap();
            let moved = (pose.at[0] - before[0]).hypot(pose.at[2] - before[2]);
            assert!(moved < 0.1 * 1.5 * STREAM.surface_speed(), "{seed}: jumps {moved} m");
            before = pose.at;
            for ([x, z], r) in stones {
                let d = (pose.at[0] - x).hypot(pose.at[2] - z);
                assert!(d > r - 1e-4, "{seed}: {d} in a stone of {r}");
                if d < r + 1e-4 {
                    touched += 1;
                    sides[usize::from(pose.at[2] > z)] += 1;
                }
            }
            let above = pose.at[1] - bed(pose.at[0], pose.at[2]);
            assert!((0.0..0.1).contains(&above), "{seed}: {above} above the bed");
        }
        let end = sunk_leaf(&STREAM, &from, &bed, &stones, from.born + 30.0);
        assert_eq!(Some(end), leaf.pose(&waters, from.born + 30.0));
        let gone = end.at[0] - from.at[0];
        assert!(gone < 0.9 * STREAM.surface_speed() * 30.0, "{seed}: {gone}");
        passed += i32::from(gone > 2.0);
    }
    assert!(touched > 0 && passed > 30, "{touched} {passed}");
    assert!(sides.iter().all(|n| *n > 0), "{sides:?}");
}

/// A sunken leaf rests, starts to move when turbulence speeds up the flow, and tumbles along slightly above the bed. At rest
/// it lies flat on the bed.
#[test]
fn a_sunken_leaf_stops_and_goes() {
    let bed = STREAM.surface - STREAM.depth;
    let floor = |_: f32, _: f32| bed;
    let waters = Waters::builder().channel(&STREAM).wakes(&[]).floor(&floor).stones(&[]).build();
    // The mean flow 3 cm above the bed, where the source lets a leaf feel it
    let flow = STREAM.speed_at(bed + 0.03);
    let (mut resting, mut moving, mut hops, mut flips) = (0_u32, 0_u32, 0_u32, 0_u32);
    let (mut fastest, mut lowest) = (0.0_f32, f32::INFINITY);
    let step = 0.1;
    for seed in 0..60 {
        let from = start(seed, bed);
        let mut leaf = Drifter::new(Kind::Sunk, &STREAM, from);
        let mut before = leaf.pose(&waters, from.born).unwrap();
        for i in 1..=300_u16 {
            let pose = leaf.pose(&waters, from.born + step * f32::from(i)).unwrap();
            let speed = (pose.at[0] - before.at[0]).hypot(pose.at[2] - before.at[2]) / step;
            let above = pose.at[1] - bed;
            assert!(pose.at[0] > before.at[0] - 1e-3, "{seed}: {pose:?} goes upstream");
            (fastest, lowest) = (fastest.max(speed), lowest.min(above));
            if speed < 0.01 * flow {
                resting += 1;
                assert!(pose.pitch.abs() < 0.05, "{seed}: {pose:?} is not flat");
            } else if speed > 0.5 * flow {
                moving += 1;
                hops += u32::from(above > lowest + 0.002);
                flips += u32::from(pose.pitch.abs() > 0.3);
            }
            before = pose;
        }
    }
    let all = 60 * 300;
    assert!(resting > all / 20 && moving > all / 5, "{resting} {moving} of {all}");
    assert!(hops > moving / 50 && flips > moving / 4, "{hops} {flips} of {moving}");
    // It moves in the faster part of the flow, not in the slower one
    assert!(fastest > 1.2 * flow, "{fastest}, not more than {flow}");
}

/// Below 0.2 mm, the speed grows with the square of the diameter. Above 5 mm it is constant.
#[test]
fn the_smallest_and_the_largest_bubbles() {
    assert!((rise_speed(0.2) / rise_speed(0.1) - 4.0).abs() < 1e-3);
    assert!((rise_speed(0.21) / rise_speed(0.2) - 1.0).abs() < 0.1);
    assert!((rise_speed(9.0) - rise_speed(5.0)).abs() < 1e-6);
}

/// On its way up, a bubble is carried at the speed of the water around it, on average.
#[test]
fn a_rising_bubble_moves_with_the_water() {
    let bed = STREAM.surface - STREAM.depth;
    let (mut gone, mut want) = (0.0, 0.0);
    for seed in 0..400 {
        let from = start(seed, bed);
        let mut bubble = Drifter::new(Kind::Bubble, &STREAM, from);
        let floor = |_: f32, _: f32| bed;
        let waters = Waters::builder().channel(&STREAM).wakes(&[]).floor(&floor).stones(&[]).build();
        let (steps, time) = (100_u8, 1.0);
        for i in 0..steps {
            let pose = bubble.pose(&waters, from.born + time * f32::from(i) / f32::from(steps)).unwrap();
            want += STREAM.speed_at(pose.at[1]) * time / f32::from(steps);
        }
        gone += bubble.pose(&waters, from.born + time).unwrap().at[0] - from.at[0];
    }
    assert!((gone / want - 1.0).abs() < 0.03, "{gone}, not {want}");
}

/// A bubble rises at `rise_speed`, on average, drifts briefly at the surface and is gone.
#[test]
fn a_bubble_rises_and_bursts() {
    let bed = STREAM.surface - STREAM.depth;
    let rise = STREAM.depth / rise_speed(2.0);
    let (count, mut mean) = (200_u16, 0.0);
    for seed in 0..count {
        let from = start(seed.into(), bed);
        let at = |t: f32| bubble(&STREAM, &[], &from, from.born + t);
        let step = 0.05;
        let mut times = (0..400_u16).map(|i| step * f32::from(i));
        let up = times
            .find(|t| at(*t).is_none_or(|p| p.at[1] > STREAM.surface - 0.0011))
            .unwrap();
        let mut size = 1.0;
        let end = times
            .find(|t| {
                let Some(pose) = at(*t) else { return true };
                assert!(pose.size <= size && pose.size > 0.0, "{seed}: {pose:?}");
                size = pose.size;
                false
            })
            .unwrap();
        // It shrinks only at the very end
        assert!(at(end - 0.3).is_some_and(|p| p.size > 0.999), "{seed}: {end}");
        assert!((0.8 - step..=3.0 + step).contains(&(end - up)), "{seed}: {up} {end}");
        assert!(at(end + 10.0).is_none());
        mean += up / f32::from(count);
    }
    assert!((mean / rise - 1.0).abs() < 0.1, "{mean} s, not {rise}");
}

/// The same time gives the same pose, whatever was asked before.
#[test]
fn a_pose_does_not_depend_on_the_order_of_the_questions() {
    let floor = |_: f32, _: f32| -0.2;
    let waters = Waters::builder().channel(&STREAM).wakes(&[]).floor(&floor).stones(&[]).build();
    for (kind, late_at) in [(Kind::Floating, 3.51), (Kind::Sunk, 12.51), (Kind::Bubble, 3.51)] {
        let from = start(7, -0.2);
        let mut leaf = Drifter::new(kind, &STREAM, from);
        let late = leaf.pose(&waters, late_at);
        let early = leaf.pose(&waters, 2.77);
        assert!(early.is_some() && early != late, "{kind:?}");
        assert_eq!(leaf.pose(&waters, late_at), late, "{kind:?}");
        assert_eq!(Drifter::new(kind, &STREAM, from).pose(&waters, 2.77), early, "{kind:?}");
    }
}
