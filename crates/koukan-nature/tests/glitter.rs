//! Moon glitter on water, the queue for a GPU, and motion that repeats (`water`, `wind`), against what their documentation
//! says.
#![cfg(feature = "water")]

use koukan_nature::{
    water::{
        glitter::{COUNT, DISTURBED, FADE, FULL, Glint, MoonGlitter, ON, Pool, RATE_MAX, RATE_MIN, RIM, STRAY, STRAY_BRIGHT, WINDY, spread_for},
        grid::GridWater,
    },
    wind::looping,
};
use koukan_util::units::{Seconds, Share};

const POOL: Pool = Pool {
    x: 3.0,
    z: -2.0,
    radius: 8.0,
};

/// Glints of one cycle per unit of phase, all at the start of a cycle at phase 0.
fn even(near: usize, stray: usize) -> MoonGlitter {
    let pool = (stray > 0).then_some(POOL);
    let count = near + stray;
    MoonGlitter::with_tempo(near, pool, vec![1.0; count], vec![0.0; count], 5).unwrap()
}

#[test]
fn the_counts_of_glints_must_fit() {
    let new = |near: usize, pool: bool, rates: usize, offsets: usize| {
        MoonGlitter::with_tempo(near, pool.then_some(POOL), vec![1.0; rates], vec![0.0; offsets], 1).map(|g| g.glints().len())
    };
    assert_eq!(new(3, false, 3, 3), Some(3));
    assert_eq!(new(3, true, 3, 3), Some(3));
    assert_eq!(new(3, true, 5, 5), Some(5));
    for (near, pool, rates, offsets) in [(0, true, 5, 5), (0, false, 0, 0), (3, false, 4, 4), (3, true, 2, 2), (3, true, 5, 4), (3, false, 3, 2)] {
        assert_eq!(new(near, pool, rates, offsets), None, "{near} {pool} {rates} {offsets}");
    }
    assert!(MoonGlitter::new(0, Some(POOL), 4, 1).is_none());
    assert_eq!(MoonGlitter::new(2, None, 4, 1).unwrap().glints().len(), 2);
    assert_eq!(MoonGlitter::standard(None).glints().len(), COUNT);
    assert_eq!(MoonGlitter::standard(Some(POOL)).glints().len(), COUNT + STRAY);
}

/// Wind and ripples widen the glitter. Without either no glint is lit.
#[test]
fn glitter_widens_with_the_waves() {
    let s = |stir: f32, ripple: f32| spread_for(Share::new(stir), Share::new(ripple));
    assert!(s(0.0, 0.0).abs() < 1e-9);
    assert!((s(1.0, 0.0) - WINDY).abs() < 1e-6 && (s(0.0, 1.0) - DISTURBED).abs() < 1e-6);
    assert!((s(0.5, 0.25) - 0.5 * WINDY - 0.25 * DISTURBED).abs() < 1e-6);

    let mut calm = even(200, 200);
    for spread in [0.0, -1.0] {
        calm.update(0.1, spread);
        assert!(calm.glints().iter().all(|g| g.bright.abs() < 1e-9));
    }
}

/// Around the moon the distance beyond the rim follows a Gaussian falloff: its mean square is twice the spread squared. A
/// glint is lit for the first fifth of its cycle, brightest in the middle, and dimmer farther out.
#[test]
fn glints_around_the_moon() {
    let mut glitter = even(4000, 0);
    let spread = 2.0;
    glitter.update(f64::from(ON) / 2.0, spread);
    let (mut square, mut left) = (0.0, 0);
    for g in glitter.glints() {
        let out = g.x.hypot(g.z) - RIM;
        assert!(out > -1e-5);
        square += out * out / 4000.0;
        left += i32::from(g.x < 0.0) + i32::from(g.z < 0.0);
        let d = out / spread;
        assert!((g.bright - (-FADE * d * d).exp()).abs() < 1e-4, "{g:?}");
    }
    assert!((square / (2.0 * spread * spread) - 1.0).abs() < 0.08, "{square}");
    assert!((3800..4200).contains(&left), "{left}");

    let place = |g: &Glint| (g.x.to_bits(), g.z.to_bits());
    let first = glitter.glints()[0];
    glitter.update(0.05, spread);
    let early = glitter.glints()[0];
    assert_eq!(place(&first), place(&early));
    assert!((early.bright / first.bright - (0.25 * std::f32::consts::PI).sin()).abs() < 1e-4);
    // A narrow spread is dimmer
    glitter.update(0.1, FULL / 2.0);
    let g = glitter.glints()[0];
    let d = (g.x.hypot(g.z) - RIM) / (FULL / 2.0);
    assert!((g.bright - 0.5 * (-FADE * d * d).exp()).abs() < 1e-4);
    glitter.update(0.21, spread);
    assert!(glitter.glints().iter().all(|g| g.bright.abs() < 1e-9));
    // The next flash is at a new place
    glitter.update(1.1, spread);
    assert_ne!(place(&glitter.glints()[0]), place(&first));
}

/// A glint of rate 2 and offset 0.3 starts to flash whenever 2 × the phase + 0.3 passes a whole number. The default rates
/// are spread over their range.
#[test]
fn each_glint_has_its_own_rate() {
    let mut one = MoonGlitter::with_tempo(1, None, vec![2.0], vec![0.3], 5).unwrap();
    for (phase, bright) in [(0.0, false), (0.34, false), (0.36, true), (0.44, true), (0.46, false), (0.84, false), (0.86, true)] {
        one.update(phase, FULL);
        assert_eq!(one.glints()[0].bright > 0.0, bright, "{phase}");
    }

    let mut glitter = MoonGlitter::new(300, None, 0, 3).unwrap();
    let mut flashes = vec![0_u16; 300];
    let mut lit = vec![false; 300];
    for i in 0..5000_u16 {
        glitter.update(f64::from(i) * 0.02, FULL);
        for ((g, lit), n) in glitter.glints().iter().zip(&mut lit).zip(&mut flashes) {
            let now = g.bright > 0.0;
            *n += u16::from(now && !*lit);
            *lit = now;
        }
    }
    // In a phase of 100
    let (least, most) = (*flashes.iter().min().unwrap(), *flashes.iter().max().unwrap());
    let (low, high) = (100.0 * RATE_MIN, 100.0 * RATE_MAX);
    assert!(f32::from(least) > low - 2.0 && f32::from(least) < low + 5.0, "{least}");
    assert!(f32::from(most) < high + 2.0 && f32::from(most) > high - 5.0, "{most}");
}

/// Strays lie evenly over the open water, but none is lit on the moon. They move with the pool.
#[test]
fn stray_glints() {
    let mut glitter = even(1, 4000);
    // Strays flash at 0.7 of the rate
    let phase = 0.1 / 0.7;
    glitter.update(phase, FULL);
    let strays = glitter.glints()[1..].to_vec();
    // The first glint stays around the moon, as without the pool
    let mut around = even(1, 0);
    around.update(phase, FULL);
    assert_eq!(glitter.glints()[0], around.glints()[0]);
    let (mut inner, mut dark) = (0, 0);
    for g in &strays {
        let from = (g.x - POOL.x).hypot(g.z - POOL.z);
        assert!(from <= POOL.radius + 1e-4);
        inner += i32::from(from < POOL.radius / 2.0);
        if g.x.hypot(g.z) < RIM {
            dark += 1;
            assert!(g.bright.abs() < 1e-9);
        } else {
            assert!((g.bright - STRAY_BRIGHT).abs() < 1e-4, "{g:?}");
        }
    }
    // A quarter within half of the radius, and (RIM / radius)² on the moon
    assert!((900..1100).contains(&inner), "{inner}");
    assert!((50..120).contains(&dark), "{dark}");

    glitter.shift_pool(0.5, -4.0);
    glitter.update(phase, FULL);
    for (a, b) in strays.iter().zip(&glitter.glints()[1..]) {
        assert!((b.x - a.x - 0.5).abs() < 1e-5 && (b.z - a.z + 4.0).abs() < 1e-5);
    }
    let mut alone = even(3, 0);
    alone.shift_pool(1.0, 1.0);
    alone.update(0.1, 1.0);
    let mut still = even(3, 0);
    still.update(0.1, 1.0);
    assert_eq!(alone.glints(), still.glints());
}

/// The range holds just the cells whose centres are within reach on each axis.
#[test]
fn cells_within_reach() {
    let grid = GridWater::new(1.0);
    let n = grid.side();
    for (x, z, reach) in [(0.0, 0.0, 0.1), (-0.95, 0.3, 0.2), (0.99, -0.99, 0.05), (0.2, 0.1, 9.0), (0.013, 0.4, 0.0)] {
        let within = |v: f32| {
            let mut cells = (0..n).filter(|&i| (grid.coord(i) - v).abs() <= reach);
            cells.next().map(|first| (first, cells.next_back().unwrap_or(first) + 1))
        };
        let want = within(x).zip(within(z)).map(|((a, b), (c, d))| (a, b, c, d));
        assert_eq!(grid.span(x, z, reach), want, "{x} {z} {reach}");
    }
    assert_eq!(grid.span(3.0, 0.0, 0.5), None);
    assert_eq!(grid.span(0.0, -3.0, 0.5), None);
    for bad in [f32::NAN, f32::INFINITY] {
        assert_eq!(grid.span(bad, 0.0, 1.0), None);
        assert_eq!(grid.span(0.0, bad, 1.0), None);
        assert_eq!(grid.span(0.0, 0.0, bad), None);
    }
}

/// For a GPU, work is queued in order and the heights here stay still. The factors go out once, and again on request.
#[test]
fn work_is_queued_for_a_gpu() {
    let mut grid = GridWater::new(1.0);
    assert!(!grid.deferred());
    grid.resend_keep();
    assert!(!grid.take_plan().keep_changed);
    grid.defer(true);
    assert!(grid.deferred());
    grid.poke(0.1, 0.2, 0.3);
    grid.advance(Seconds(grid.step() * 2.5));
    grid.poke(0.0, 0.0, 0.1);
    grid.resend_keep();
    let plan = grid.take_plan();
    assert!(plan.keep_changed && !plan.restart);
    assert_eq!(plan.pokes.len(), 2);
    assert_eq!(plan.runs, [(1, 2), (2, 0)]);
    assert!(!grid.take_plan().keep_changed);
    grid.poke(0.0, 0.0, 0.1);
    grid.resend_keep();
    let again = grid.take_plan();
    assert!(again.keep_changed);
    assert_eq!(again.pokes.len(), 1);
    assert!(grid.height_at(0.0, 0.0).abs() < 1e-9 && grid.height_at(0.1, 0.2).abs() < 1e-9);
    grid.defer(false);
    assert!(!grid.deferred());
}

/// Rates become whole numbers of cycles in the period, so that a phase returns to its start.
#[test]
fn motion_repeats_after_the_period() {
    assert_eq!(looping::period(), None);
    assert!((looping::rate(0.123, 1.0) - 0.123).abs() < 1e-9);
    looping::set_period(Some(10.0));
    assert_eq!(looping::period(), Some(10.0));
    for (rate, cycle, want) in [(0.123, 1.0, 0.1), (0.16, 1.0, 0.2), (0.04, 1.0, 0.0), (-0.123, 1.0, -0.1), (1.6, 6.0, 1.8)] {
        assert!((looping::rate(rate, cycle) - want).abs() < 1e-6, "{rate} {cycle}");
    }
    for cycle in [0.0, -1.0] {
        assert!((looping::rate(0.123, cycle) - 0.123).abs() < 1e-9);
    }
    // Other threads keep their own
    assert_eq!(std::thread::spawn(looping::period).join().unwrap(), None);
    for off in [None, Some(0.0), Some(-3.0)] {
        looping::set_period(Some(5.0));
        looping::set_period(off);
        assert_eq!(looping::period(), None);
    }
}
