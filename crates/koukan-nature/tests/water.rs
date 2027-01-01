//! The Elias step of the water grid: the recorded vectors, and `GridWater` against the step.
#![cfg(feature = "water")]

use koukan_nature::water::grid::{Cover, GridWater, N, STEP, Stepping, elias_step};
use koukan_nature::water::ripple::Ripples;
use koukan_util::units::Seconds;

const N2: usize = N * N;

fn xs_words(count: usize, seed: u32) -> Vec<u32> {
    let mut x = seed;
    (0..count)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        })
        .collect()
}

/// `(w >> 8) · 2^-23 - 1`, in [-1, 1) (exact).
fn unit_of(w: u32) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "24 bits are exact")]
    let v = (w >> 8) as f32;
    v * (1.0 / 8_388_608.0) - 1.0
}

/// `unit_of(w) · 2^e`, `e = v % 61 - 30` (exact).
fn scaled_of(w: u32, v: u32) -> f32 {
    unit_of(w) * f32::from_bits((127 + v % 61 - 30) << 23)
}

/// 0, 0.97, 0.97 · 0.6, or a value in [0, 1), chosen by `w % 4`.
fn factor_of(w: u32) -> f32 {
    match w % 4 {
        0 => 0.0,
        1 => 0.97,
        2 => 0.97_f32 * 0.6_f32,
        #[expect(clippy::cast_precision_loss, reason = "24 bits are exact")]
        _ => (w >> 8) as f32 * (1.0 / 16_777_216.0),
    }
}

fn fnv1a(words: impl IntoIterator<Item = u32>) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in words {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

type Field = (&'static str, Vec<f32>, Vec<f32>, Vec<f32>);

/// The four inputs of the recorded vectors (`now`, `before`, `keep`).
fn vector_inputs() -> Vec<Field> {
    let zero = vec![0.0f32; N2];
    let mut spike = zero.clone();
    spike[(N / 2) * N + N / 2] = 1.0;
    let pair = |a: u32, b: u32| -> Vec<f32> {
        xs_words(N2, a)
            .into_iter()
            .zip(xs_words(N2, b))
            .map(|(w, v)| scaled_of(w, v))
            .collect()
    };
    vec![
        ("zero", zero.clone(), zero.clone(), vec![0.97; N2]),
        ("spike", spike, zero, vec![0.97; N2]),
        (
            "unit",
            xs_words(N2, 1).into_iter().map(unit_of).collect(),
            xs_words(N2, 2).into_iter().map(unit_of).collect(),
            xs_words(N2, 3).into_iter().map(factor_of).collect(),
        ),
        (
            "scaled",
            pair(4, 5),
            pair(6, 7),
            xs_words(N2, 8).into_iter().map(factor_of).collect(),
        ),
    ]
}

/// `tests/water-vectors.txt`: `water NAME 16384 HASH`, the FNV-1a hash of the bits of `before`
/// after one step on 128 × 128 cells, recorded from an independent model (the Lean model of koukan
/// up to commit edc6370, binary32 with round to nearest even).
#[test]
fn the_recorded_steps_hold() {
    assert_eq!(N, 128);
    let expected: Vec<(String, u64)> = include_str!("water-vectors.txt")
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split(' ').collect();
            assert_eq!((f[0], f[2]), ("water", "16384"), "unexpected line {l}");
            (f[1].to_string(), u64::from_str_radix(f[3], 16).unwrap())
        })
        .collect();
    let inputs = vector_inputs();
    assert_eq!(inputs.len(), expected.len());
    for ((name, now, mut before, keep), (ename, ehash)) in inputs.into_iter().zip(expected) {
        assert_eq!(name, ename);
        elias_step(N, &now, &mut before, &keep);
        assert_eq!(fnv1a(before.iter().map(|x| x.to_bits())), ehash, "vector {name}");
    }
}

/// The border cells are never written, whatever the inputs.
#[test]
fn the_border_is_not_written() {
    let now: Vec<f32> = xs_words(N2, 9).into_iter().map(unit_of).collect();
    let mut before = vec![12_345.0f32; N2];
    elias_step(N, &now, &mut before, &vec![1.0; N2]);
    for (k, h) in before.iter().enumerate() {
        let (i, j) = (k % N, k / N);
        let border = i == 0 || j == 0 || i == N - 1 || j == N - 1;
        assert_eq!(border, h.to_bits() == 12_345.0f32.to_bits(), "cell {i}, {j}");
    }
}

/// Steps `g` with `advance(step)` (one tick each) and the free step on a copy of its heights,
/// poking every `every` steps (a poke changes `now` only: `lag` is 0 for these grids); returns
/// the number of compared and of mismatched heights.
#[expect(clippy::many_single_char_names, reason = "the grid, its side and the cell index")]
fn follow(mut g: GridWater, pokes: &[(f32, f32, f32)], steps: usize, every: usize) -> (usize, usize) {
    let n = g.side();
    assert_eq!(n, N);
    let keep: Vec<f32> = g.keep().to_vec();
    let mut now = vec![0.0f32; N2];
    let mut before = vec![0.0f32; N2];
    let read = |g: &GridWater| -> Vec<u32> { (0..N2).map(|k| g.height(k % n, k / n).to_bits()).collect() };
    let (mut compared, mut bad) = (0, 0);
    for s in 0..steps {
        if s % every == 0 {
            let (x, z, h) = pokes[(s / every) % pokes.len()];
            g.poke(x, z, h);
            now = read(&g).into_iter().map(f32::from_bits).collect();
        }
        g.advance(Seconds(g.step()));
        elias_step(N, &now, &mut before, &keep);
        std::mem::swap(&mut now, &mut before);
        bad += read(&g).iter().zip(&now).filter(|(x, y)| **x != y.to_bits()).count();
        compared += N2;
    }
    (compared, bad)
}

/// `GridWater::new` (1/60 s, damping 0.97) with damped discs and a reflecting disc, and
/// `GridWater::physical` (Courant number 1/√2 and Elias damping, 128 cells a side): 1200 steps
/// each, with drops near the middle, inside a damped disc and on the border row.
#[test]
fn grid_water_follows_the_step() {
    let mut g = GridWater::new(0.99);
    g.cover(&[
        Cover {
            x: 0.3,
            z: 0.2,
            r: 0.15,
        },
        Cover {
            x: -0.4,
            z: -0.1,
            r: 0.1,
        },
    ]);
    g.wall(&[[0.0, -0.5, 0.08]]);
    assert_eq!(g.step().to_bits(), STEP.to_bits());
    let border = (g.coord(N / 2), g.coord(0));
    let pokes = [
        (0.05, -0.02, 0.01),
        (0.3, 0.2, 0.02),
        (-0.6, 0.3, 0.005),
        (border.0, border.1, 0.01),
    ];
    let (c1, b1) = follow(g, &pokes, 1200, 37);
    let p = GridWater::physical(1.0, Ripples::new(0.225), N);
    let (c2, b2) = follow(p, &pokes, 1200, 41);
    assert_eq!((c1, c2), (1200 * N2, 1200 * N2));
    assert_eq!((b1, b2), (0, 0));
}

/// A surface left alone comes to rest, which the damping alone never reaches: it leaves subnormal heights for ever.
/// Until then the heights are the bits of the plain step, and at that moment none of them is above 1e-30. A drop on the
/// side of the grid is no exception.
#[test]
fn a_surface_left_alone_comes_to_rest() {
    let mut covered = GridWater::new(1.0);
    covered.cover(&[
        Cover {
            x: 0.3,
            z: 0.2,
            r: 0.15,
        },
        Cover {
            x: -0.4,
            z: -0.1,
            r: 0.3,
        },
    ]);
    covered.wall(&[[0.0, -0.5, 0.08]]);
    let middle = &[(0.1, 0.2)][..];
    let sides = &[(0.99, 0.0), (-0.98, 0.05), (0.0, 0.97), (-0.05, -0.99)][..];
    for (name, mut g, drops) in [
        ("open", GridWater::new(1.0), middle),
        ("covered", covered, middle),
        ("sides", GridWater::new(1.0), sides),
    ] {
        let read = |g: &GridWater| -> Vec<f32> { (0..N2).map(|k| g.height(k % N, k / N)).collect() };
        for &(x, z) in drops {
            g.poke(x, z, 0.01);
        }
        let keep = g.keep().to_vec();
        let (mut now, mut before) = (read(&g), vec![0.0_f32; N2]);
        let mut rest = None;
        for step in 1..=6000 {
            g.advance(Seconds(g.step()));
            elias_step(N, &now, &mut before, &keep);
            std::mem::swap(&mut now, &mut before);
            let heights = read(&g);
            if rest.is_none() && heights.iter().all(|h| *h == 0.0) {
                assert!(now.iter().all(|h| h.abs() < 1e-30), "{name}: at rest too early");
                rest = Some(step);
            }
            let same = heights.iter().zip(&now).all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(same || rest.is_some(), "{name}: step {step} differs");
        }
        assert!(rest.is_some(), "{name}: still moving");
        assert!(read(&g).iter().all(|h| *h == 0.0), "{name}: moving again");
        assert!(now.iter().any(|h| *h != 0.0), "{name}: the plain step came to rest");
    }
}

/// One poke that is not a number must not reach the heights: a NaN there spreads to the whole surface.
#[test]
fn a_poke_that_is_not_finite_changes_nothing() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    let pokes = bad
        .iter()
        .flat_map(|&v| [[v, 0.0, 0.01], [0.0, v, 0.01], [0.0, 0.0, v]]);
    let mut g = GridWater::new(1.0);
    g.poke(0.1, 0.0, 0.01);
    let before = g.clone();
    let mut queued = GridWater::new(1.0);
    queued.defer(true);
    for [x, z, height] in pokes {
        g.poke(x, z, height);
        queued.poke(x, z, height);
    }
    for (i, j) in (0..g.side()).flat_map(|j| (0..g.side()).map(move |i| (i, j))) {
        assert_eq!(g.height(i, j).to_bits(), before.height(i, j).to_bits(), "{i} {j}");
    }
    assert!(queued.take_plan().pokes.is_empty());

    // A finite height that a wide poke raises above the largest `f32`
    let wide = Stepping {
        poke_width: 1.0,
        ..Stepping::DEVICE
    };
    let mut g = GridWater::physical_with(1.0, Ripples::new(1.0), 64, wide);
    g.poke(0.0, 0.0, f32::MAX);
    assert_eq!(g.energy().to_bits(), 0.0_f32.to_bits());
}

/// The number of steps that `advance(dt)` takes.
fn steps_of(g: &mut GridWater, dt: f32) -> u32 {
    g.advance(Seconds(dt));
    g.take_plan().runs.iter().map(|r| r.1).sum()
}

/// From 4 to 1000 frames a second, and for frames that take turns to be short and long, a minute has its 3600 steps, give
/// or take one. The steps are counted in the plan for a GPU. After a pause of 100 s, about 0.25 s is made up.
#[test]
fn a_minute_has_as_many_steps_at_any_frame_rate() {
    let grid = || {
        let mut g = GridWater::new(1.0);
        g.defer(true);
        g
    };
    for rate in [
        4.0, 4.1, 5.0, 24.0, 30.0, 50.0, 59.94, 60.0, 72.0, 90.0, 120.0, 144.0, 240.0, 1000.0_f32,
    ] {
        let (mut g, mut time, mut steps) = (grid(), 0.0_f64, 0);
        while time < 60.0 - 1e-3 {
            steps += steps_of(&mut g, 1.0 / rate);
            time += f64::from(1.0 / rate);
        }
        let expected = time / f64::from(STEP);
        assert!(
            (f64::from(steps) - expected).abs() <= 1.01,
            "{rate}: {steps} for {expected}"
        );
    }
    let (mut g, mut steps) = (grid(), 0);
    for _ in 0..600 {
        steps += steps_of(&mut g, 0.003) + steps_of(&mut g, 0.097);
    }
    assert!((3599..=3601).contains(&steps), "{steps}");
    let paused = steps_of(&mut grid(), 100.0);
    assert!((15..=16).contains(&paused), "{paused}");
}

/// Eight frames of half a step, four of a step and one of four steps give the same bits.
#[test]
fn long_and_short_frames_give_the_same_surface() {
    let mut grids = [0.5, 1.0, 4.0].map(|steps| (steps, GridWater::new(1.0)));
    for (_, g) in &mut grids {
        g.poke(0.1, 0.2, 0.01);
    }
    for round in 0..75 {
        let [half, one, four] = grids.each_mut().map(|(steps, g)| {
            let mut done = 0.0;
            while done < 4.0 {
                g.advance(Seconds(STEP * *steps));
                done += *steps;
            }
            (0..N2).map(|k| g.height(k % N, k / N).to_bits()).collect::<Vec<_>>()
        });
        assert!(half == one && one == four, "round {round}");
    }
}

/// A time that is not finite or not above 0 is as if the call had not been made: the steps after it are the same.
#[test]
fn a_time_that_says_nothing_changes_nothing() {
    for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, -0.0, 0.0] {
        let mut g = GridWater::new(1.0);
        g.defer(true);
        assert_eq!(steps_of(&mut g, STEP * 0.75), 0);
        assert_eq!(steps_of(&mut g, dt), 0, "{dt}");
        assert_eq!(steps_of(&mut g, STEP * 0.5), 1, "{dt}");
        assert_eq!(steps_of(&mut g, STEP), 1, "{dt}");
    }
}
