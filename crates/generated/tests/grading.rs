//! The generated colour grading (src/grading.rs) against the original (the copy
//! crates/original/koukan-art/src/grading.rs, compiled verbatim with the glam stand-in
//! tests/common/glam_shim.rs), against the Lean model's vectors, and against the same formulas
//! over the real numbers (`f64`). Written by hand.
//!
//! The calls of the reading through `black_box` keep a comparison at run time where the compiler
//! would otherwise prove both sides equal and remove it, or compute a part of both sides once.

// The copy of the original says `use glam::{Mat3, Vec3, Vec4}`; this crate stands in for glam.
extern crate self as glam;

#[path = "common/glam_shim.rs"]
mod glam_shim;
pub use glam_shim::{Mat3, Vec3, Vec4};

#[path = "../../original/koukan-art/src/grading.rs"]
#[allow(dead_code)]
mod original;

use koukan_evident_rng::grading as g;
use std::hint::black_box;
use std::thread;

const THREADS: u64 = 4;

type In = fn(f32) -> f32;

const GRADING_IN: [[In; 3]; 3] = [
    [g::grading_in_00, g::grading_in_01, g::grading_in_02],
    [g::grading_in_10, g::grading_in_11, g::grading_in_12],
    [g::grading_in_20, g::grading_in_21, g::grading_in_22],
];
const WHITE_BALANCE: [[In; 3]; 3] = [
    [g::white_balance_00, g::white_balance_01, g::white_balance_02],
    [g::white_balance_10, g::white_balance_11, g::white_balance_12],
    [g::white_balance_20, g::white_balance_21, g::white_balance_22],
];
const GRADING_OUT: [[fn() -> f32; 3]; 3] = [
    [g::grading_out_00, g::grading_out_01, g::grading_out_02],
    [g::grading_out_10, g::grading_out_11, g::grading_out_12],
    [g::grading_out_20, g::grading_out_21, g::grading_out_22],
];

fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

fn par<T: Send>(n: u64, f: impl Fn(u64, u64) -> T + Sync) -> Vec<T> {
    thread::scope(|s| {
        let f = &f;
        let hs: Vec<_> = (0..THREADS).map(|t| s.spawn(move || f(n * t / THREADS, n * (t + 1) / THREADS))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// The matrices of the original as decimals in `f64`, column by column, in the order
/// XYZ_TO_SRGB, SRGB_TO_XYZ, REC2020_TO_XYZ, XYZ_TO_REC2020, XYZ_TO_CIECAT16, CIECAT16_TO_XYZ.
const REAL: [[f64; 9]; 6] = [
    [3.2404542, -0.969266, 0.0556434, -1.5371385, 1.8760108, -0.2040259, -0.4985314, 0.041556, 1.0572252],
    [0.412456, 0.212673, 0.0193339, 0.357576, 0.715152, 0.119192, 0.180438, 0.072175, 0.950304],
    [0.636953, 0.2626983, 0.0, 0.1446169, 0.6780088, 0.0280731, 0.1688558, 0.0592929, 1.0608272],
    [1.7166634, -0.6666738, 0.0176425, -0.3556733, 1.6164557, -0.042777, -0.2533681, 0.0157683, 0.9422433],
    [0.401288, -0.250268, -0.002079, 0.650173, 1.204414, 0.048952, -0.051461, 0.045854, 0.953127],
    [1.862068, 0.387527, -0.015841, -1.011255, 0.621447, -0.034123, 0.149187, -0.008974, 1.049964],
];

type M = [[f64; 3]; 3];

fn real_mat(c: &[f64; 9]) -> M {
    let mut m = [[0.0; 3]; 3];
    for j in 0..3 {
        for i in 0..3 {
            m[i][j] = c[3 * j + i];
        }
    }
    m
}

fn real_mul(a: &M, b: &M) -> M {
    let mut m = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

/// `grading_in` and `white_balance` over the reals, from the same formulas and decimal constants.
fn real_grading(t: f64) -> (M, M) {
    let [s, sx, rx, xr, xc, cx] = REAL.map(|c| real_mat(&c));
    let k = t.clamp(-1.0, 1.0);
    let x = 0.31271 - k.max(0.0) * 0.066 - k.min(0.0) * 0.0214;
    let y = 2.87 * x - 3.0 * x * x - 0.275;
    let xyz = [x / y.max(1e-5), 1.0, (1.0 - x - y) / y.max(1e-5)];
    let lms: Vec<f64> = (0..3).map(|r| (0..3).map(|c| xc[r][c] * xyz[c]).sum()).collect();
    let d65 = [0.975533, 1.016483, 1.084837];
    let mut dm = [[0.0; 3]; 3];
    for r in 0..3 {
        dm[r][r] = d65[r] / lms[r];
    }
    let adapt = real_mul(&real_mul(&real_mul(&real_mul(&xr, &cx), &dm), &xc), &rx);
    let gi = real_mul(&real_mul(&adapt, &xr), &sx);
    (gi, real_mul(&real_mul(&s, &rx), &gi))
}

#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("grading-vectors.txt").lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let w: Vec<u32> = f[2..f.len() - 1].iter().map(|s| u32::from_str_radix(s, 16).unwrap()).collect();
        let x: Vec<f32> = w.iter().map(|&b| f32::from_bits(b)).collect();
        let want = f32::from_bits(u32::from_str_radix(f[f.len() - 1], 16).unwrap());
        let name = f[1];
        let ij = |p: &str| -> (usize, usize) {
            let d = name.strip_prefix(p).unwrap().as_bytes();
            (usize::from(d[0] - b'0'), usize::from(d[1] - b'0'))
        };
        let got = if name.starts_with("grading_in_") {
            let (i, j) = ij("grading_in_");
            GRADING_IN[i][j](x[0])
        } else if name.starts_with("white_balance_") {
            let (i, j) = ij("white_balance_");
            WHITE_BALANCE[i][j](x[0])
        } else if name.starts_with("grading_out_") {
            let (i, j) = ij("grading_out_");
            GRADING_OUT[i][j]()
        } else {
            match name {
                "vignette_mid_point" => g::vignette_mid_point(x[0], x[1], x[2]),
                "vignette_radius" => g::vignette_radius(x[0], x[1]),
                "vignette_aspect" => g::vignette_aspect(x[0], w[1], w[2]),
                other => panic!("unknown function {other}"),
            }
        };
        assert!(same(got, want), "line {line}: got {:08x}", got.to_bits());
        n += 1;
    }
    assert_eq!(n, 1188);
    println!("grading model vectors: {n} equal");
}

/// The temperatures: every `STRIDE`-th f32 bit pattern in [-1, 1] (both signs), every 2^16-th
/// bit pattern of all 2^32, and the edges.
const STRIDE: u32 = 16;

fn temperatures() -> Vec<f32> {
    let mut v: Vec<f32> = Vec::new();
    for b in (0..=0x3F80_0000u32).step_by(STRIDE as usize) {
        v.push(f32::from_bits(b));
        v.push(f32::from_bits(b | 0x8000_0000));
    }
    v.extend((0..1u64 << 16).map(|i| f32::from_bits((i << 16) as u32 | 0x1234)));
    v.extend([1.0, -1.0, f32::MIN_POSITIVE, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, f32::MAX, f32::MIN]);
    v
}

/// grading_in, white_balance and grading_out against the original, bit for bit (NaN: both NaN),
/// and both against the real numbers; grading_in of every NaN temperature among them equals
/// grading_in(+0) bit for bit.
#[test]
fn matrices_against_original() {
    for (i, row) in GRADING_OUT.iter().enumerate() {
        for (j, f) in row.iter().enumerate() {
            assert!(same(f(), original::grading_out().at(i, j)), "grading_out ({i}, {j})");
        }
    }
    let ts = temperatures();
    let n = ts.len() as u64;
    let parts = par(n, |lo, hi| {
        let (mut bad, mut real_in, mut real_wb) = (0u64, 0f64, 0f64);
        for &t in &ts[lo as usize..hi as usize] {
            let (oi, ow) = (original::grading_in(t), original::white_balance(t));
            let (ri, rw) = real_grading(f64::from(t));
            for i in 0..3 {
                for j in 0..3 {
                    let (gi, gw) = (GRADING_IN[i][j](t), WHITE_BALANCE[i][j](t));
                    bad += u64::from(!same(gi, oi.at(i, j))) + u64::from(!same(gw, ow.at(i, j)));
                    if t.is_finite() {
                        real_in = real_in.max((f64::from(gi) - ri[i][j]).abs());
                        real_wb = real_wb.max((f64::from(gw) - rw[i][j]).abs());
                    }
                }
            }
        }
        (bad, real_in, real_wb)
    });
    let (bad, real_in, real_wb) = parts.iter().fold((0, 0f64, 0f64), |a, p| (a.0 + p.0, a.1.max(p.1), a.2.max(p.2)));
    let id = (0..3).flat_map(|i| (0..3).map(move |j| (i, j))).fold(0f64, |m, (i, j)| {
        m.max((f64::from(WHITE_BALANCE[i][j](0.0)) - if i == j { 1.0 } else { 0.0 }).abs())
    });
    println!(
        "grading matrices: {n} temperatures x 18 entries: {bad} differ from the original; max |entry - real|: grading_in {real_in:.3e}, white_balance {real_wb:.3e}; white_balance(0) is {id:.3e} from the identity"
    );
    assert_eq!(bad, 0);
    let nans: Vec<f32> = ts.iter().copied().filter(|t| t.is_nan()).collect();
    let nan_bad = nans
        .iter()
        .filter(|&&t| (0..9).any(|k| GRADING_IN[k / 3][k % 3](t).to_bits() != GRADING_IN[k / 3][k % 3](0.0).to_bits()))
        .count();
    println!("grading_in: {} NaN temperatures, {nan_bad} differ from grading_in(+0) in some entry", nans.len());
    assert_eq!(nans.len(), 257);
    assert_eq!(nan_bad, 0);
}

/// The original's radius (`vignette_parameters(..).y`).
fn original_radius(r: f32, f: f32) -> f32 {
    original::vignette_parameters(original::Vignette { mid_point: 0.0, roundness: r, feather: f }, 1, 1).y
}

/// The vignette parameters against the original's `vignette_parameters`, bit for bit (NaN: both
/// NaN), on a grid and on random inputs, including values outside [0, 1] and sizes up to u32::MAX.
/// The radius takes a negative roundness as `+0` (koukan #33; upstream Filament clamps the
/// roundness to [0, 1], the original does not), so where `roundness < 0` it is compared with the
/// original at roundness `+0`, and the original is asserted to give a NaN there: the earlier
/// program equalled the original on these inputs too, NaN included, and the comparison is now as
/// strict, against the value chosen instead of the NaN.
#[test]
fn vignette_against_original() {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        s.wrapping_mul(0x2545_F491_4F6C_DD1D)
    };
    let unit = |r: u64| (r >> 40) as f32 / (1u64 << 24) as f32;
    let mut inputs: Vec<([f32; 3], u32, u32)> = Vec::new();
    let q = [-0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5, f32::NAN];
    let sizes = [(0, 0), (1, 0), (0, 1), (1920, 1080), (1080, 2400), (4096, 1), (u32::MAX, 1), (1, u32::MAX)];
    for &a in &q {
        for &b in &q {
            for &c in &q {
                for &(w, h) in &sizes {
                    inputs.push(([a, b, c], w, h));
                }
            }
        }
    }
    for _ in 0..10_000_000 {
        let (a, b, c) = (unit(next()), unit(next()), unit(next()));
        let (w, h) = ((next() >> 50) as u32, (next() >> 50) as u32);
        inputs.push(([2.0 * a - 0.5, 2.0 * b - 0.5, 2.0 * c - 0.5], w, h));
    }
    let (mut bad, mut clamped, mut not_nan) = (0u64, 0u64, 0u64);
    for &([m, r, f], w, h) in &inputs {
        let o = black_box(original::vignette_parameters as fn(original::Vignette, u32, u32) -> Vec4)(original::Vignette { mid_point: m, roundness: r, feather: f }, w, h);
        let radius = if r < 0.0 {
            clamped += 1;
            not_nan += u64::from(!o.y.is_nan());
            original_radius(0.0, f)
        } else {
            o.y
        };
        bad += u64::from(!same(g::vignette_mid_point(m, r, f), o.x))
            + u64::from(!same(g::vignette_radius(r, f), radius))
            + u64::from(!same(g::vignette_aspect(r, w, h), o.z));
    }
    println!(
        "grading vignette: {} inputs x 3 parameters: {bad} differ from the original (the radius at roundness +0 for the {clamped} with roundness < 0)",
        inputs.len()
    );
    assert_eq!(bad, 0);
    assert!(clamped > 2_000_000, "too few negative roundness values: {clamped}");
    assert_eq!(not_nan, 0, "the original radius is not a NaN at some roundness < 0");
}

/// `vignette_radius` on every f32 bit pattern of the roundness, with feather 0, 0.5 and 1: the
/// original's radius on [0, 1] (`-0` included), the radius at `+0` below 0, the radius at 1 above
/// 1 and for every NaN; never a NaN. The original gives a NaN below 0 (asserted).
#[test]
fn radius_every_roundness() {
    for f in [0.0f32, 0.5, 1.0] {
        let (at0, at1) = (original_radius(0.0, f), original_radius(1.0, f));
        assert!(!at0.is_nan() && !at1.is_nan());
        let parts = par(1 << 32, |lo, hi| {
            let (mut bad, mut nan, mut orig_finite_below) = (0u64, 0u64, 0u64);
            for b in lo..hi {
                let r = f32::from_bits(b as u32);
                let got = g::vignette_radius(r, f);
                nan += u64::from(got.is_nan());
                let want = if r < 0.0 {
                    orig_finite_below += u64::from(!original_radius(r, f).is_nan());
                    at0
                } else if r <= 1.0 {
                    original_radius(r, f)
                } else {
                    at1
                };
                bad += u64::from(got.to_bits() != want.to_bits());
            }
            (bad, nan, orig_finite_below)
        });
        let (bad, nan, ofb) = parts.iter().fold((0, 0, 0), |a, p| (a.0 + p.0, a.1 + p.1, a.2 + p.2));
        println!("grading vignette_radius, feather {f}: every f32 roundness: {bad} differ from the chosen value, {nan} NaN; the original is finite at {ofb} roundness values below 0");
        assert_eq!(bad, 0);
        assert_eq!(nan, 0);
        assert_eq!(ofb, 0);
    }
}
