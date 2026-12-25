//! The generated pigment mixing (src/pigment.rs) against a CPU reading of the original
//! (tests/common/pigment_reading.rs, from tests/pigment_original.wgsl), against the Lean model's
//! vectors, and against the same formulas over the real numbers. Written by hand.
//!
//! The original's callers are not part of the library; the tests choose their own ranges: for
//! `pg_km` colour channels in [0, 4] (values above 1 are lit colours; the upper bound 4 is a choice
//! of these tests) and `t` in [0, 1]; for `pg_ks` every f32; for `pg_body` `k` in [0, 10] and `s`
//! from 1e-5 to 10, with the bit patterns next to the floor 1e-4. NaN, ±0 and ±inf are a separate
//! edge set. Prints the measurements of pigment-manifest.json and asserts the claims stated there.
//!
//! The calls of the reading through `black_box` keep a comparison at run time where the compiler
//! would otherwise prove both sides equal and remove it, or compute a part of both sides once.

use koukan_evident_rng::pigment::{pg_body, pg_body_stable, pg_km_b, pg_km_g, pg_km_r, pg_km_stable_b, pg_km_stable_g, pg_km_stable_r, pg_ks};
use std::hint::black_box;
use std::thread;

#[path = "common/brush_reading.rs"]
mod brush_orig;
#[path = "common/pigment_reading.rs"]
mod orig;

const THREADS: u64 = 4;
const EDGES: [f32; 5] = [f32::NAN, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY];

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

fn km(x: &[f32; 7]) -> [f32; 3] {
    let [ar, ag, ab, br, bg, bb, t] = *x;
    [pg_km_r(ar, ag, ab, br, bg, bb, t), pg_km_g(ar, ag, ab, br, bg, bb, t), pg_km_b(ar, ag, ab, br, bg, bb, t)]
}

fn km_reading(x: &[f32; 7]) -> [f32; 3] {
    orig::pg_km([x[0], x[1], x[2]], [x[3], x[4], x[5]], x[6])
}

/// The `pg_km` grid: every channel in {0, 1/8, 1/4, 1/2, 3/4, 1, 3/2, 2, 4} and `t` in
/// {0, 1/4, 1/2, 3/4, 1} (9^6 · 5 = 2,657,205 inputs).
const KM_GRID: u64 = 2_657_205;
const KM_RANDOM: u64 = 10_000_000;
const KM_VALUES: [f32; 9] = [0.0, 0.125, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0];

/// Input `i` of the in-range `pg_km` set: the grid, then 10^7 random inputs with every channel
/// uniform in [0, 4) and `t` in [0, 1).
fn km_input(i: u64) -> [f32; 7] {
    if i < KM_GRID {
        let mut x = [0f32; 7];
        let mut r = i;
        for c in x.iter_mut().take(6) {
            *c = KM_VALUES[(r % 9) as usize];
            r /= 9;
        }
        x[6] = r as f32 / 4.0;
        x
    } else {
        let mut s = Spread(0x9E37_79B9_7F4A_7C15 ^ i.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let mut x = [0f32; 7];
        for c in x.iter_mut().take(6) {
            *c = 4.0 * s.unit();
        }
        x[6] = s.unit();
        x
    }
}

/// The `pg_km` edge set: every input with each argument in {NaN, +0, -0, +inf, -inf, 1/2} (6^7 =
/// 279,936), and 4096 random in-range inputs with one argument replaced by each of NaN, +0, -0,
/// +inf, -inf (143,360).
fn km_edges() -> Vec<[f32; 7]> {
    let vals = [f32::NAN, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, 0.5];
    let mut v = Vec::new();
    for i in 0..6u64.pow(7) {
        let mut x = [0f32; 7];
        let mut r = i;
        for c in &mut x {
            *c = vals[(r % 6) as usize];
            r /= 6;
        }
        v.push(x);
    }
    for b in 0..4096 {
        let base = km_input(KM_GRID + b);
        for slot in 0..7 {
            for e in EDGES {
                let mut x = base;
                x[slot] = e;
                v.push(x);
            }
        }
    }
    v
}

/// The `pg_body` inputs in range: `k` in {0, 1/128, ..., 10} (1281) x `s` in {0, 1e-5}, the 2049 bit
/// patterns from 1e-4 - 1024 ULP to 1e-4 + 1024 ULP, and {1/64, ..., 10} (640) (1281 · 2691 =
/// 3,447,171); then 10^7 random inputs with `k` uniform in [0, 10) and `s = 10^(6 u - 5)`, from 1e-5
/// to 10.
fn body_inputs() -> Vec<[f32; 2]> {
    let e4 = 1e-4f32.to_bits();
    let mut ss = vec![0.0, 1e-5];
    ss.extend((e4 - 1024..=e4 + 1024).map(f32::from_bits));
    ss.extend((1..=640).map(|j| j as f32 / 64.0));
    let mut v = Vec::new();
    for i in 0..=1280 {
        for &s in &ss {
            v.push([i as f32 / 128.0, s]);
        }
    }
    let mut r = Spread(0x5EED_B0D1);
    for _ in 0..10_000_000 {
        let k = 10.0 * r.unit();
        v.push([k, 10f32.powf(6.0 * r.unit() - 5.0)]);
    }
    v
}

/// The `pg_body` edge set: every pair of {NaN, +0, -0, +inf, -inf, 1, 1e-4} (49), and 4096 random
/// in-range inputs with one argument replaced by each of NaN, +0, -0, +inf, -inf (40,960).
fn body_edges() -> Vec<[f32; 2]> {
    let vals = [f32::NAN, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, 1.0, 1e-4];
    let mut v: Vec<[f32; 2]> = vals.iter().flat_map(|&k| vals.iter().map(move |&s| [k, s])).collect();
    let mut r = Spread(0xED6E);
    for _ in 0..4096 {
        let base = [10.0 * r.unit(), 10f32.powf(6.0 * r.unit() - 5.0)];
        for slot in 0..2 {
            for e in EDGES {
                let mut x = base;
                x[slot] = e;
                v.push(x);
            }
        }
    }
    v
}

#[test]
fn model_vectors_equal_generated() {
    let (mut n, mut n_stable) = (0, 0);
    for line in include_str!("pigment-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let x: Vec<f32> = f[2..f.len() - 1].iter().map(|s| f32::from_bits(u32::from_str_radix(s, 16).unwrap())).collect();
        let want = f32::from_bits(u32::from_str_radix(f[f.len() - 1], 16).unwrap());
        let got = match (f[1], x.len()) {
            ("pg_ks", 1) => pg_ks(x[0]),
            ("pg_body", 2) => pg_body(x[0], x[1]),
            ("pg_km_r", 7) => pg_km_r(x[0], x[1], x[2], x[3], x[4], x[5], x[6]),
            ("pg_km_g", 7) => pg_km_g(x[0], x[1], x[2], x[3], x[4], x[5], x[6]),
            ("pg_km_b", 7) => pg_km_b(x[0], x[1], x[2], x[3], x[4], x[5], x[6]),
            ("pg_body_stable", 2) => pg_body_stable(x[0], x[1]),
            ("pg_km_stable_r", 7) => pg_km_stable_r(x[0], x[1], x[2], x[3], x[4], x[5], x[6]),
            ("pg_km_stable_g", 7) => pg_km_stable_g(x[0], x[1], x[2], x[3], x[4], x[5], x[6]),
            ("pg_km_stable_b", 7) => pg_km_stable_b(x[0], x[1], x[2], x[3], x[4], x[5], x[6]),
            _ => panic!("unknown function in {line}"),
        };
        assert!(same(got, want), "line {line}: got {:08x}", got.to_bits());
        if f[1].contains("_stable") {
            n_stable += 1;
        } else {
            n += 1;
        }
    }
    assert_eq!(n, 2354);
    assert_eq!(n_stable, 2339);
    println!("pigment model vectors: {n} equal; stable functions: {n_stable} equal");
}

/// Candidate C of the stable reflectance with its guard, written by hand from the formula
/// (`refl_c_stable`): `sqrt(q)` (a NaN) for `q < 0`, otherwise
/// `1 / ((1 + q) + sqrt(q (q + 2)))`, in the order written, one rounding per operation.
fn refl_c_stable(q: f32) -> f32 {
    if q < 0.0 {
        q.sqrt()
    } else {
        1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
    }
}

/// `pg_body_stable(q, 1)` equals the hand-written candidate C bit for bit on every f32 bit
/// pattern `q` (`q / max(1, 1e-4)` is `q`; NaN: both NaN); `pg_body_stable(k, s)` equals it at
/// `k / max(s, 1e-4)` on the in-range and edge inputs of `pg_body`; and `pg_km_stable_r`, `_g`,
/// `_b` equal `refl_c_stable(k) * w`, with `k` and `w` from the CPU reading of the original, on the
/// in-range and edge inputs of `pg_km`.
#[test]
fn stable_matches_candidate_c() {
    let parts = par(1 << 32, |lo, hi| {
        let mut bad = 0u64;
        for b in lo..hi {
            let q = f32::from_bits(b as u32);
            if !same(pg_body_stable(q, 1.0), black_box(refl_c_stable as fn(f32) -> f32)(q)) {
                bad += 1;
            }
        }
        bad
    });
    let bad: u64 = parts.iter().sum();
    let ratio = |k: f32, s: f32| k / brush_orig::max(s, 1e-4);
    let mut body = body_inputs();
    body.extend(body_edges());
    let bbad = body
        .iter()
        .filter(|p| {
            let q = black_box(ratio as fn(f32, f32) -> f32)(p[0], p[1]);
            !same(pg_body_stable(p[0], p[1]), black_box(refl_c_stable as fn(f32) -> f32)(q))
        })
        .count();
    let edges = km_edges();
    let n = KM_GRID + KM_RANDOM;
    let kparts = par(n + edges.len() as u64, |lo, hi| {
        let mut bad = 0u64;
        for i in lo..hi {
            let x = if i < n { km_input(i) } else { edges[(i - n) as usize] };
            let [ar, ag, ab, br, bg, bb, t] = x;
            let g = [pg_km_stable_r(ar, ag, ab, br, bg, bb, t), pg_km_stable_g(ar, ag, ab, br, bg, bb, t), pg_km_stable_b(ar, ag, ab, br, bg, bb, t)];
            let (k, w) = black_box(orig::km_ratio as fn([f32; 3], [f32; 3], f32) -> ([f32; 3], f32))([ar, ag, ab], [br, bg, bb], t);
            for j in 0..3 {
                bad += u64::from(!same(g[j], refl_c_stable(k[j]) * w));
            }
        }
        bad
    });
    let kbad: u64 = kparts.iter().sum();
    println!(
        "pigment stable: 2^32 bit patterns of q, {bad} differ from candidate C; pg_body inputs {}, {bbad} differ; pg_km inputs {}, {kbad} channels differ",
        body.len(),
        n + edges.len() as u64
    );
    assert_eq!(bad, 0);
    assert_eq!(bbad, 0);
    assert_eq!(kbad, 0);
}

/// The guard: `pg_body_stable(q, 1)` is `+0` at `q = +inf`, `1` at `+0` and `-0`, and NaN at a NaN
/// and at every negative value tried; `pg_km_stable_r` is NaN where its mixed ratio is negative
/// (`t = 2`, outside [0, 1]). Negative control of the guard: candidate C without it is not NaN at
/// `q = -2` and `q = -3`.
#[test]
fn stable_guard() {
    assert_eq!(pg_body_stable(f32::INFINITY, 1.0).to_bits(), 0);
    assert_eq!(pg_body_stable(0.0, 1.0).to_bits(), 1f32.to_bits());
    assert_eq!(pg_body_stable(-0.0, 1.0).to_bits(), 1f32.to_bits());
    assert!(pg_body_stable(f32::NAN, 1.0).is_nan());
    assert!(pg_body_stable(f32::from_bits(0x7f80_0001), 1.0).is_nan());
    let negatives = [-f32::from_bits(1), -f32::MIN_POSITIVE, -1e-7, -0.25, -1.0, -2.0, -3.0, -1e20, f32::MIN, f32::NEG_INFINITY];
    for q in negatives {
        assert!(pg_body_stable(q, 1.0).is_nan(), "q = {q:e}");
    }
    // a = (1/4, ...), b = (1/2, ...), t = 2: k = 2 ks(1/2) - ks(1/4) = 1/2 - 9/8 < 0.
    let (k, _) = orig::km_ratio([0.25; 3], [0.5; 3], 2.0);
    assert!(k[0] < 0.0);
    assert!(pg_km_stable_r(0.25, 0.25, 0.25, 0.5, 0.5, 0.5, 2.0).is_nan());
    let unguarded = |q: f32| 1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt());
    assert_eq!(unguarded(-2.0), -1.0);
    assert!(!unguarded(-3.0).is_nan());
}

/// The input where `pg_body` is negative: `pg_body` (and the CPU reading of the original) give
/// `-0.0078125`; `pg_body_stable` gives exactly `0x36b36d2e`, as `stable_counterexample` in the Lean
/// model proves. That this is the correctly rounded value of the real `R(q)` at that `q` was
/// computed with exact arithmetic outside this repository; it is not proven here.
#[test]
fn stable_counterexample() {
    let (k, s) = (9.350_367_546_081_543_f32, 2.733_606_015_681_289e-5_f32);
    assert_eq!(k.to_bits(), 0x4115_9b1b);
    assert_eq!(s.to_bits(), 0x37e5_4fbe);
    assert_eq!(pg_body(k, s), -0.007_812_5);
    assert_eq!(orig::pg_body([k; 3], [s; 3]), [-0.007_812_5; 3]);
    let y = pg_body_stable(k, s);
    println!("pigment stable counterexample: pg_body {:e}, pg_body_stable {y:e} ({:08x})", pg_body(k, s), y.to_bits());
    assert_eq!(y.to_bits(), 0x36b3_6d2e, "{y:e}");
}

/// The order of an f32 (`f32::total_cmp` order as an integer), for distances in ULP.
fn ord(x: f32) -> i64 {
    let b = i64::from(x.to_bits());
    if b & 0x8000_0000 != 0 { -(b & 0x7fff_ffff) } else { b }
}

/// On every 64th f32 `q` from 0 to 2^17 (18,874,369 values): `pg_body_stable(q, 1)` is positive,
/// at most 1, never increasing in `q`, and at most 4 ULP from the real `R(q)` rounded to f32 (`R`
/// evaluated in f64 as `1 / ((1 + q) + sqrt(q (q + 2)))`, which has no cancellation; an
/// approximation of the oracle, not the exact one). Prints the same counts for `pg_body(q, 1)`. A
/// test on these values, not a proof.
#[test]
fn stable_error_on_a_grid() {
    let top = 0x4800_0000_u32;
    let real = |q: f32| {
        let q = f64::from(q);
        1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
    };
    let (mut ulp, mut bad, mut up) = (0i64, 0u64, 0u64);
    let (mut a_ulp, mut a_neg, mut a_up) = (0i64, 0u64, 0u64);
    let (mut prev, mut a_prev) = (f32::INFINITY, f32::INFINITY);
    for b in (0..=top).step_by(64) {
        let q = f32::from_bits(b);
        let r = real(q) as f32;
        let (y, a) = (pg_body_stable(q, 1.0), pg_body(q, 1.0));
        ulp = ulp.max((ord(y) - ord(r)).abs());
        a_ulp = a_ulp.max((ord(a) - ord(r)).abs());
        bad += u64::from(!(y > 0.0 && y <= 1.0));
        a_neg += u64::from(a < 0.0);
        up += u64::from(y > prev);
        a_up += u64::from(a > a_prev);
        (prev, a_prev) = (y, a);
    }
    println!("pigment stable grid: pg_body_stable max {ulp} ULP, {bad} outside (0, 1], {up} increases; pg_body max {a_ulp} ULP, {a_neg} negative, {a_up} increases");
    assert!(ulp <= 4);
    assert_eq!(bad, 0);
    assert_eq!(up, 0);
}

/// `pg_ks` equals the reading of the original bit for bit on every f32 bit pattern (NaN: both NaN).
/// Prints the largest relative error against the formula over the real numbers on the f32 in
/// [0.005, 0.995].
#[test]
fn ks_every_bit_pattern() {
    let parts = par(1 << 32, |lo, hi| {
        let (mut bad, mut rel) = (0u64, 0f64);
        for b in lo..hi {
            let x = f32::from_bits(b as u32);
            let g = pg_ks(x);
            if !same(g, black_box(orig::pg_ks as fn([f32; 3]) -> [f32; 3])([x; 3])[0]) {
                bad += 1;
            }
            if (0.005..=0.995).contains(&x) {
                let r = orig::ks_real(f64::from(x));
                rel = rel.max((f64::from(g) - r).abs() / r);
            }
        }
        (bad, rel)
    });
    let bad: u64 = parts.iter().map(|p| p.0).sum();
    let rel = parts.iter().map(|p| p.1).fold(0.0, f64::max);
    println!("pigment ks: 2^32 bit patterns, {bad} differ from the reading; on [0.005, 0.995] the largest relative error against the real formula is {:.4}u", rel * 2f64.powi(24));
    assert_eq!(bad, 0);
}

/// Per output channel: inputs, results that differ from the reading, NaN results, the largest
/// absolute error against the formula over the real numbers.
fn km_compare(inputs: impl Fn(u64) -> [f32; 7] + Sync, n: u64, real: bool) -> ([u64; 3], [u64; 3], [f64; 3]) {
    let parts = par(n, |lo, hi| {
        let (mut bad, mut nan, mut err) = ([0u64; 3], [0u64; 3], [0f64; 3]);
        for i in lo..hi {
            let x = inputs(i);
            let g = km(&x);
            let o = km_reading(&x);
            let r = if real {
                orig::pg_km_real([0, 1, 2].map(|j| f64::from(x[j])), [3, 4, 5].map(|j| f64::from(x[j])), f64::from(x[6]))
            } else {
                [0.0; 3]
            };
            for j in 0..3 {
                if !same(g[j], o[j]) {
                    if bad[j] < 3 {
                        println!("  pg_km differs at {x:?}: channel {j}: generated {:?}, reading {:?}", g[j], o[j]);
                    }
                    bad[j] += 1;
                }
                nan[j] += u64::from(g[j].is_nan());
                if real {
                    err[j] = err[j].max((f64::from(g[j]) - r[j]).abs());
                }
            }
        }
        (bad, nan, err)
    });
    parts.into_iter().fold(([0; 3], [0; 3], [0.0; 3]), |a, b| {
        ([0, 1, 2].map(|j| a.0[j] + b.0[j]), [0, 1, 2].map(|j| a.1[j] + b.1[j]), [0, 1, 2].map(|j| a.2[j].max(b.2[j])))
    })
}

/// `pg_km_r`, `_g`, `_b` equal the reading of the original bit for bit on the grid and the random
/// inputs (never NaN there) and on the edge set (NaN: both NaN). Prints the largest absolute error
/// against the formula over the real numbers on the in-range inputs.
#[test]
fn km_matches_reading() {
    let (bad, nan, err) = km_compare(km_input, KM_GRID + KM_RANDOM, true);
    let edges = km_edges();
    let (ebad, enan, _) = km_compare(|i| edges[i as usize], edges.len() as u64, false);
    println!(
        "pigment km: {} in-range inputs (channels in [0, 4], t in [0, 1]): {:?} differ from the reading (r, g, b), {:?} NaN; largest absolute error against the real formula {:.3e}, {:.3e}, {:.3e}",
        KM_GRID + KM_RANDOM,
        bad,
        nan,
        err[0],
        err[1],
        err[2]
    );
    println!("pigment km edges: {} inputs with NaN, +-0, +-inf: {ebad:?} differ from the reading, {enan:?} NaN", edges.len());
    assert_eq!(bad, [0; 3]);
    assert_eq!(nan, [0; 3]);
    assert_eq!(ebad, [0; 3]);
}

/// `pg_body` equals the reading of the original bit for bit on the in-range inputs (never NaN
/// there) and on the edge set (NaN: both NaN). Prints the largest absolute error against the formula
/// over the real numbers on the in-range inputs.
#[test]
fn body_matches_reading() {
    let check = |x: &[[f32; 2]], real: bool| {
        let n = x.len() as u64;
        let parts = par(n, |lo, hi| {
            let (mut bad, mut nan, mut err) = (0u64, 0u64, 0f64);
            for p in &x[lo as usize..hi as usize] {
                let g = pg_body(p[0], p[1]);
                let o = orig::pg_body([p[0]; 3], [p[1]; 3])[0];
                if !same(g, o) {
                    if bad < 3 {
                        println!("  pg_body differs at {p:?}: generated {g:?}, reading {o:?}");
                    }
                    bad += 1;
                }
                nan += u64::from(g.is_nan());
                if real {
                    err = err.max((f64::from(g) - orig::body_real(f64::from(p[0]), f64::from(p[1]))).abs());
                }
            }
            (bad, nan, err)
        });
        parts.into_iter().fold((0, 0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1, f64::max(a.2, b.2)))
    };
    let inputs = body_inputs();
    let (bad, nan, err) = check(&inputs, true);
    let edges = body_edges();
    let (ebad, enan, _) = check(&edges, false);
    println!(
        "pigment body: {} in-range inputs (k in [0, 10], s from 1e-5 to 10): {bad} differ from the reading, {nan} NaN; largest absolute error against the real formula {err:.3e}",
        inputs.len()
    );
    println!("pigment body edges: {} inputs with NaN, +-0, +-inf: {ebad} differ from the reading, {enan} NaN", edges.len());
    assert_eq!(bad, 0);
    assert_eq!(nan, 0);
    assert_eq!(ebad, 0);
}

/// The error of `1 + k - sqrt(k k + 2 k)` in f32 (the generated `pg_body(k, 1)`, whose `q` is `k`
/// exactly) against the same formula over the real numbers (`orig::refl_real`, without the
/// cancellation), on every f32 `k` in [0, 1e5], by range of `k`. A measurement, not asserted: the
/// relative error grows with `k`, where `1 + k` and the square root cancel.
#[test]
fn refl_error_by_range() {
    const EDGES_K: [f64; 7] = [0.0, 1.0 / 1048576.0, 1.0 / 64.0, 1.0, 16.0, 99.0, 1e5];
    let top = 1e5f32.to_bits();
    let parts = par(u64::from(top) + 1, |lo, hi| {
        let mut m = [(0f64, 0f64); 6];
        for b in lo..hi {
            let k = f32::from_bits(b as u32);
            let g = f64::from(pg_body(k, 1.0));
            let r = orig::refl_real(f64::from(k));
            let j = EDGES_K.windows(2).position(|w| f64::from(k) < w[1]).unwrap_or(5);
            let e = (g - r).abs();
            m[j] = (m[j].0.max(e), m[j].1.max(e / r));
        }
        m
    });
    let m = parts.into_iter().reduce(|a, b| [0, 1, 2, 3, 4, 5].map(|j| (a[j].0.max(b[j].0), a[j].1.max(b[j].1)))).unwrap();
    let names = ["[0, 2^-20)", "[2^-20, 1/64)", "[1/64, 1)", "[1, 16)", "[16, 99)", "[99, 1e5]"];
    for (j, name) in names.iter().enumerate() {
        println!("pigment refl k in {name}: largest absolute error {:.3e}, largest relative error {:.4e} ({:.1}u)", m[j].0, m[j].1, m[j].1 * 2f64.powi(24));
    }
}
