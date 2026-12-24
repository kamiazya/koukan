//! The generated stroke marks (src/marks.rs) against a CPU reading of the original
//! (tests/common/marks_reading.rs, from tests/marks_original.wgsl) and against the Lean model's
//! vectors. Written by hand.
//!
//! Every argument of every function is drawn at random, `ragged` included; the edge rows set
//! every other argument to an edge value. Prints the measurements of marks-manifest.json and
//! asserts the bounds stated there.

use koukan_evident_rng::marks::*;
use std::thread;

#[path = "common/brush_reading.rs"]
mod brush_orig;
#[path = "common/color_reading.rs"]
mod color_orig;
#[path = "common/marks_reading.rs"]
mod orig;

const THREADS: u64 = 4;

/// The largest distance in ULP of the composed `cv_stroke_paint` from the original's reading with
/// Rust's `powf` and `exp` on all inputs, and the largest absolute difference on the inputs in the
/// ranges of `PAINT` (marks-manifest.json, paint_composition_cpu): the measured maxima, rounded up.
const MAX_PAINT_ULP: u32 = 32768;
const MAX_PAINT_ABS: f64 = 1.2e-7;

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

/// SplitMix64 of `seed + i` in [0, 1), only to spread the inputs: input `i` is a function of `i`
/// alone, so that the threads draw their inputs without storing them.
fn unit(seed: u64, i: u64) -> f32 {
    let mut z = seed.wrapping_add(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The ranges of the random arguments of each function. Odd-numbered inputs draw every argument
/// from `[-64, 64)` instead.
const BEND: [(f32, f32); 4] = [(-4.0, 4.0), (-1.5, 1.5), (-4.0, 4.0), (0.0, 8.0)];
const SPLIT: [(f32, f32); 6] = [(-1.5, 1.5), (-8.0, 8.0), (0.0, 8.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)];
const OUTLINE: [(f32, f32); 8] = [(-8.0, 8.0), (-8.0, 8.0), (0.0, 4.0), (-1.0, 8.0), (0.0, 1.0), (0.0, 2.0), (-2.0, 2.0), (0.0, 1.0)];
const PAINT: [(f32, f32); 8] = [(-0.5, 1.5), (-1.5, 1.5), (-0.5, 1.5), (-8.0, 8.0), (-8.0, 8.0), (0.0, 8.0), (0.0, 1.0), (0.0, 1.0)];

const N_RANDOM: u64 = 10_000_000;

const EDGES: [f32; 7] = [0.0, -0.0, 1.0, -1.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN];

/// The inputs of one function of `K` arguments: `N_RANDOM` random ones, then every combination
/// of `EDGES` for every argument but `keep`, which is random in each of those rows.
struct Inputs<const K: usize> {
    ranges: [(f32, f32); K],
    keep: Option<usize>,
    seed: u64,
}

impl<const K: usize> Inputs<K> {
    fn free(&self) -> u32 {
        (K - usize::from(self.keep.is_some())) as u32
    }

    fn len(&self) -> u64 {
        N_RANDOM + (EDGES.len() as u64).pow(self.free())
    }

    fn get(&self, i: u64) -> [f32; K] {
        let mut a = [0f32; K];
        let u = |j: usize| unit(self.seed ^ (j as u64) << 56, i);
        if i < N_RANDOM {
            for (j, &(lo, hi)) in self.ranges.iter().enumerate() {
                let (lo, hi) = if i % 2 == 0 { (lo, hi) } else { (-64.0, 64.0) };
                a[j] = lo + (hi - lo) * u(j);
            }
        } else {
            let mut e = i - N_RANDOM;
            for j in 0..K {
                if Some(j) == self.keep {
                    a[j] = -2.0 + 4.0 * u(j);
                } else {
                    a[j] = EDGES[(e % EDGES.len() as u64) as usize];
                    e /= EDGES.len() as u64;
                }
            }
        }
        a
    }
}

/// `cv_stroke_paint` from the generated parts, with Rust's `powf` and `sin` for the two
/// built-ins the IR does not have.
fn paint_generated(p: &[f32; 8]) -> f32 {
    let [a, t, speed, v, u, wide, h2, h3] = *p;
    let along = cv_stroke_paint_along(t);
    let rise = along.powf(cv_stroke_paint_exponent(speed));
    let wave = cv_stroke_paint_phase(v, wide, h2).sin();
    cv_stroke_paint_compose(a, along, speed, u, wide, h3, rise, wave, cv_stroke_paint_start_heap(along), cv_stroke_paint_end_heap(along, speed))
}

fn hex(s: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(s, 16).unwrap())
}

#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("marks-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let x: Vec<f32> = f[2..f.len() - 1].iter().map(|s| hex(s)).collect();
        let want = hex(f[f.len() - 1]);
        let got = match f[1] {
            "cv_stroke_bend" => cv_stroke_bend(x[0], x[1], x[2], x[3]),
            "cv_stroke_split" => cv_stroke_split(x[0], x[1], x[2], x[3], x[4], x[5]),
            "cv_stroke_outline" => cv_stroke_outline(x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]),
            "cv_stroke_paint_along" => cv_stroke_paint_along(x[0]),
            "cv_stroke_paint_exponent" => cv_stroke_paint_exponent(x[0]),
            "cv_stroke_paint_start_heap" => cv_stroke_paint_start_heap(x[0]),
            "cv_stroke_paint_end_heap" => cv_stroke_paint_end_heap(x[0], x[1]),
            "cv_stroke_paint_phase" => cv_stroke_paint_phase(x[0], x[1], x[2]),
            "cv_stroke_paint_compose" => cv_stroke_paint_compose(x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7], x[8], x[9]),
            other => panic!("unknown function {other}"),
        };
        assert!(same(got, want), "line {line}: got {:08x}", got.to_bits());
        n += 1;
    }
    assert_eq!(n, 9 * 307);
    println!("marks model vectors: {n} equal");
}

/// `step(e, 0.5)` of the original against the generated comparison `e < 0.50000006`, on every
/// f32 bit pattern `e`.
#[test]
fn step_matches_wgsl_step() {
    let edge: f32 = 0.50000006;
    assert_eq!(edge.to_bits(), 0x3F00_0001);
    let bad: u64 = par(1 << 32, |lo, hi| {
        (lo..hi)
            .filter(|&b| {
                let e = f32::from_bits(b as u32);
                let generated = if e < edge { 1.0f32 } else { 0.0 };
                generated.to_bits() != orig::step(e, 0.5).to_bits()
            })
            .count() as u64
    })
    .into_iter()
    .sum();
    println!("marks step: 2^32 edges, {bad} differ from step(e, 0.5)");
    assert_eq!(bad, 0);
}

/// Counts the inputs where `generated` and `reading` differ, with the first such input.
fn count_differ<const K: usize>(x: &Inputs<K>, generated: impl Fn(&[f32; K]) -> f32 + Sync, reading: impl Fn(&[f32; K]) -> f32 + Sync) -> (u64, Option<[f32; K]>) {
    let parts = par(x.len(), |lo, hi| {
        let mut bad = 0u64;
        let mut first = None;
        for i in lo..hi {
            let p = x.get(i);
            if !same(generated(&p), reading(&p)) {
                bad += 1;
                first.get_or_insert(p);
            }
        }
        (bad, first)
    });
    parts.into_iter().fold((0, None), |(b, f), (b2, f2)| (b + b2, f.or(f2)))
}

/// `cv_stroke_bend`, `cv_stroke_split` and `cv_stroke_outline` equal the reading of the original
/// bit for bit (NaN: both NaN) on the random inputs and on the edge rows.
#[test]
fn marks_match_reading() {
    let mut fails = Vec::new();
    let mut check = |name: &str, n: u64, bad: u64, first: Option<String>| {
        println!("marks {name}: {n} inputs, {bad} differ from the reading of the original");
        if bad > 0 {
            fails.push(format!("{name} at {}", first.unwrap()));
        }
    };
    let x = Inputs { ranges: BEND, keep: None, seed: 0x9E37_79B9_7F4A_7C15 };
    let (b, f) = count_differ(&x, |p| cv_stroke_bend(p[0], p[1], p[2], p[3]), |p| orig::cv_stroke_bend(p[0], p[1], p[2], p[3]));
    check("cv_stroke_bend", x.len(), b, f.map(|p| format!("{p:?}")));
    let x = Inputs { ranges: SPLIT, keep: None, seed: 0xD1B5_4A32_D192_ED03 };
    let (b, f) = count_differ(&x, |p| cv_stroke_split(p[0], p[1], p[2], p[3], p[4], p[5]), |p| orig::cv_stroke_split(p[0], p[1], p[2], p[3], p[4], p[5]));
    check("cv_stroke_split", x.len(), b, f.map(|p| format!("{p:?}")));
    let x = Inputs { ranges: OUTLINE, keep: Some(6), seed: 0x8CB9_2BA7_2F3D_8DD7 };
    let (b, f) = count_differ(
        &x,
        |p| cv_stroke_outline(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]),
        |p| orig::cv_stroke_outline(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]),
    );
    check("cv_stroke_outline", x.len(), b, f.map(|p| format!("{p:?}")));
    assert!(fails.is_empty(), "generated marks differ from the reading: {fails:?}");
}

/// `soft` of `outline_soft_boundary` where the f32 precondition of `smoothstep(-soft, 0.0, sd)`,
/// `0 + soft > 0`, fails: +0 and -0.
const OUTLINE_SOFT_FAILS: [u32; 2] = [0x0000_0000, 0x8000_0000];

/// `soft > 0` that the random inputs (multiples of 2^-24) and the edge rows of `marks_match_reading`
/// do not reach: the smallest and largest subnormal, the smallest normal, 2^-26 and 2^-25.
const OUTLINE_SOFT_HOLDS: [u32; 5] = [0x0000_0001, 0x007F_FFFF, 0x0080_0000, 0x3280_0000, 0x3300_0000];

/// The f32 precondition of `smoothstep(-soft, 0.0, sd)` in `cv_stroke_outline`: its rounded edges
/// differ, `0 - (-soft) > 0`, as the generated code computes it, `0 + soft > 0`.
fn outline_edges_differ(soft: f32) -> bool {
    0.0 + soft > 0.0
}

/// The f32 precondition of the smoothstep of `cv_stroke_outline`, `0 + soft > 0` (its edges are
/// `-soft` and 0, and `0 - (-soft)` is written `0 + soft`), holds for every f32 `soft` in
/// [-1, 1] exactly when `soft > 0`. On `cv_stroke_outline(u, 0, 1, 2, soft, 0, 0, 0.3)`, where
/// `sd = |u| - 2`, at `soft` in `OUTLINE_SOFT_FAILS` and `OUTLINE_SOFT_HOLDS` and `u` around 2: the
/// generated function equals the reading bit for bit (NaN: both NaN), and is NaN exactly at
/// `sd = 0` with `soft = ±0`; with `soft > 0` it is 0 at `sd = 0`, and with `soft <= 2^-25` a hard
/// 1 below and 0 above.
#[test]
fn outline_soft_boundary() {
    let wrong: u64 = par(1 << 32, |lo, hi| {
        (lo..hi)
            .filter(|&b| {
                let w = f32::from_bits(b as u32);
                (-1.0..=1.0).contains(&w) && outline_edges_differ(w) != (w > 0.0)
            })
            .count() as u64
    })
    .into_iter()
    .sum();
    assert_eq!(wrong, 0, "0 + soft > 0 differs from soft > 0");
    let softs = OUTLINE_SOFT_FAILS.iter().chain(&OUTLINE_SOFT_HOLDS);
    let (mut n, mut nan) = (0u64, 0u64);
    for &w in softs {
        let soft = f32::from_bits(w);
        for u in [2.0f32, -2.0, 1.999, 2.001, f32::from_bits(0x3FFF_FFFF), f32::from_bits(0x4000_0001), 0.0, 3.0] {
            let g = cv_stroke_outline(u, 0.0, 1.0, 2.0, soft, 0.0, 0.0, 0.3);
            let o = orig::cv_stroke_outline(u, 0.0, 1.0, 2.0, soft, 0.0, 0.0, 0.3);
            assert!(same(g, o), "cv_stroke_outline at u = {u:?}, soft {w:08x}: generated {g:?}, reading {o:?}");
            let at_zero = u.abs() == 2.0;
            assert_eq!(g.is_nan(), at_zero && !outline_edges_differ(soft), "cv_stroke_outline at u = {u:?}, soft {w:08x} = {g:?}");
            if soft > 0.0 && at_zero {
                assert_eq!(g.to_bits(), 0, "cv_stroke_outline at u = {u:?}, soft {w:08x} = {g:?}");
            }
            if soft <= f32::from_bits(0x3300_0000) && !at_zero {
                let want = if u.abs() < 2.0 { 1.0f32 } else { 0.0 };
                assert_eq!(g.to_bits(), want.to_bits(), "cv_stroke_outline at u = {u:?}, soft {w:08x} = {g:?}");
            }
            n += 1;
            nan += u64::from(g.is_nan());
        }
    }
    println!("marks outline soft boundary: {n} inputs equal the reading, {nan} NaN (sd = 0 with soft = +0 or -0)");
    assert_eq!(n, 56);
    assert_eq!(nan, 4);
}

/// The composed `cv_stroke_paint` equals the reading of the original with the model's choices
/// (`pow(w, 2.0)` as `w * w`, `exp` as evidentc's program with the clamp at 87) bit for bit, and
/// is within `MAX_PAINT_ABS` of the reading with Rust's `powf` and `exp`; both against the same
/// formula over the real numbers (printed).
#[test]
fn paint_matches_reading() {
    let x = Inputs { ranges: PAINT, keep: None, seed: 0x2545_F491_4F6C_DD1D };
    let model = |p: &[f32; 8]| orig::cv_stroke_paint_with(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], &orig::MODEL);
    let (bad, first) = count_differ(&x, paint_generated, model);
    println!("marks cv_stroke_paint: {} inputs, {bad} differ from the reading with the model's pow(w, 2.0) and exp", x.len());
    assert!(bad == 0, "composed paint differs from the model's reading, first at {first:?}");

    // Per input: differ, NaN in one only, the largest ULP distance (u32::MAX for a pair that
    // differs in sign or is not finite) over all inputs, the largest absolute difference on the
    // inputs in the ranges of PAINT, and the largest absolute error of each against the real
    // formula there.
    let parts = par(x.len(), |lo, hi| {
        let (mut differ, mut nan_one, mut max_ulp, mut max_abs, mut real_g, mut real_o) = (0u64, 0u64, 0u32, 0f64, 0f64, 0f64);
        for i in lo..hi {
            let p = x.get(i);
            let g = paint_generated(&p);
            let o = orig::cv_stroke_paint(p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]);
            let in_range = i < N_RANDOM && i % 2 == 0;
            if !same(g, o) {
                differ += 1;
                if g.is_nan() != o.is_nan() {
                    nan_one += 1;
                }
                max_ulp = max_ulp.max(if g.is_finite() && o.is_finite() && g.is_sign_negative() == o.is_sign_negative() {
                    g.to_bits().abs_diff(o.to_bits())
                } else {
                    u32::MAX
                });
                if in_range {
                    max_abs = max_abs.max((f64::from(g) - f64::from(o)).abs());
                }
            }
            if in_range {
                let d = |v: f32| f64::from(v);
                let r = orig::cv_stroke_paint_real(d(p[0]), d(p[1]), d(p[2]), d(p[3]), p[4], d(p[5]), d(p[6]), p[7]);
                real_g = real_g.max((d(g) - r).abs());
                real_o = real_o.max((d(o) - r).abs());
            }
        }
        (differ, nan_one, max_ulp, max_abs, real_g, real_o)
    });
    let (differ, nan_one, max_ulp, max_abs, real_g, real_o) = parts
        .into_iter()
        .fold((0, 0, 0u32, 0f64, 0f64, 0f64), |a, b| (a.0 + b.0, a.1 + b.1, a.2.max(b.2), a.3.max(b.3), a.4.max(b.4), a.5.max(b.5)));
    println!(
        "marks cv_stroke_paint: {} inputs, composed != original reading (powf, exp) on {differ}, {nan_one} of them NaN in one only, max {max_ulp} ULP; on the {} inputs in the ranges of the test: max abs {max_abs:.3e}, largest absolute error against the real formula: composed {real_g:.3e}, original reading {real_o:.3e}",
        x.len(),
        N_RANDOM / 2
    );
    assert_eq!(nan_one, 0, "composed paint is NaN where the original reading is not, or the reverse");
    assert!(max_ulp <= MAX_PAINT_ULP, "composed paint beyond {MAX_PAINT_ULP} ULP of the original reading");
    assert!(max_abs <= MAX_PAINT_ABS, "composed paint beyond {MAX_PAINT_ABS} of the original reading in the ranges of the test");
}
