//! Tests of the research candidates for the Kubelka–Munk reflectance (tests/common/km_stable.rs,
//! docs/research/km-stability.md). Written by hand. They assert the semantics the stable
//! functions are meant to have, the known defect of the current expression, and that the Rust
//! candidates are the same `f32` functions as the ones measured by
//! research/km-stability/measure.py (tests/km-stable-vectors.txt). Errors against the real
//! numbers are measured by that script, not asserted here.

use koukan_evident_rng::pigment::pg_body;

#[path = "common/km_stable.rs"]
mod km;
#[path = "common/brush_reading.rs"]
mod brush_orig;
#[path = "common/pigment_reading.rs"]
mod orig;

use km::*;

/// Every line of tests/km-stable-vectors.txt: `q` and the bits of A, B, C, D, E and the guarded
/// B, C, D, as numpy `float32` computed them.
#[test]
fn candidates_equal_the_measured_vectors() {
    let fs: [fn(f32) -> f32; 8] = [refl_a, refl_b, refl_c, refl_d, refl_e, refl_b_stable, refl_c_stable, refl_d_stable];
    let mut n = 0;
    for line in include_str!("km-stable-vectors.txt").lines().filter(|l| !l.starts_with('#')) {
        let w: Vec<u32> = line.split(' ').map(|h| u32::from_str_radix(h, 16).unwrap()).collect();
        let q = f32::from_bits(w[0]);
        for (j, f) in fs.iter().enumerate() {
            assert_eq!(f(q).to_bits(), w[j + 1], "candidate {j} at q = {q:e}");
        }
        // A is the generated pg_body with s = 1 (q / 1 = q).
        assert_eq!(pg_body(q, 1.0).to_bits(), w[1], "pg_body(q, 1) at q = {q:e}");
        n += 1;
    }
    assert_eq!(n, 2000);
}

/// The known input: the generated `pg_body` returns a negative reflectance (a defect of the `f32`
/// realisation), and so does the CPU reading of the original (tests/common/pigment_reading.rs, from
/// the hand copy of koukan-art's `pigment.wgsl`); the stable ones return a positive value within
/// one ULP of the correctly rounded `R(q)`, `0x36b36d2e` (measure.py's exact oracle).
#[test]
fn counterexample() {
    let (k, s) = (9.350_367_546_081_543_f32, 2.733_606_015_681_289e-5_f32);
    assert_eq!(body_ratio(k, s).to_bits(), 0x47b6_9fd7);
    assert_eq!(pg_body(k, s), -0.007_812_5);
    assert_eq!(orig::pg_body([k; 3], [s; 3]), [-0.007_812_5; 3]);
    let oracle = 0x36b3_6d2e_u32;
    for y in [pg_body_b(k, s), pg_body_c(k, s)] {
        assert!(y > 0.0);
        assert!(y.to_bits().abs_diff(oracle) <= 1, "{y:e}");
    }
}

/// `+inf` gives `+0`, every `q < 0` NaN, NaN NaN, `+0` and `-0` give 1.
#[test]
fn stable_semantics() {
    let fs: [fn(f32) -> f32; 3] = [refl_b_stable, refl_c_stable, refl_d_stable];
    let negatives = [-f32::MIN_POSITIVE * 1e-6, -1e-7, -1.0, -2.0, -3.0, -1e20, f32::MIN, f32::NEG_INFINITY];
    for (j, f) in fs.iter().enumerate() {
        assert_eq!(f(f32::INFINITY).to_bits(), 0, "candidate {j}");
        assert_eq!(f(0.0).to_bits(), 1f32.to_bits(), "candidate {j}");
        assert_eq!(f(-0.0).to_bits(), 1f32.to_bits(), "candidate {j}");
        assert!(f(f32::NAN).is_nan(), "candidate {j}");
        assert!(f(f32::from_bits(0x7f80_0001)).is_nan(), "candidate {j}");
        for &q in &negatives {
            assert!(f(q).is_nan(), "candidate {j} at {q:e}");
        }
    }
    // Without the guard B and C are not NaN at q <= -2 (negative control of the guard).
    assert_eq!(refl_b(-2.0), -1.0);
    assert_eq!(refl_c(-2.0), -1.0);
    // And the current expression is NaN at +inf rather than 0.
    assert!(refl_a(f32::INFINITY).is_nan());
}

/// On every 1024th `f32` from 0 to 2^17 (1,179,649 values): B and C are positive, at most 1 and
/// non-increasing in `q` (a test on these values, not a proof); A is not.
#[test]
fn sign_and_order_on_a_grid() {
    let grid = (0..=0x4800_0000_u32).step_by(1024).map(f32::from_bits);
    let fs: [(&str, fn(f32) -> f32); 2] = [("B", refl_b_stable), ("C", refl_c_stable)];
    for (name, f) in fs {
        let mut prev = f32::INFINITY;
        for q in grid.clone() {
            let y = f(q);
            assert!(y > 0.0 && y <= 1.0, "{name} at {q:e}: {y:e}");
            assert!(y <= prev, "{name} increases at {q:e}");
            prev = y;
        }
    }
    let a_neg = grid.clone().filter(|&q| refl_a(q) < 0.0).count();
    let a_up = grid.clone().zip(grid.skip(1)).filter(|&(p, q)| refl_a(q) > refl_a(p)).count();
    println!("km stable grid: A has {a_neg} negative results and {a_up} increases on the same grid");
    assert!(a_neg > 0 && a_up > 0);
}
