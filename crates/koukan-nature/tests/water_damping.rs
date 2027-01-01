//! How fast the waves of the water grid fade, and that none grows, with both forms of the damping and both stencils.
#![cfg(feature = "water")]

use koukan_nature::water::grid::{COURANT_MAX, Damping, GridWater, KEEP_PER_SECOND, Stencil, Stepping};
use koukan_nature::water::ripple::Ripples;
use koukan_util::units::Seconds;

/// Pools of 64 cells a side and `radius` metres, with every damping and stencil, and with long and short steps.
fn pools(radius: f32) -> impl Iterator<Item = (Stepping, GridWater)> {
    let forms = [Damping::Elias, Damping::Viscous]
        .into_iter()
        .flat_map(|d| [Stencil::Cross, Stencil::Square].map(|s| (d, s)));
    forms
        .flat_map(|form| [COURANT_MAX, 0.35].map(|courant| (form, courant)))
        .map(move |((damping, stencil), courant)| {
            let stepping = Stepping {
                courant,
                damping,
                stencil,
                ..Stepping::DEVICE
            };
            (
                stepping,
                GridWater::physical_with(1.0, Ripples::new(radius), 64, stepping),
            )
        })
}

fn heights(g: &GridWater) -> Vec<f64> {
    let n = g.side();
    (0..n * n).map(|k| f64::from(g.height(k % n, k / n))).collect()
}

fn wait(g: &mut GridWater, seconds: f32) {
    let mut left = seconds;
    while left > 0.0 {
        g.advance(Seconds(g.step()));
        left -= g.step();
    }
}

/// Take two surfaces a and b. The sum over the cells of (a now * b before - a before * b now) does not swing as the
/// heights do. Each step multiplies it by the same factor, the square of the factor on the height of a wave that swings.
/// Here b is the surface a, three steps ahead.
#[test]
fn a_swinging_wave_fades_alike_in_every_form() {
    for radius in [0.225, 1.0] {
        for (stepping, mut a) in pools(radius) {
            a.poke(0.1, 0.2, 0.01);
            let mut b = a.clone();
            for _ in 0..3 {
                b.advance(Seconds(b.step()));
            }
            let mut cross = Vec::new();
            let mut before = (heights(&a), heights(&b));
            let mut seconds = 0.0;
            while seconds < 2.0 {
                a.advance(Seconds(a.step()));
                b.advance(Seconds(b.step()));
                let now = (heights(&a), heights(&b));
                let sum = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f64>();
                cross.push(sum(&now.0, &before.1) - sum(&before.0, &now.1));
                before = now;
                seconds += f64::from(a.step());
            }
            // The first sum is there after one step
            let kept = (cross[cross.len() - 1] / cross[0]).powf(1.0 / (seconds - f64::from(a.step())));
            // 0.0007 at most, with steps of 0.096 s
            assert!(
                (kept - f64::from(KEEP_PER_SECOND)).abs() < 1e-3,
                "{radius} m, {stepping:?}: {kept}"
            );
        }
    }
}

/// In a pool of 1 m with 64 cells a side, the longest waves do not swing with the viscous damping, and fade more slowly.
/// Once the shorter waves are gone, two thirds of the energy are left after each second, not 16%. After another minute less
/// than a billionth is left in every pool.
#[test]
fn long_waves_fade_more_slowly_with_the_viscous_damping() {
    for radius in [0.225, 1.0] {
        for (stepping, mut g) in pools(radius) {
            for i in 0..20_u8 {
                let turn = f32::from(i) * 2.4;
                g.poke(0.8 * turn.cos(), 0.8 * turn.sin(), 0.01);
                g.advance(Seconds(g.step()));
            }
            wait(&mut g, 2.0);
            let start = g.energy();
            wait(&mut g, 4.0);
            let kept = (g.energy() / start).powf(0.25);
            let slow = radius > 0.5 && stepping.damping == Damping::Viscous;
            // 0.153 to 0.195 and 0.656 to 0.677. The energy still swings a little.
            let expected = if slow { 0.6..0.72 } else { 0.14..0.21 };
            assert!(expected.contains(&kept), "{radius} m, {stepping:?}: {kept}");
            wait(&mut g, 60.0);
            assert!(g.energy() < 1e-9 * start, "{radius} m, {stepping:?}: {}", g.energy());
        }
    }
}

/// With both stencils, both forms of the damping, and the smallest, a middle and the largest Courant number, no height
/// grows above the highest one at the time of the drops. The pools have few cells and many, and short steps and long ones.
#[test]
fn no_wave_grows_without_drops() {
    let forms = [Damping::Elias, Damping::Viscous].map(|d| [Stencil::Cross, Stencil::Square].map(|s| (d, s)));
    let highest = |g: &GridWater| heights(g).iter().fold(0.0_f64, |high, h| high.max(h.abs()));
    for (damping, stencil) in forms.into_iter().flatten() {
        for (cells, radius) in [(8, 0.05), (8, 3.0), (65, 0.05), (65, 0.225)] {
            for courant in [0.0, 0.35, 9.0] {
                let stepping = Stepping {
                    courant,
                    damping,
                    stencil,
                    ..Stepping::DEVICE
                };
                let mut g = GridWater::physical_with(1.0, Ripples::new(radius), cells, stepping);
                let mut start = 0.0_f64;
                for i in 0..20_u8 {
                    let (turn, far) = (f32::from(i) * 2.4, f32::from(i) * 0.045);
                    let height = if i % 2 == 0 { 0.01 } else { -0.01 };
                    g.poke(far * turn.cos(), far * turn.sin(), height);
                    start = start.max(highest(&g));
                    g.advance(Seconds(g.step()));
                }
                for step in 0..1000 {
                    g.advance(Seconds(g.step()));
                    // 1.03 times at most
                    let high = highest(&g) / start;
                    assert!(
                        high < 1.2,
                        "{cells} cells, {radius} m, {stepping:?}, step {step}: {high}"
                    );
                }
            }
        }
    }
}
