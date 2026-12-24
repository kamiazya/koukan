//! The generated colour and noise helpers (src/color.rs) against a CPU reading of the original
//! (tests/common/color_reading.rs, from tests/color_original.wgsl), against the Lean model's
//! vectors, and against the real-number formulas in `f64`. Written by hand.
//!
//! Prints the measurements of color-manifest.json and asserts the bounds stated there (the
//! measured values, rounded up, with no further margin).
//!
//! The calls of the reading through `black_box` keep a comparison at run time where the compiler
//! would otherwise prove both sides equal and remove it.

use koukan_evident_rng::color::{
    from_oklab_b, from_oklab_g, from_oklab_r, hash21, luma, oklab_a, oklab_b, oklab_cbrt, oklab_l,
    value_noise,
};
use std::hint::black_box;
use std::thread;

#[path = "common/color_reading.rs"]
mod orig;

const THREADS: u64 = 4;

/// The distance of two `f32` in units in the last place: the number of `f32` between them, with
/// `-0` and `+0` one apart (on the ordered integers of the bit patterns).
fn ulps(a: f32, b: f32) -> u64 {
    let ord = |x: f32| {
        let b = x.to_bits();
        if b >> 31 == 1 { -i64::from(b & 0x7FFF_FFFF) - 1 } else { i64::from(b) }
    };
    ord(a).abs_diff(ord(b))
}

/// The error of `g` against the real `r`, in units of the spacing of `f32` at `r` (`r` finite,
/// nonzero, in the normal range of `f32`).
fn err_ulps(g: f32, r: f64) -> f64 {
    let e = r.abs().log2().floor() as i32;
    (f64::from(g) - r).abs() / 2f64.powi(e - 23)
}

/// Splits `0..n` into `THREADS` parts and runs `f` on each.
fn par<T: Send>(n: u64, f: impl Fn(u64, u64) -> T + Sync) -> Vec<T> {
    thread::scope(|s| {
        let f = &f;
        let hs: Vec<_> = (0..THREADS)
            .map(|t| s.spawn(move || f(n * t / THREADS, n * (t + 1) / THREADS)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// The Lean model's bits (Binary32.rne, compiled Lean) equal the generated Rust's (NaN results:
/// both NaN, since Rust's NaN bits are not specified).
#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("color-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let x: Vec<f32> = f[2..f.len() - 1].iter().map(|s| f32::from_bits(u32::from_str_radix(s, 16).unwrap())).collect();
        let want = u32::from_str_radix(f[f.len() - 1], 16).unwrap();
        let got = match f[1] {
            "oklab_l" => oklab_l(x[0], x[1], x[2]),
            "oklab_a" => oklab_a(x[0], x[1], x[2]),
            "oklab_b" => oklab_b(x[0], x[1], x[2]),
            "from_oklab_r" => from_oklab_r(x[0], x[1], x[2]),
            "from_oklab_g" => from_oklab_g(x[0], x[1], x[2]),
            "from_oklab_b" => from_oklab_b(x[0], x[1], x[2]),
            "luma" => luma(x[0], x[1], x[2]),
            "hash21" => hash21(x[0], x[1]),
            "value_noise" => value_noise(x[0], x[1]),
            "oklab_cbrt" => oklab_cbrt(x[0]),
            other => panic!("unknown function {other}"),
        };
        let w = f32::from_bits(want);
        assert!(got.to_bits() == want || (got.is_nan() && w.is_nan()), "line {line}: got {:08x}", got.to_bits());
        n += 1;
    }
    assert_eq!(n, 8142);
    println!("color model vectors: {n} equal");
}

#[derive(Default, Clone, Copy)]
struct Cbrt {
    count: u64,
    max_err: f64,
    max_err_at: u32,
    nearest: u64,
    orig_max_err: f64,
    orig_nearest: u64,
    differ: u64,
    max_ulp: u64,
    max_ulp_at: u32,
    not_zero: u64,
}

/// `oklab_cbrt` on every `f32` bit pattern: on every finite `x > 0` against the real cube root
/// (`f64::cbrt`) and against the original's `pow(max(x, 0.0), 1.0 / 3.0)` (Rust `powf`); on every
/// other pattern but `+inf` the result must be `+0`.
#[test]
fn cbrt_every_f32() {
    let parts = par(1 << 32, |lo, hi| {
        let mut s = Cbrt::default();
        for b in lo..hi {
            let b = b as u32;
            let x = f32::from_bits(b);
            let g = oklab_cbrt(x);
            if !(x > 0.0) {
                s.not_zero += u64::from(g.to_bits() != 0);
                continue;
            }
            if x.is_infinite() {
                continue;
            }
            s.count += 1;
            let r = f64::from(x).cbrt();
            let e = err_ulps(g, r);
            if e > s.max_err {
                (s.max_err, s.max_err_at) = (e, b);
            }
            s.nearest += u64::from(g == r as f32);
            let o = orig::pow_third(x);
            s.orig_max_err = s.orig_max_err.max(err_ulps(o, r));
            s.orig_nearest += u64::from(o == r as f32);
            let d = ulps(g, o);
            s.differ += u64::from(d != 0);
            if d > s.max_ulp {
                (s.max_ulp, s.max_ulp_at) = (d, b);
            }
        }
        s
    });
    let s = parts.into_iter().fold(Cbrt::default(), |a, o| Cbrt {
        count: a.count + o.count,
        max_err: a.max_err.max(o.max_err),
        max_err_at: if o.max_err > a.max_err { o.max_err_at } else { a.max_err_at },
        nearest: a.nearest + o.nearest,
        orig_max_err: a.orig_max_err.max(o.orig_max_err),
        orig_nearest: a.orig_nearest + o.orig_nearest,
        differ: a.differ + o.differ,
        max_ulp: a.max_ulp.max(o.max_ulp),
        max_ulp_at: if o.max_ulp > a.max_ulp { o.max_ulp_at } else { a.max_ulp_at },
        not_zero: a.not_zero + o.not_zero,
    });
    let inf = oklab_cbrt(f32::INFINITY);
    println!(
        "color cbrt: {} finite x > 0; error against the real cube root: generated max {:.4} ULP (x = {:e}), nearest f32 {:.4}%; original pow max {:.4} ULP, nearest {:.4}%; generated != original on {} ({:.4}%), max {} ULP apart (x = {:e}); other patterns not +0: {}; cbrt(+inf) = {inf:?}",
        s.count,
        s.max_err,
        f32::from_bits(s.max_err_at),
        100.0 * s.nearest as f64 / s.count as f64,
        s.orig_max_err,
        100.0 * s.orig_nearest as f64 / s.count as f64,
        s.differ,
        100.0 * s.differ as f64 / s.count as f64,
        s.max_ulp,
        f32::from_bits(s.max_ulp_at),
        s.not_zero,
    );
    assert_eq!(s.count, 0x7F80_0000 - 1);
    assert_eq!(s.not_zero, 0, "a cube root of x <= 0 or NaN is not +0");
    assert!(s.max_err <= MAX_CBRT_ERR_ULP, "cube root beyond {MAX_CBRT_ERR_ULP} ULP of the real value");
    assert!(inf.is_nan(), "the generated cube root of +inf is not NaN");
    assert_eq!(orig::pow_third(f32::INFINITY), f32::INFINITY, "the original reading of the cube root of +inf is not +inf");
}

/// Per output component: the largest absolute difference and ULP distance between two
/// implementations, and how many results differ in their bits.
#[derive(Default, Clone, Copy)]
struct Diff {
    differ: u64,
    max_abs: f64,
    max_ulp: u64,
    max_real: f64,
    max_real_other: f64,
}

impl Diff {
    fn add(&mut self, g: f32, o: f32, r: f64) {
        if g.to_bits() != o.to_bits() {
            self.differ += 1;
        }
        self.max_abs = self.max_abs.max((f64::from(g) - f64::from(o)).abs());
        self.max_ulp = self.max_ulp.max(ulps(g, o));
        self.max_real = self.max_real.max((f64::from(g) - r).abs());
        self.max_real_other = self.max_real_other.max((f64::from(o) - r).abs());
    }
    fn merge(self, o: Diff) -> Diff {
        Diff {
            differ: self.differ + o.differ,
            max_abs: self.max_abs.max(o.max_abs),
            max_ulp: self.max_ulp.max(o.max_ulp),
            max_real: self.max_real.max(o.max_real),
            max_real_other: self.max_real_other.max(o.max_real_other),
        }
    }
    fn print(&self, name: &str, n: u64) {
        println!(
            "color {name}: {n} inputs, generated != original on {} ({:.4}%), max |generated - original| {:.3e}, max {} ULP apart; max |x - real|: generated {:.3e}, original {:.3e}",
            self.differ,
            100.0 * self.differ as f64 / n as f64,
            self.max_abs,
            self.max_ulp,
            self.max_real,
            self.max_real_other
        );
    }
}

/// The sRGB grid: every channel at `k / 255`, `k = 0 .. 255` (256^3 colours).
fn srgb(i: u64) -> [f32; 3] {
    [(i >> 16) as f32 / 255.0, ((i >> 8) & 255) as f32 / 255.0, (i & 255) as f32 / 255.0]
}

/// `oklab` on the sRGB grid against the original reading and the real numbers, and the round
/// trip `from_oklab(oklab(c))` against `c`.
#[test]
fn oklab_on_srgb_grid() {
    let n = 1u64 << 24;
    let parts = par(n, |lo, hi| {
        let mut d = [Diff::default(); 3];
        let (mut trip_g, mut trip_o) = (0f64, 0f64);
        for i in lo..hi {
            let c = srgb(i);
            let g = [oklab_l(c[0], c[1], c[2]), oklab_a(c[0], c[1], c[2]), oklab_b(c[0], c[1], c[2])];
            let o = orig::oklab(c);
            let r = orig::oklab_real(c);
            for k in 0..3 {
                d[k].add(g[k], o[k], r[k]);
            }
            let back = [from_oklab_r(g[0], g[1], g[2]), from_oklab_g(g[0], g[1], g[2]), from_oklab_b(g[0], g[1], g[2])];
            let back_o = orig::from_oklab(o);
            for k in 0..3 {
                trip_g = trip_g.max((f64::from(back[k]) - f64::from(c[k])).abs());
                trip_o = trip_o.max((f64::from(back_o[k]) - f64::from(c[k])).abs());
            }
        }
        (d, trip_g, trip_o)
    });
    let mut d = [Diff::default(); 3];
    let (mut trip_g, mut trip_o) = (0f64, 0f64);
    for (p, tg, to) in parts {
        for k in 0..3 {
            d[k] = d[k].merge(p[k]);
        }
        trip_g = trip_g.max(tg);
        trip_o = trip_o.max(to);
    }
    for (k, name) in ["oklab L", "oklab a", "oklab b"].iter().enumerate() {
        d[k].print(name, n);
    }
    println!("color oklab round trip: max |from_oklab(oklab(c)) - c| over the grid: generated {trip_g:.3e}, original {trip_o:.3e}");
    for k in 0..3 {
        assert!(d[k].max_abs <= MAX_OKLAB_ABS, "oklab component {k}: beyond {MAX_OKLAB_ABS} of the original");
        assert!(d[k].max_real <= MAX_OKLAB_REAL, "oklab component {k}: beyond {MAX_OKLAB_REAL} of the real value");
    }
    assert!(trip_g <= MAX_TRIP, "round trip beyond {MAX_TRIP}");
}

/// The generated `oklab` against the original's reading with the cube root line replaced by the
/// generated cube root (`oklab_with(c, oklab_cbrt)`), on the sRGB grid: what is left is the
/// writing of the negative coefficients as subtractions (GAPS.md 32), which must give the same
/// bits.
#[test]
fn oklab_rewrite_on_srgb_grid() {
    let n = 1u64 << 24;
    let parts = par(n, |lo, hi| {
        let mut d = [Diff::default(); 3];
        for i in lo..hi {
            let c = srgb(i);
            let g = [oklab_l(c[0], c[1], c[2]), oklab_a(c[0], c[1], c[2]), oklab_b(c[0], c[1], c[2])];
            let o = orig::oklab_with(c, oklab_cbrt);
            for k in 0..3 {
                d[k].add(g[k], o[k], 0.0);
            }
        }
        d
    });
    let d = parts.into_iter().fold([Diff::default(); 3], |a, p| [a[0].merge(p[0]), a[1].merge(p[1]), a[2].merge(p[2])]);
    for (k, name) in ["L", "a", "b"].iter().enumerate() {
        println!("color oklab {name} with the generated cube root in the original reading: {n} inputs, {} differ in their bits, max {} ULP apart", d[k].differ, d[k].max_ulp);
    }
    for k in 0..3 {
        assert_eq!(d[k].differ, 0, "oklab component {k} differs from the original reading with the generated cube root");
    }
}

/// The Lab grid: `L` in [0, 1], `a` in [-0.24, 0.28], `b` in [-0.32, 0.20] (the box around
/// oklab of the sRGB cube), 256 values each, spaced evenly (computed in f64, rounded to f32).
fn lab(i: u64) -> [f32; 3] {
    let t = |k: u64, lo: f64, hi: f64| (lo + (hi - lo) * k as f64 / 255.0) as f32;
    [t(i >> 16, 0.0, 1.0), t((i >> 8) & 255, -0.24, 0.28), t(i & 255, -0.32, 0.20)]
}

#[test]
fn from_oklab_on_lab_grid() {
    let n = 1u64 << 24;
    let parts = par(n, |lo, hi| {
        let mut d = [Diff::default(); 3];
        let mut zero_sign = 0u64;
        for i in lo..hi {
            let c = lab(i);
            let g = [from_oklab_r(c[0], c[1], c[2]), from_oklab_g(c[0], c[1], c[2]), from_oklab_b(c[0], c[1], c[2])];
            let o = black_box(orig::from_oklab as fn([f32; 3]) -> [f32; 3])(c);
            let r = orig::from_oklab_real(c);
            for k in 0..3 {
                d[k].add(g[k], o[k], r[k]);
                zero_sign += u64::from(g[k] == 0.0 && o[k] == 0.0 && g[k].to_bits() != o[k].to_bits());
            }
        }
        (d, zero_sign)
    });
    let mut d = [Diff::default(); 3];
    let mut zero_sign = 0;
    for (p, z) in parts {
        for k in 0..3 {
            d[k] = d[k].merge(p[k]);
        }
        zero_sign += z;
    }
    for (k, name) in ["from_oklab r", "from_oklab g", "from_oklab b"].iter().enumerate() {
        d[k].print(name, n);
    }
    println!("color from_oklab: results that differ only in the sign of zero: {zero_sign}");
    for k in 0..3 {
        assert_eq!(d[k].max_ulp, 0, "from_oklab component {k} differs from the original reading");
        assert!(d[k].max_real <= MAX_FROM_OKLAB_REAL, "from_oklab component {k}: beyond {MAX_FROM_OKLAB_REAL} of the real value");
    }
}

#[test]
fn luma_on_srgb_grid() {
    let n = 1u64 << 24;
    let d = par(n, |lo, hi| {
        let mut d = Diff::default();
        for i in lo..hi {
            let c = srgb(i);
            d.add(luma(c[0], c[1], c[2]), black_box(orig::luma as fn([f32; 3]) -> f32)(c), orig::luma_real(c));
        }
        d
    })
    .into_iter()
    .fold(Diff::default(), Diff::merge);
    d.print("luma", n);
    assert_eq!(d.differ, 0, "luma differs from the original reading");
    assert!(d.max_real <= MAX_LUMA_REAL, "luma beyond {MAX_LUMA_REAL} of the real value");
}

/// `hash21` and `value_noise` on the grid `(i / 8, j / 8)`, `i, j` in `-4096 .. 4095` (8192^2
/// points), against the original reading; every result in [0, 1].
#[test]
fn hash_and_noise_on_grid() {
    let n = 1u64 << 26;
    let p = |i: u64| [((i >> 13) as f32 - 4096.0) / 8.0, ((i & 8191) as f32 - 4096.0) / 8.0];
    let parts = par(n, |lo, hi| {
        let (mut h, mut v) = (Diff::default(), Diff::default());
        let mut out = 0u64;
        for i in lo..hi {
            let q = p(i);
            let (gh, gv) = (hash21(q[0], q[1]), value_noise(q[0], q[1]));
            let (oh, ov) = (black_box(orig::hash21 as fn([f32; 2]) -> f32)(q), orig::value_noise(q));
            h.add(gh, oh, f64::from(oh));
            v.add(gv, ov, f64::from(ov));
            out += u64::from(!(0.0..=1.0).contains(&gh)) + u64::from(!(0.0..=1.0).contains(&gv));
        }
        (h, v, out)
    });
    let (mut h, mut v, mut out) = (Diff::default(), Diff::default(), 0);
    for (a, b, o) in parts {
        h = h.merge(a);
        v = v.merge(b);
        out += o;
    }
    h.print("hash21", n);
    v.print("value_noise", n);
    println!("color hash21, value_noise: results outside [0, 1]: {out}");
    assert_eq!(h.differ, 0, "hash21 differs from the original reading");
    assert_eq!(v.differ, 0, "value_noise differs from the original reading");
    assert_eq!(out, 0);
}

/// `value_noise(x, 0.5)` for every `f32` bit pattern `x` (so `floor` and `fract` of every `f32`),
/// against the original reading: equal bits, or both NaN.
#[test]
fn noise_every_x() {
    let parts = par(1 << 32, |lo, hi| {
        let (mut differ, mut nan) = (0u64, 0u64);
        for b in lo..hi {
            let x = f32::from_bits(b as u32);
            let g = value_noise(x, 0.5);
            let o = orig::value_noise([x, 0.5]);
            if g.is_nan() && o.is_nan() {
                nan += 1;
            } else if g.to_bits() != o.to_bits() {
                differ += 1;
            }
        }
        (differ, nan)
    });
    let (differ, nan) = parts.into_iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    println!("color value_noise(x, 0.5) on all 2^32 x: {differ} differ from the original reading, {nan} NaN in both");
    assert_eq!(differ, 0);
}

/// The tested bounds of color-manifest.json: the measured maxima (rustc 1.97.1, x86_64), rounded up.
const MAX_CBRT_ERR_ULP: f64 = 0.951;
const MAX_OKLAB_ABS: f64 = 3.9e-7;
const MAX_OKLAB_REAL: f64 = 4.8e-7;
const MAX_TRIP: f64 = 3.0e-6;
const MAX_FROM_OKLAB_REAL: f64 = 2.8e-6;
const MAX_LUMA_REAL: f64 = 9.8e-8;
