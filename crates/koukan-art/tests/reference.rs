//! Properties and real-number references (`f64`) of the formulas, and the WGSL composition.
#![expect(clippy::float_cmp, reason = "exact values are the point of these tests")]

use koukan_art::wgsl::{Shader, compose};
use koukan_art::{color, marks, pigment, pond, print};

/// The stroke paint against the same formula over the real numbers (`f64`, the literals as
/// decimals; the noise of the grooves is the `f32` one, as the formula hashes `f32` values), on a
/// grid of the parameters' ranges.
#[test]
fn stroke_paint_is_near_the_real_formula() {
    let mix = |a: f64, b: f64, t: f64| a * (1.0 - t) + b * t;
    let clamp = |x: f64, lo: f64, hi: f64| x.max(lo).min(hi);
    let smooth = |lo: f64, hi: f64, x: f64| {
        let t = clamp((x - lo) / (hi - lo), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let real = |a: f64, t: f64, speed: f64, v: f64, u: f32, wide: f64, h2: f64, h3: f32| {
        let along = clamp((t + 1.0) * 0.5, 0.0, 1.0);
        let amount = mix(1.0, mix(0.55, 0.2, speed), along.powf(mix(1.2, 0.7, speed)));
        let start_heap = 0.7 * (-((along - 0.1) / 0.07).powi(2)).exp();
        let end_heap = 0.6 * (1.0 - speed) * (-((along - 0.9) / 0.05).powi(2)).exp();
        let ends = smooth(0.0, 0.1, along) * (1.0 - smooth(0.9, 1.0, along));
        let ridge = amount * 0.45 * smooth(0.35, 0.72, a) * (1.0 - smooth(0.72, 1.0, a));
        let body = amount * (1.0 - smooth(0.55, 1.0, a));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the f32 noise input, as the formula computes it"
        )]
        let noise = f64::from(color::value_noise([u / (wide as f32).max(1.0) * 2.0, h3 * 9.0]));
        let groove = (0.04 + 0.14 * (1.0 - amount))
            * (v * 22.0 / wide.max(1.0) + h2 * 6.0).sin()
            * (0.5 + 0.5 * noise)
            * (1.0 - a);
        (body + ridge + groove) * ends + (start_heap + end_heap) * (1.0 - a * a)
    };
    let mut worst = 0.0f64;
    let steps = |n: u16, lo: f32, hi: f32| (0..=n).map(move |k| lo + (hi - lo) * f32::from(k) / f32::from(n));
    for a in steps(10, 0.0, 1.0) {
        for t in steps(40, -1.0, 1.0) {
            for speed in steps(4, 0.0, 1.0) {
                for v in steps(6, -12.0, 12.0) {
                    for wide in [1.0f32, 8.0, 24.0] {
                        let (u, h2, h3) = (3.5 * v + 1.0, 0.37, 0.61);
                        let got = marks::cv_stroke_paint(a, t, speed, v, u, wide, h2, h3);
                        let want = real(
                            a.into(),
                            t.into(),
                            speed.into(),
                            v.into(),
                            u,
                            wide.into(),
                            h2.into(),
                            h3,
                        );
                        worst = worst.max((f64::from(got) - want).abs());
                    }
                }
            }
        }
    }
    println!("stroke paint: within {worst:e} of the real formula");
    assert!(worst < 5e-7, "{worst:e}");
}

/// The stable reflectance on every 64th `f32` ratio in [0, 2^17]: in (0, 1], never increasing,
/// within 4 ULP of the real value `1 / ((1 + q) + sqrt(q q + 2 q))`.
#[test]
fn stable_reflectance_is_accurate_and_decreasing() {
    let (mut last, mut worst) = (f32::INFINITY, 0u32);
    for bits in (0..=131_072.0f32.to_bits()).step_by(64) {
        let q = f32::from_bits(bits);
        let r = pigment::pg_body_stable([q; 3], [1.0; 3])[0];
        let q64 = f64::from(q);
        #[expect(clippy::cast_possible_truncation, reason = "the real value rounded to f32")]
        let real = (1.0 / ((1.0 + q64) + (q64 * q64 + 2.0 * q64).sqrt())) as f32;
        assert!(r > 0.0 && r <= 1.0 && r <= last, "q {q}: {r}");
        worst = worst.max(r.to_bits().abs_diff(real.to_bits()));
        last = r;
    }
    assert!(worst <= 4, "{worst} ULP");
    // The cancellation of the plain form, and the stable form at the same place
    let (k, s) = ([f32::from_bits(0x4115_9B1B); 3], [f32::from_bits(0x37E5_4FBE); 3]);
    assert_eq!(pigment::pg_body(k, s)[0], -0.007_812_5);
    assert_eq!(pigment::pg_body_stable(k, s)[0].to_bits(), 0x36B3_6D2E);
}

/// A cloud size at or near 0 (or a NaN) no longer gives a NaN; from 0.5 up nothing changes.
#[test]
fn pond_floors_the_cloud_size() {
    let (c, p) = ([0.2, 0.5, 0.7], [517.25, 1033.5]);
    let at = |y: f32| pond::envelope_pond(c, p, [0.8, y], 0.3);
    for y in [0.0, -0.0, 1e-30, 3e-38, 0.000_999, f32::NAN] {
        assert_eq!(at(y).map(f32::to_bits), at(0.001).map(f32::to_bits), "size {y}");
        assert!(at(y).iter().all(|x| x.is_finite() && *x >= 0.0));
    }
    assert_ne!(at(0.5), at(0.001));
}

#[test]
fn tone_steps_keep_black_and_white() {
    for n in 1..=16u8 {
        for k in 0..=32u8 {
            let soft = f32::from(k) / 64.0;
            assert_eq!(print::print_steps(0.0, n.into(), soft).to_bits(), 0, "{n} {soft}");
            assert_eq!(print::print_steps(1.0, n.into(), soft), 1.0, "{n} {soft}");
        }
    }
}

/// The values of `soft` for which the documentation of the two functions promises a NaN, and none.
#[test]
fn an_empty_soft_edge_is_a_nan() {
    let step = |soft: f32| print::print_steps(0.125, 4.0, soft);
    let last = 2.0_f32.powi(-26);
    assert!([0.0, f32::from_bits(1), 1e-10, last].iter().all(|&soft| step(soft).is_nan()));
    assert!([last.next_up(), 1e-7, 0.01].iter().all(|&soft| step(soft).is_finite()));

    // the end of a square stroke, exactly on the outline
    let edge = |soft: f32| marks::cv_stroke_outline(1.0, 0.0, 0.5, 1.0, soft, 0.0, 0.0, 0.3);
    assert!(edge(0.0).is_nan());
    assert!([f32::from_bits(1), 1e-10, 0.1].iter().all(|&soft| edge(soft) == 0.0));
}

#[test]
fn oklab_keeps_white_and_black() {
    let white = color::oklab([1.0; 3]);
    assert!(
        (white[0] - 1.0).abs() < 1e-6 && white[1].abs() < 1e-6 && white[2].abs() < 1e-6,
        "{white:?}"
    );
    assert_eq!(color::oklab([0.0; 3]), [0.0; 3]);
    assert!(color::from_oklab([0.3, -0.4, 0.4]).iter().all(|&x| x >= 0.0));
}

#[test]
fn composition_puts_each_module_once_after_what_it_needs() {
    for s in Shader::ALL {
        assert!(!s.text().contains("import "), "{s:?}");
        for n in s.needs() {
            assert!(n.needs().is_empty(), "{n:?}: compose follows one level of needs");
            let pos = |x: Shader| Shader::ALL.iter().position(|&y| y == x);
            assert!(pos(*n) < pos(s), "{n:?} before {s:?}");
        }
    }
    let all = compose(&Shader::ALL);
    let one = compose(&[Shader::Marks, Shader::Pond, Shader::Color]);
    assert_eq!(one.matches("fn oklab(").count(), 1);
    assert!(one.contains("fn cv_stroke_lift(") && !one.contains("fn sumi_ink("));
    assert_eq!(all.matches("fn value_noise(").count(), 1);
}
