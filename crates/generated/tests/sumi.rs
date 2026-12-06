//! The generated ink of the sumi medium (src/sumi.rs) against a CPU reference of the original
//! WGSL line, against the Lean model's vectors, and against the real-number Beer–Lambert law.
//! Written by hand.
//!
//! The original (koukan-art `shaders/sumi.wgsl`, `fs_sumi`) is
//! `paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK))` on `vec3<f32>`. Its CPU reference here
//! is the same expression per channel in Rust `f32`: `paper * wash * (-v * k).exp()` with
//! `k = (paper_c / ink_c).ln()` (Rust's `f32::exp` and `f32::ln`, which call the platform's libm).
//! WGSL leaves `exp` and `log` accurate to a few ULP only, so the reference is one reading of
//! the original, not its only one (the GPU reading is measured in tests/gpu.rs).

use koukan_evident_rng::sumi::{sumi_ink_b, sumi_ink_g, sumi_ink_r};
use std::thread;

/// u = 2^-24.
const U: f64 = 1.0 / 16_777_216.0;
const ONE_BITS: u32 = 0x3F80_0000;

struct Channel {
    name: &'static str,
    paper: f32,
    ink: f32,
    /// The paper and ink constants as decimals (the real-number reading of the original).
    paper_dec: f64,
    ink_dec: f64,
    /// The f32 bits of the literal K of the generated code (Lean theorem KoukanEvident.Sumi.k_bits).
    k_bits: u32,
    generated: fn(f32, f32, f32) -> f32,
    /// The measured largest relative error of the generated transmittance against the real
    /// number over every f32 v in [0, 1], in u, rounded up at the fourth decimal (see
    /// `transmittance_every_v_in_unit_interval`).
    max_err_u: f64,
    /// The number of f32 v in (0, 1] where the generated transmittance is above the one at the
    /// previous f32 (see the claim transmit_not_monotone of sumi-manifest.json).
    increases: u64,
}

const CHANNELS: [Channel; 3] = [
    Channel { name: "r", paper: 0.90, ink: 0.035, paper_dec: 0.90, ink_dec: 0.035, k_bits: 0x404f_cf9d, generated: sumi_ink_r, max_err_u: 3.3644, increases: 667 },
    Channel { name: "g", paper: 0.87, ink: 0.037, paper_dec: 0.87, ink_dec: 0.037, k_bits: 0x404a_15b7, generated: sumi_ink_g, max_err_u: 4.4392, increases: 787 },
    Channel { name: "b", paper: 0.80, ink: 0.045, paper_dec: 0.80, ink_dec: 0.045, k_bits: 0x4038_3052, generated: sumi_ink_b, max_err_u: 3.3352, increases: 1124 },
];

impl Channel {
    /// `log(SUMI_PAPER / SUMI_INK)` of the original, in f32 (Rust's `f32::ln`).
    fn k(&self) -> f32 {
        (self.paper / self.ink).ln()
    }

    /// The CPU reference of the original line.
    fn original(&self, paper: f32, wash: f32, v: f32) -> f32 {
        paper * wash * (-v * self.k()).exp()
    }

    /// The real-number Beer–Lambert transmittance exp(-v ln(PAPER / INK)) with the decimal
    /// constants, in f64 (within about 1e-15 of the real number, relative).
    fn real(&self, v: f32) -> f64 {
        (-f64::from(v) * (self.paper_dec / self.ink_dec).ln()).exp()
    }
}

/// The largest bit distance between two outputs that are both finite and positive.
fn ulps(a: f32, b: f32) -> u32 {
    a.to_bits().abs_diff(b.to_bits())
}

/// The literal K of the generated code is Rust's f32 `ln` of the f32 quotient, as the module
/// documentation of KoukanEvident.Sumi says.
#[test]
fn k_is_rust_ln_of_the_quotient() {
    for c in &CHANNELS {
        assert_eq!(c.k().to_bits(), c.k_bits, "channel {}: K differs", c.name);
    }
}

/// The Lean model's bits (Binary32.rne, compiled Lean) equal the generated Rust's.
#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("sumi-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f.len(), 6, "bad line {line}");
        let c = CHANNELS.iter().find(|c| c.name == f[1]).expect("unknown channel");
        let arg = |s: &str| f32::from_bits(u32::from_str_radix(s, 16).unwrap());
        let got = (c.generated)(arg(f[2]), arg(f[3]), arg(f[4]));
        assert_eq!(format!("{:08x}", got.to_bits()), f[5], "line {line}");
        n += 1;
    }
    assert_eq!(n, 3 * 2 * 513);
    println!("sumi model vectors: {n} equal");
}

#[derive(Default, Clone, Copy)]
struct Stats {
    count: u64,
    mismatched: u64,
    max_ulp: u32,
    max_ulp_at: u32,
    gen_err: f64,
    gen_err_at: u32,
    orig_err: f64,
    orig_err_at: u32,
    nearest_gen: u64,
    nearest_orig: u64,
    gen_not_monotone: u64,
    orig_not_monotone: u64,
    gen_out_of_range: u64,
    /// The first v (bits) where the generated transmittance is above the one of the previous f32.
    first_increase: Option<u32>,
    max_increase_ulp: u32,
}

impl Stats {
    fn merge(mut self, o: Stats) -> Stats {
        self.count += o.count;
        self.mismatched += o.mismatched;
        if o.max_ulp > self.max_ulp {
            (self.max_ulp, self.max_ulp_at) = (o.max_ulp, o.max_ulp_at);
        }
        if o.gen_err > self.gen_err {
            (self.gen_err, self.gen_err_at) = (o.gen_err, o.gen_err_at);
        }
        if o.orig_err > self.orig_err {
            (self.orig_err, self.orig_err_at) = (o.orig_err, o.orig_err_at);
        }
        self.nearest_gen += o.nearest_gen;
        self.nearest_orig += o.nearest_orig;
        self.gen_not_monotone += o.gen_not_monotone;
        self.orig_not_monotone += o.orig_not_monotone;
        self.gen_out_of_range += o.gen_out_of_range;
        self.first_increase = self.first_increase.or(o.first_increase);
        self.max_increase_ulp = self.max_increase_ulp.max(o.max_increase_ulp);
        self
    }
}

/// The f32 nearest to the f64 value `r` (r positive, normal in f32).
fn nearest(r: f64) -> f32 {
    r as f32
}

/// Over the v of `lo..hi` (bit patterns), the transmittance (paper = wash = 1).
fn scan(c: &Channel, lo: u32, hi: u32) -> Stats {
    let mut s = Stats::default();
    // The value at lo - 1, for monotonicity across the boundary.
    let (mut prev_g, mut prev_o) = if lo == 0 {
        (f32::INFINITY, f32::INFINITY)
    } else {
        let v = f32::from_bits(lo - 1);
        ((c.generated)(1.0, 1.0, v), c.original(1.0, 1.0, v))
    };
    for b in lo..hi {
        let v = f32::from_bits(b);
        let g = (c.generated)(1.0, 1.0, v);
        let o = c.original(1.0, 1.0, v);
        let r = c.real(v);
        s.count += 1;
        let d = ulps(g, o);
        if d != 0 {
            s.mismatched += 1;
        }
        if d > s.max_ulp {
            (s.max_ulp, s.max_ulp_at) = (d, b);
        }
        let eg = (f64::from(g) - r).abs() / r / U;
        let eo = (f64::from(o) - r).abs() / r / U;
        if eg > s.gen_err {
            (s.gen_err, s.gen_err_at) = (eg, b);
        }
        if eo > s.orig_err {
            (s.orig_err, s.orig_err_at) = (eo, b);
        }
        let n = nearest(r);
        s.nearest_gen += u64::from(g == n);
        s.nearest_orig += u64::from(o == n);
        if g > prev_g {
            s.gen_not_monotone += 1;
            s.first_increase = s.first_increase.or(Some(b));
            if prev_g.is_finite() {
                s.max_increase_ulp = s.max_increase_ulp.max(ulps(g, prev_g));
            }
        }
        s.orig_not_monotone += u64::from(o > prev_o);
        s.gen_out_of_range += u64::from(!(g > 0.0 && g <= 1.0));
        (prev_g, prev_o) = (g, o);
    }
    s
}

/// Every f32 v in [0, 1] (1065353217 values, +0 to 1.0), per channel, with paper = wash = 1:
/// the generated transmittance against the CPU reference of the original and against the
/// real number. Asserts the tested claims of sumi-manifest.json.
#[test]
fn transmittance_every_v_in_unit_interval() {
    const THREADS: u32 = 4;
    let end = ONE_BITS + 1;
    for c in &CHANNELS {
        assert_eq!((c.generated)(1.0, 1.0, 0.0).to_bits(), ONE_BITS);
        assert_eq!((c.generated)(1.0, 1.0, -0.0).to_bits(), ONE_BITS);
        let s = thread::scope(|sc| {
            let hs: Vec<_> = (0..THREADS)
                .map(|t| {
                    let lo = (u64::from(end) * u64::from(t) / u64::from(THREADS)) as u32;
                    let hi = (u64::from(end) * u64::from(t + 1) / u64::from(THREADS)) as u32;
                    sc.spawn(move || scan(c, lo, hi))
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).fold(Stats::default(), Stats::merge)
        });
        println!(
            "sumi {}: {} v, generated != original on {} ({:.4}%), max {} ULP (v = {:e}); max relative error against exp(-v ln(PAPER/INK)): generated {:.4} u (v = {:e}), original {:.4} u (v = {:e}); nearest f32: generated {:.2}%, original {:.2}%; increases over the previous f32 v: generated {} (first at v = {:e}, at most {} ULP), original {}; generated outside (0, 1]: {}",
            c.name,
            s.count,
            s.mismatched,
            100.0 * s.mismatched as f64 / s.count as f64,
            s.max_ulp,
            f32::from_bits(s.max_ulp_at),
            s.gen_err,
            f32::from_bits(s.gen_err_at),
            s.orig_err,
            f32::from_bits(s.orig_err_at),
            100.0 * s.nearest_gen as f64 / s.count as f64,
            100.0 * s.nearest_orig as f64 / s.count as f64,
            s.gen_not_monotone,
            f32::from_bits(s.first_increase.unwrap_or(0)),
            s.max_increase_ulp,
            s.orig_not_monotone,
            s.gen_out_of_range
        );
        assert_eq!(s.count, u64::from(end));
        assert_eq!(s.gen_out_of_range, 0, "channel {}: a transmittance outside (0, 1]", c.name);
        // Not monotone: see the claim transmit_not_monotone of sumi-manifest.json. The generated
        // code is f32 arithmetic only, so the count is fixed under round to nearest even.
        assert_eq!(s.gen_not_monotone, c.increases, "channel {}: number of increases", c.name);
        assert!(s.max_increase_ulp <= MAX_INCREASE_ULP, "channel {}: an increase beyond {MAX_INCREASE_ULP} ULP", c.name);
        assert!(s.max_ulp <= MAX_ULP_ORIGINAL, "channel {}: beyond {MAX_ULP_ORIGINAL} ULP from the original", c.name);
        // The f64 reference is within about 1e-15 of the real number, relative (below 1e-7 u),
        // so it cannot move the maximum by the 1e-4 u of rounding up.
        assert!(s.gen_err <= c.max_err_u, "channel {}: beyond {} u from the real number", c.name, c.max_err_u);
    }
}

/// The tested bounds of sumi-manifest.json (measured, with no margin beyond rounding up).
const MAX_ULP_ORIGINAL: u32 = 1;
/// The largest increase of the generated transmittance from one f32 v to the next.
const MAX_INCREASE_ULP: u32 = 1;
/// The bound for the whole line, (paper · wash) · T(v), on random inputs.
const MAX_ULP_ORIGINAL_LINE: u32 = 2;

/// xorshift64*, for reproducible random inputs.
fn next(s: &mut u64) -> u64 {
    *s ^= *s >> 12;
    *s ^= *s << 25;
    *s ^= *s >> 27;
    s.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

/// A uniform f32 in [0, 1]: the top 24 bits times 2^-24, or 1.0 when they are all ones and the
/// next bit is set.
fn unit(s: &mut u64) -> f32 {
    let w = next(s);
    let m = (w >> 40) as u32;
    if m == 0xFF_FFFF && (w >> 39) & 1 == 1 { 1.0 } else { m as f32 / 16_777_216.0 }
}

/// The whole line on 10^7 random (paper, wash, v) in [0, 1]^3 per channel.
#[test]
fn line_on_random_inputs() {
    for (i, c) in CHANNELS.iter().enumerate() {
        let mut seed = 0x5eed_0000_0000_0001u64 + i as u64;
        let (mut n, mut bad, mut max, mut at) = (0u64, 0u64, 0u32, (0.0f32, 0.0f32, 0.0f32));
        for _ in 0..10_000_000 {
            let (p, w, v) = (unit(&mut seed), unit(&mut seed), unit(&mut seed));
            let g = (c.generated)(p, w, v);
            let o = c.original(p, w, v);
            n += 1;
            if g.to_bits() != o.to_bits() {
                bad += 1;
                assert!(g.is_finite() && g >= 0.0 && o >= 0.0, "channel {}: ({p}, {w}, {v}) gives {g}, {o}", c.name);
                let d = ulps(g, o);
                if d > max {
                    (max, at) = (d, (p, w, v));
                }
            }
        }
        println!(
            "sumi line {}: {n} random (paper, wash, v) in [0, 1]^3, generated != original on {bad} ({:.4}%), max {max} ULP at {:?}",
            c.name,
            100.0 * bad as f64 / n as f64,
            at
        );
        assert!(max <= MAX_ULP_ORIGINAL_LINE, "channel {}: beyond {MAX_ULP_ORIGINAL_LINE} ULP", c.name);
    }
}
