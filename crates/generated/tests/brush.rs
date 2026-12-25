//! The generated brush stroke width (src/brush.rs) against a CPU reading of the original
//! (tests/common/brush_reading.rs, from tests/brush_original.wgsl) and against the Lean model's
//! vectors. Written by hand.
//!
//! Prints the measurements of brush-manifest.json and asserts the bounds stated there.
//!
//! The calls of the reading through `black_box` keep a comparison at run time where the compiler
//! would otherwise prove both sides equal and remove it, or compute a part of both sides once.

use koukan_evident_rng::brush::{cv_stroke_lift, cv_stroke_width};
use std::hint::black_box;
use std::thread;

#[path = "common/brush_reading.rs"]
mod orig;

const THREADS: u64 = 4;

/// The original's reading of the width with `pow` as `w * w`.
fn read_square(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    orig::cv_stroke_width_with(t, speed, wide, half_len, orig::pow_square)
}

/// The largest distance, in ULP, of the generated width from the original's reading with `pow` as
/// Rust's `powf` (brush-manifest.json, width_measured_cpu): the measured maximum.
const MAX_POWF_ULP: u64 = 4;

/// The largest distance, in ULP, of Rust's `powf(w, 2)` from `w * w` for `w` in [0, 1] (same
/// claim): the measured maximum.
const MAX_SQUARE_ULP: u64 = 1;

fn ulps(a: f32, b: f32) -> u64 {
    let ord = |x: f32| {
        let b = x.to_bits();
        if b >> 31 == 1 { -i64::from(b & 0x7FFF_FFFF) - 1 } else { i64::from(b) }
    };
    ord(a).abs_diff(ord(b))
}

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

/// xorshift64* in [0, 1), only to spread the inputs.
struct Spread(u64);

impl Spread {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// The grid: t in [-1.5, 1.5] by 1/256, speed in [0, 1] by 1/16, and eight widths and seven half
/// lengths from 0 up (732,088 inputs).
fn grid() -> Vec<[f32; 4]> {
    let wides = [0.0, 0.01, 0.1, 0.5, 1.0, 2.0, 5.0, 20.0];
    let halves = [0.0, 1e-4, 0.01, 0.5, 1.0, 4.0, 30.0];
    let mut v = Vec::new();
    for i in 0..=768 {
        for s in 0..=16 {
            for &w in &wides {
                for &h in &halves {
                    v.push([(i as f32 - 384.0) / 256.0, s as f32 / 16.0, w, h]);
                }
            }
        }
    }
    v
}

/// 10^7 random inputs: t in [-1.5, 1.5), speed in [0, 1), wide in [0, 4), half_len in [0, 4).
fn random(seed: u64, n: usize) -> Vec<[f32; 4]> {
    let mut r = Spread(seed);
    (0..n).map(|_| [3.0 * r.unit() - 1.5, r.unit(), 4.0 * r.unit(), 4.0 * r.unit()]).collect()
}

#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("brush-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let x: Vec<f32> = f[2..f.len() - 1].iter().map(|s| f32::from_bits(u32::from_str_radix(s, 16).unwrap())).collect();
        let want = f32::from_bits(u32::from_str_radix(f[f.len() - 1], 16).unwrap());
        let got = match f[1] {
            "cv_stroke_lift" => cv_stroke_lift(x[0]),
            "cv_stroke_width" => cv_stroke_width(x[0], x[1], x[2], x[3]),
            other => panic!("unknown function {other}"),
        };
        assert!(same(got, want), "line {line}: got {:08x}", got.to_bits());
        n += 1;
    }
    assert_eq!(n, 2357);
    println!("brush model vectors: {n} equal");
}

/// The generated functions equal the reading of the original with `pow(w, 2.0)` read as `w * w`,
/// bit for bit: `cv_stroke_lift` on every f32 bit pattern, `cv_stroke_width` on the grid, on the
/// random inputs and on every f32 bit pattern of `t` with (speed, wide, half_len) = (0.5, 1, 2).
#[test]
fn width_rewrite_matches_reading() {
    let sq = |p: &[f32; 4]| black_box(read_square as fn(f32, f32, f32, f32) -> f32)(p[0], p[1], p[2], p[3]);
    let mut n = 0u64;
    for p in grid().iter().chain(random(0x9E37_79B9_7F4A_7C15, 10_000_000).iter()) {
        let g = cv_stroke_width(p[0], p[1], p[2], p[3]);
        assert!(same(g, sq(p)), "width at {p:?}: generated {g:?}, reading {:?}", sq(p));
        n += 1;
    }
    let bad: u64 = par(1 << 32, |lo, hi| {
        let mut bad = 0u64;
        for b in lo..hi {
            let x = f32::from_bits(b as u32);
            let lift = black_box(orig::cv_stroke_lift as fn(f32) -> f32);
            bad += u64::from(!same(cv_stroke_lift(x), lift(x)));
            let p = [x, 0.5, 1.0, 2.0];
            bad += u64::from(!same(cv_stroke_width(x, 0.5, 1.0, 2.0), sq(&p)));
        }
        bad
    })
    .into_iter()
    .sum();
    println!("brush rewrite: {n} grid and random widths and 2^32 lifts and widths over t: {bad} differ from the reading with pow as w * w");
    assert_eq!(bad, 0);
}

/// The generated width against the original's reading with `pow` as Rust's `powf`, and both against
/// the real-number formula; `powf(w, 2)` against `w * w` on every f32 `w` in [0, 1]. Both distances
/// are properties of this libm; they are asserted to be at most the measured maxima. With `pow` read
/// as `w * w` the generated width must be equal bit for bit on these inputs too.
#[test]
fn width_matches_original_reading() {
    let inputs: Vec<[f32; 4]> = grid().into_iter().chain(random(0x2545_F491_4F6C_DD1D, 10_000_000)).collect();
    let (mut differ, mut max_ulp, mut max_at, mut real_g, mut real_o) = (0u64, 0u64, [0f32; 4], 0f64, 0f64);
    for p in &inputs {
        let g = cv_stroke_width(p[0], p[1], p[2], p[3]);
        let sq = black_box(read_square as fn(f32, f32, f32, f32) -> f32)(p[0], p[1], p[2], p[3]);
        assert!(same(g, sq), "width at {p:?}: generated {g:?}, reading with pow as w * w {sq:?}");
        let o = orig::cv_stroke_width(p[0], p[1], p[2], p[3]);
        if !same(g, o) {
            differ += 1;
            if ulps(g, o) > max_ulp {
                (max_ulp, max_at) = (ulps(g, o), *p);
            }
        }
        let r = orig::cv_stroke_width_real(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]), f64::from(p[3]));
        real_g = real_g.max((f64::from(g) - r).abs() / r.abs());
        real_o = real_o.max((f64::from(o) - r).abs() / r.abs());
    }
    let pw: Vec<(u64, u64)> = par(u64::from(0x3F80_0000u32) + 1, |lo, hi| {
        let (mut d, mut m) = (0u64, 0u64);
        for b in lo..hi {
            let w = f32::from_bits(b as u32);
            let (a, s) = (orig::pow_powf(w, 2.0), orig::pow_square(w, 2.0));
            if a.to_bits() != s.to_bits() {
                d += 1;
                m = m.max(ulps(a, s));
            }
        }
        (d, m)
    });
    let (pd, pm) = pw.iter().fold((0, 0), |(d, m), &(a, b)| (d + a, m.max(b)));
    println!(
        "brush width: {} inputs, generated != original reading (powf) on {differ}, max {max_ulp} ULP (first at {max_at:?}); relative error against the real formula (in u = 2^-24): generated {:.4}, original reading {:.4}; powf(w, 2) != w * w on {pd} of the f32 w in [0, 1], max {pm} ULP",
        inputs.len(),
        real_g / f64::from(f32::EPSILON / 2.0),
        real_o / f64::from(f32::EPSILON / 2.0),
    );
    assert!(max_ulp <= MAX_POWF_ULP, "generated width beyond {MAX_POWF_ULP} ULP of the original reading");
    assert!(pm <= MAX_SQUARE_ULP, "powf(w, 2) beyond {MAX_SQUARE_ULP} ULP of w * w on [0, 1]");
}
