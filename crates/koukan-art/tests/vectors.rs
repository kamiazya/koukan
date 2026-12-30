//! The recorded vectors (`test-vectors/` at the root of the repository, and `tests/vectors/`):
//! inputs and outputs as f32 bits, recorded from an independent model of each formula (the Lean
//! models of koukan up to commit edc6370, binary32 with round to nearest even, every operation
//! rounded once, the WGSL built-ins by their definitions).
//!
//! The model wrote three things differently from these functions, so those rows are compared
//! within a tolerance (measured, then rounded up), and every other row bit for bit:
//! * the cube root of `OKLab` (`oklab`, `envelope_pond`): the model's exact cube root, here
//!   `powf(x, 1.0 / 3.0)` as in the WGSL;
//! * `exp` of the sumi ink: the model's polynomial, here `f32::exp`;
//! * the stroke paint, which the model computed in parts (it had no `sin` or real `pow`): the
//!   parts are not functions here, so its rows are not compared (the whole function is compared
//!   with a real-number reading in `tests/reference.rs` and with the GPU in `koukan-gpu-check`).

use koukan_art::{brush, color, marks, pigment, pond, print, sumi};

fn rows(text: &str) -> Vec<(String, Vec<f32>)> {
    text.lines()
        .map(|l| {
            let mut f = l.split(' ');
            let _area = f.next().unwrap();
            let kind = f.next().unwrap().to_string();
            (
                kind,
                f.map(|h| f32::from_bits(u32::from_str_radix(h, 16).unwrap())).collect(),
            )
        })
        .collect()
}

fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

/// Asserts `got` equals the last value of `row` bit for bit (any NaN equals any NaN).
fn exact(kind: &str, row: &[f32], got: f32) {
    let want = row[row.len() - 1];
    assert!(
        same(got, want),
        "{kind} {:?}: got {got:e} ({:08x}), want {want:e} ({:08x})",
        &row[..row.len() - 1],
        got.to_bits(),
        want.to_bits()
    );
}

/// The largest absolute difference, where both are finite; panics if one is NaN alone.
fn near(kind: &str, row: &[f32], got: f32, worst: &mut f32) {
    let want = row[row.len() - 1];
    assert_eq!(got.is_nan(), want.is_nan(), "{kind} {row:?}: got {got}");
    if want.is_finite() || got.is_finite() {
        *worst = worst.max((got - want).abs());
    }
}

#[test]
fn brush() {
    let mut n = 0;
    for (kind, r) in rows(include_str!("../../../test-vectors/brush.txt")) {
        match kind.as_str() {
            "cv_stroke_lift" => exact(&kind, &r, brush::cv_stroke_lift(r[0])),
            "cv_stroke_width" => exact(&kind, &r, brush::cv_stroke_width(r[0], r[1], r[2], r[3])),
            _ => panic!("{kind}"),
        }
        n += 1;
    }
    assert_eq!(n, 2357);
}

#[test]
fn color() {
    let (mut n, mut worst) = (0, 0.0f32);
    for (kind, r) in rows(include_str!("vectors/color-vectors.txt")) {
        let g = |i: usize| r.get(i).copied().unwrap_or(0.0);
        let c = [g(0), g(1), g(2)];
        match kind.as_str() {
            "oklab_l" => near(&kind, &r, color::oklab(c)[0], &mut worst),
            "oklab_a" => near(&kind, &r, color::oklab(c)[1], &mut worst),
            "oklab_b" => near(&kind, &r, color::oklab(c)[2], &mut worst),
            "from_oklab_r" => exact(&kind, &r, color::from_oklab(c)[0]),
            "from_oklab_g" => exact(&kind, &r, color::from_oklab(c)[1]),
            "from_oklab_b" => exact(&kind, &r, color::from_oklab(c)[2]),
            "luma" => exact(&kind, &r, color::luma(c)),
            "hash21" => exact(&kind, &r, color::hash21([r[0], r[1]])),
            "value_noise" => exact(&kind, &r, color::value_noise([r[0], r[1]])),
            // The model's own cube root, which is not a function here
            "oklab_cbrt" => continue,
            _ => panic!("{kind}"),
        }
        n += 1;
    }
    println!("color: {n} rows, oklab within {worst:e} of the model");
    assert_eq!(n, 8142 - 861);
    assert!(worst <= OKLAB_TOLERANCE, "{worst:e}");
}

/// The measured largest difference of `oklab` from the model's exact cube root over the recorded
/// inputs, rounded up.
const OKLAB_TOLERANCE: f32 = 4e-7;

#[test]
fn marks() {
    let mut n = 0;
    for (kind, r) in rows(include_str!("vectors/marks-vectors.txt")) {
        match kind.as_str() {
            "cv_stroke_bend" => exact(&kind, &r, marks::cv_stroke_bend(r[0], r[1], r[2], r[3])),
            "cv_stroke_split" => exact(&kind, &r, marks::cv_stroke_split(r[0], r[1], r[2], r[3], r[4], r[5])),
            "cv_stroke_outline" => exact(
                &kind,
                &r,
                marks::cv_stroke_outline(r[0], r[1], r[2], r[3], r[4], r[5], r[6], r[7]),
            ),
            _ if kind.starts_with("cv_stroke_paint_") => continue,
            _ => panic!("{kind}"),
        }
        n += 1;
    }
    assert_eq!(n, 3 * 307);
}

#[test]
fn pigment() {
    let mut n = 0;
    for (kind, r) in rows(include_str!("../../../test-vectors/pigment.txt")) {
        let g = |i: usize| r.get(i).copied().unwrap_or(0.0);
        let (a, b) = ([g(0), g(1), g(2)], [g(3), g(4), g(5)]);
        match kind.as_str() {
            "pg_ks" => exact(&kind, &r, pigment::pg_ks([r[0]; 3])[0]),
            "pg_km_r" => exact(&kind, &r, pigment::pg_km(a, b, g(6))[0]),
            "pg_km_g" => exact(&kind, &r, pigment::pg_km(a, b, g(6))[1]),
            "pg_km_b" => exact(&kind, &r, pigment::pg_km(a, b, g(6))[2]),
            "pg_km_stable_r" => exact(&kind, &r, pigment::pg_km_stable(a, b, g(6))[0]),
            "pg_km_stable_g" => exact(&kind, &r, pigment::pg_km_stable(a, b, g(6))[1]),
            "pg_km_stable_b" => exact(&kind, &r, pigment::pg_km_stable(a, b, g(6))[2]),
            "pg_body" => exact(&kind, &r, pigment::pg_body([r[0]; 3], [r[1]; 3])[0]),
            "pg_body_stable" => exact(&kind, &r, pigment::pg_body_stable([r[0]; 3], [r[1]; 3])[0]),
            _ => panic!("{kind}"),
        }
        n += 1;
    }
    assert_eq!(n, 4693);
}

#[test]
fn pond() {
    let (mut n, mut worst) = (0, 0.0f32);
    for (kind, r) in rows(include_str!("vectors/pond-vectors.txt")) {
        let got = pond::envelope_pond([r[0], r[1], r[2]], [r[3], r[4]], [r[5], r[6]], r[7]);
        let c = match kind.as_str() {
            "envelope_pond_r" => 0,
            "envelope_pond_g" => 1,
            "envelope_pond_b" => 2,
            _ => panic!("{kind}"),
        };
        near(&kind, &r, got[c], &mut worst);
        n += 1;
    }
    println!("pond: {n} rows, within {worst:e} of the model");
    assert_eq!(n, 3 * 536);
    assert!(worst <= POND_TOLERANCE, "{worst:e}");
}

/// The measured largest difference of `envelope_pond` from the model over the recorded inputs,
/// rounded up.
const POND_TOLERANCE: f32 = 9e-7;

#[test]
fn print() {
    let mut n = 0;
    for (kind, r) in rows(include_str!("../../../test-vectors/print.txt")) {
        assert_eq!(kind, "print_steps");
        exact(&kind, &r, print::print_steps(r[0], r[1], r[2]));
        n += 1;
    }
    assert_eq!(n, 2130);
}

#[test]
#[expect(clippy::many_single_char_names, reason = "paper, wash and their copies")]
fn sumi() {
    let (mut n, mut worst) = (0, [0u32; 2]);
    for (kind, r) in rows(include_str!("../../../test-vectors/sumi.txt")) {
        let c = match kind.as_str() {
            "r" => 0,
            "g" => 1,
            "b" => 2,
            _ => panic!("{kind}"),
        };
        let (paper, wash, v) = (r[0], r[1], r[2]);
        let mut p = [1.0; 3];
        let mut w = [1.0; 3];
        p[c] = paper;
        w[c] = wash;
        let got = sumi::sumi_ink(p, w, v)[c];
        let want = r[3];
        n += 1;
        if same(got, want) {
            continue;
        }
        assert!(!got.is_nan() && !want.is_nan(), "{kind} {r:?}: got {got:e}");
        assert_eq!(
            got.is_sign_negative(),
            want.is_sign_negative(),
            "{kind} {r:?}: got {got:e}"
        );
        let far = usize::from(!(0.0..=1.0).contains(&v));
        worst[far] = worst[far].max(got.to_bits().abs_diff(want.to_bits()));
    }
    println!(
        "sumi: {n} rows, within {} ULP of the model for v in [0, 1] and {} elsewhere",
        worst[0], worst[1]
    );
    assert_eq!(n, 3306);
    assert!(worst[0] <= SUMI_ULP[0] && worst[1] <= SUMI_ULP[1], "{worst:?}");
}

/// The measured largest distance of `sumi_ink` from the model's polynomial `exp` on the recorded
/// inputs, in ULP: for `v` in [0, 1], and elsewhere.
const SUMI_ULP: [u32; 2] = [1, 2];
