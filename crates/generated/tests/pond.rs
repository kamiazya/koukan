//! The generated pond reflection (src/pond.rs) against a CPU reading of the original
//! (tests/common/pond_reading.rs, from tests/pond_original.wgsl), against the Lean model's vectors,
//! and against the same formula over the real numbers. Written by hand.
//!
//! The original reads `pond.x`, `pond.y` from a parameter struct whose values are not part of the
//! library, and the night weight from a uniform; the tests choose their own ranges (`RANGES`).
//! Prints the measurements of pond-manifest.json and asserts the claims stated there.

use koukan_evident_rng::color::oklab_cbrt;
use koukan_evident_rng::pond::{envelope_pond_b, envelope_pond_g, envelope_pond_r};
use std::thread;

#[path = "common/brush_reading.rs"]
mod brush_orig;
#[path = "common/color_reading.rs"]
mod orig;
#[path = "common/pond_reading.rs"]
mod pond_orig;

const THREADS: u64 = 4;

/// The test ranges: colour components in [-0.25, 1.25], positions `p` in [0, 4096), `pond.x` (the
/// weight of the reflection) in [0, 1], `pond.y` (the size of the clouds) in [0.5, 64], `night` in
/// [0, 1].
const RANGES: &str = "c in [-0.25, 1.25]^3, p in [0, 4096)^2, pond.x in [0, 1], pond.y in [0.5, 64], night in [0, 1]";

fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

fn generated(x: &[f32; 8]) -> [f32; 3] {
    let [r, g, b, px, py, wx, wy, n] = *x;
    [
        envelope_pond_r(r, g, b, px, py, wx, wy, n),
        envelope_pond_g(r, g, b, px, py, wx, wy, n),
        envelope_pond_b(r, g, b, px, py, wx, wy, n),
    ]
}

fn split(x: &[f32; 8]) -> ([f32; 3], [f32; 2], [f32; 2], f32) {
    ([x[0], x[1], x[2]], [x[3], x[4]], [x[5], x[6]], x[7])
}

/// The distance of two `f32` in ULP (`-0` and `+0` one apart).
fn ulps(a: f32, b: f32) -> u64 {
    let ord = |x: f32| {
        let b = x.to_bits();
        if b >> 31 == 1 { -i64::from(b & 0x7FFF_FFFF) - 1 } else { i64::from(b) }
    };
    ord(a).abs_diff(ord(b))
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

/// Input `i` of the random set: every argument uniform in its range of `RANGES`.
fn random(seed: u64) -> [f32; 8] {
    let mut r = Spread(seed);
    [
        1.5 * r.unit() - 0.25,
        1.5 * r.unit() - 0.25,
        1.5 * r.unit() - 0.25,
        4096.0 * r.unit(),
        4096.0 * r.unit(),
        r.unit(),
        0.5 + 63.5 * r.unit(),
        r.unit(),
    ]
}

/// Input `i` of the grid: colours on `k / 15` (16^3), and for each colour 16 combinations of
/// p in {(0, 0), (517.25, 1033.5)}, pond.x in {0.5, 1}, pond.y in {1, 24}, night in {0, 1}
/// (65,536 inputs).
fn grid(i: u64) -> [f32; 8] {
    let c = |k: u64| (k & 15) as f32 / 15.0;
    let b = |k: u32| (i >> (12 + k)) & 1 == 1;
    let (px, py) = if b(0) { (517.25, 1033.5) } else { (0.0, 0.0) };
    [
        c(i >> 8),
        c(i >> 4),
        c(i),
        px,
        py,
        if b(1) { 1.0 } else { 0.5 },
        if b(2) { 24.0 } else { 1.0 },
        if b(3) { 1.0 } else { 0.0 },
    ]
}

const GRID: u64 = 1 << 16;
const RANDOM: u64 = 10_000_000;

fn input(i: u64) -> [f32; 8] {
    if i < GRID { grid(i) } else { random(0x9E37_79B9_7F4A_7C15 ^ i.wrapping_mul(0xD1B5_4A32_D192_ED03)) }
}

#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("pond-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let x: Vec<f32> = f[2..f.len() - 1].iter().map(|s| f32::from_bits(u32::from_str_radix(s, 16).unwrap())).collect();
        let want = f32::from_bits(u32::from_str_radix(f[f.len() - 1], 16).unwrap());
        let a: [f32; 8] = x.try_into().unwrap();
        let g = generated(&a);
        let got = match f[1] {
            "envelope_pond_r" => g[0],
            "envelope_pond_g" => g[1],
            "envelope_pond_b" => g[2],
            other => panic!("unknown function {other}"),
        };
        assert!(same(got, want), "line {line}: got {:08x}", got.to_bits());
        n += 1;
    }
    assert_eq!(n, POND_VECTORS);
    println!("pond model vectors: {n} equal");
}

const POND_VECTORS: usize = 1608;

/// `pond.y` around the floor (koukan #33), with the bit patterns of Lean's `pondEdges` and two
/// more NaNs: `+0`, `-0`, subnormals, `1e-38`, the smallest normal and the `f32` below `0.001`
/// (floored), then values that are kept.
const FLOORED: [u32; 10] =
    [0x0000_0000, 0x8000_0000, 0x0000_0001, 0x006C_E3EE, 0x0080_0000, 0x3A83_126E, 0x7FC0_0000, 0xFFC0_0000, 0x7F80_0001, 0xFFFF_FFFF];
const KEPT: [u32; 6] = [0x3A83_126F, 0x3A83_1270, 0x3F00_0000, 0x4280_0000, 0x806C_E3EE, 0xBF00_0000];

/// The floor of `pond.y`: at every `pond.y` of `FLOORED` the three components equal those at
/// `0.001` bit for bit and are not NaN, while the reading of the original gives a NaN at `±0`;
/// at every `pond.y` of `KEPT` (0.001, the `f32` after it, 0.5, 64, -1e-38, -0.5) they equal the
/// reading with the generated cube root bit for bit (NaN: both NaN). Colours on
/// {-0.25, 0, 1/2, 1, 1.25}^3, p in {(0, 0), (517.25, 1033.5), (4095, 4095)}, pond.x and night
/// in {0, 1}.
#[test]
fn floor_boundary() {
    let cs = [-0.25f32, 0.0, 0.5, 1.0, 1.25];
    let ps = [[0.0f32, 0.0], [517.25, 1033.5], [4095.0, 4095.0]];
    let floor = f32::from_bits(0x3A83_126F);
    assert_eq!(floor, 0.001);
    let (mut n, mut kept_nan) = (0u64, 0u64);
    for &r in &cs {
        for &g in &cs {
            for &b in &cs {
                for p in ps {
                    for wx in [0.0f32, 1.0] {
                        for night in [0.0f32, 1.0] {
                            let at = |wy: f32| generated(&[r, g, b, p[0], p[1], wx, wy, night]);
                            let base = at(floor);
                            assert!(base.iter().all(|x| !x.is_nan()), "NaN at pond.y = 0.001: {r} {g} {b} {p:?} {wx} {night}");
                            for &w in &FLOORED {
                                let wy = f32::from_bits(w);
                                let got = at(wy);
                                for j in 0..3 {
                                    assert_eq!(got[j].to_bits(), base[j].to_bits(), "pond.y {w:08x}, component {j}, {r} {g} {b} {p:?} {wx} {night}");
                                }
                                n += 1;
                            }
                            for wy in [0.0f32, -0.0] {
                                let o = pond_orig::envelope_pond_with([r, g, b], p, [wx, wy], night, oklab_cbrt);
                                assert!(o.iter().all(|x| x.is_nan()), "the original is not NaN at pond.y = {wy}");
                            }
                            for &w in &KEPT {
                                let wy = f32::from_bits(w);
                                let got = at(wy);
                                let o = pond_orig::envelope_pond_with([r, g, b], p, [wx, wy], night, oklab_cbrt);
                                for j in 0..3 {
                                    assert!(same(got[j], o[j]), "pond.y {w:08x}, component {j}: generated {:?}, reading {:?}", got[j], o[j]);
                                    kept_nan += u64::from(got[j].is_nan());
                                }
                                n += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    println!("pond floor: {n} inputs around the floor of pond.y equal the value at 0.001 or the reading; {kept_nan} NaN components at kept negative pond.y, as in the reading");
}

/// Bit for bit against the reading with the generated cube root (`oklab_cbrt`) in place of the
/// original's `pow(x, 1.0 / 3.0)`, on the grid and the random inputs. That reading differs from
/// the generated code only where the model writes a negative coefficient as a subtraction
/// (GAPS.md 32), so this tests the rest of the port.
#[test]
fn matches_reading_with_generated_cbrt() {
    let bad: u64 = par(GRID + RANDOM, |lo, hi| {
        let mut bad = 0u64;
        for i in lo..hi {
            let x = input(i);
            let (c, p, w, n) = split(&x);
            let g = generated(&x);
            let o = pond_orig::envelope_pond_with(c, p, w, n, oklab_cbrt);
            for j in 0..3 {
                if !same(g[j], o[j]) {
                    if bad < 3 {
                        println!("  differs at {x:?}: component {j}: generated {:?}, reading {:?}", g[j], o[j]);
                    }
                    bad += 1;
                }
            }
        }
        bad
    })
    .into_iter()
    .sum();
    println!("pond reading with the generated cube root: {} inputs ({RANGES}), {bad} components differ", GRID + RANDOM);
    assert_eq!(bad, 0);
}

/// Per component: differing results, largest ULP distance (where both results are at least 1/64:
/// near 0 a cancellation makes the ULP distance meaningless) and absolute difference, largest error
/// against the real numbers of the generated code and of the reading.
#[derive(Default, Clone, Copy)]
struct Diff {
    differ: u64,
    ulp: u64,
    abs: f64,
    real_gen: f64,
    real_orig: f64,
    nan: u64,
}

impl Diff {
    fn merge(self, o: Diff) -> Diff {
        Diff {
            differ: self.differ + o.differ,
            ulp: self.ulp.max(o.ulp),
            abs: self.abs.max(o.abs),
            real_gen: self.real_gen.max(o.real_gen),
            real_orig: self.real_orig.max(o.real_orig),
            nan: self.nan + o.nan,
        }
    }
}

/// The generated code against the CPU reading of the original (with Rust's `powf` for the cube
/// root): never NaN, equal sign, and within the measured maxima (`POND_TOLERANCE_ABS`); prints
/// how many differ, the largest ULP and absolute difference, and the error against the real
/// numbers.
#[test]
fn against_reading() {
    let parts = par(GRID + RANDOM, |lo, hi| {
        let mut d = [Diff::default(); 3];
        for i in lo..hi {
            let x = input(i);
            let (c, p, w, n) = split(&x);
            let g = generated(&x);
            let o = pond_orig::envelope_pond(c, p, w, n);
            let r = pond_orig::envelope_pond_real(c, p, w, n);
            for j in 0..3 {
                let e = &mut d[j];
                e.nan += u64::from(g[j].is_nan() || o[j].is_nan());
                if !same(g[j], o[j]) {
                    e.differ += 1;
                    if g[j] >= 1.0 / 64.0 && o[j] >= 1.0 / 64.0 {
                        e.ulp = e.ulp.max(ulps(g[j], o[j]));
                    }
                    e.abs = e.abs.max((f64::from(g[j]) - f64::from(o[j])).abs());
                }
                e.real_gen = e.real_gen.max((f64::from(g[j]) - r[j]).abs());
                e.real_orig = e.real_orig.max((f64::from(o[j]) - r[j]).abs());
            }
        }
        d
    });
    let d = parts.into_iter().reduce(|a, b| [a[0].merge(b[0]), a[1].merge(b[1]), a[2].merge(b[2])]).unwrap();
    for (j, name) in ["r", "g", "b"].iter().enumerate() {
        println!(
            "pond reading {name}: {} inputs ({RANGES}): {} differ ({:.3}%), max {} ULP where both are at least 1/64, max abs {:.3e}; NaN {}; max abs error against the real formula: generated {:.3e}, reading {:.3e}",
            GRID + RANDOM,
            d[j].differ,
            100.0 * d[j].differ as f64 / (GRID + RANDOM) as f64,
            d[j].ulp,
            d[j].abs,
            d[j].nan,
            d[j].real_gen,
            d[j].real_orig
        );
        assert_eq!(d[j].nan, 0, "a NaN in component {name}");
        assert!(d[j].abs <= POND_TOLERANCE_ABS, "component {name}: {:.3e} beyond {POND_TOLERANCE_ABS:.3e}", d[j].abs);
    }
}

/// The largest absolute difference from the reading of the original on these inputs (the measured
/// maximum, rounded up; not a bound).
const POND_TOLERANCE_ABS: f64 = 6.0e-6;
