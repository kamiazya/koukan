//! The generated tone steps (src/print.rs) against a CPU reading of the original
//! (tests/common/print_reading.rs, from tests/print_original.wgsl) and against the Lean model's
//! vectors. Written by hand.
//!
//! The original reads `steps` and `soft` from a parameter struct whose values are not part of the
//! library; the tests choose their own ranges: `steps` in {3, 4, 5, 6, 8} and `soft` in [0, 0.5).
//! Prints the measurements of print-manifest.json and asserts the claims stated there.
//!
//! The calls of the reading through `black_box` keep a comparison at run time where the compiler
//! would otherwise prove both sides equal and remove it, or compute a part of both sides once.

use koukan_evident_rng::print::print_steps;
use std::hint::black_box;
use std::thread;

#[path = "common/brush_reading.rs"]
mod brush_orig;
#[path = "common/print_reading.rs"]
mod orig;

const THREADS: u64 = 4;
const STEPS: [f32; 5] = [3.0, 4.0, 5.0, 6.0, 8.0];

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

/// The grid: `steps` in STEPS, `soft` in {0, 1/256, ..., 127/256}, and every f32 `l` in [0, 1]
/// whose low 16 bits are 0 (5 · 128 · 16,257 = 10,404,480 inputs).
fn grid() -> Vec<[f32; 3]> {
    let mut v = Vec::new();
    for n in STEPS {
        for k in 0..128 {
            for b in (0..=0x3F80_0000u32).step_by(1 << 16) {
                v.push([f32::from_bits(b), n, k as f32 / 256.0]);
            }
        }
    }
    v
}

/// 10^7 random inputs: `l` in [0, 1), `steps` in STEPS, `soft` in [0, 0.5).
fn random(seed: u64, n: usize) -> Vec<[f32; 3]> {
    let mut r = Spread(seed);
    (0..n).map(|_| [r.unit(), STEPS[(r.unit() * 5.0) as usize], 0.5 * r.unit()]).collect()
}

#[test]
fn model_vectors_equal_generated() {
    let mut n = 0;
    for line in include_str!("print-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let x: Vec<f32> = f[2..f.len() - 1].iter().map(|s| f32::from_bits(u32::from_str_radix(s, 16).unwrap())).collect();
        let want = f32::from_bits(u32::from_str_radix(f[f.len() - 1], 16).unwrap());
        assert_eq!(f[1], "print_steps", "unknown function in {line}");
        let got = print_steps(x[0], x[1], x[2]);
        assert!(same(got, want), "line {line}: got {:08x}", got.to_bits());
        n += 1;
    }
    assert_eq!(n, 2130);
    println!("print model vectors: {n} equal");
}

/// The generated function equals the reading of the original bit for bit (NaN: both NaN) on the
/// grid, on the random inputs and on every f32 bit pattern of `l` with (steps, soft) = (5, 1/8);
/// on the grid and the random inputs a NaN occurs only at `soft = 0`, and every result with
/// `soft > 0` is in [0, 1].
#[test]
fn matches_reading() {
    let inputs: Vec<[f32; 3]> = grid().into_iter().chain(random(0x9E37_79B9_7F4A_7C15, 10_000_000)).collect();
    let (mut nan, mut out_of_range, mut max_real) = (0u64, 0u64, 0f64);
    for p in &inputs {
        let g = print_steps(p[0], p[1], p[2]);
        let o = black_box(orig::print_steps as fn(f32, f32, f32) -> f32)(p[0], p[1], p[2]);
        assert!(same(g, o), "print_steps at {p:?}: generated {g:?}, reading {o:?}");
        if g.is_nan() {
            assert_eq!(p[2], 0.0, "NaN at {p:?} with soft > 0");
            nan += 1;
        }
        if p[2] > 0.0 {
            out_of_range += u64::from(!(0.0..=1.0).contains(&g));
            let r = orig::print_steps_real(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
            max_real = max_real.max((f64::from(g) - r).abs());
        }
    }
    let bad: u64 = par(1 << 32, |lo, hi| {
        let mut bad = 0u64;
        for b in lo..hi {
            let x = f32::from_bits(b as u32);
            bad += u64::from(!same(print_steps(x, 5.0, 0.125), black_box(orig::print_steps as fn(f32, f32, f32) -> f32)(x, 5.0, 0.125)));
        }
        bad
    })
    .into_iter()
    .sum();
    println!(
        "print reading: {} grid and random inputs equal the reading ({nan} NaN, all at soft = 0); 2^32 l at (5, 1/8): {bad} differ; soft > 0: {out_of_range} results outside [0, 1], largest absolute difference from the real formula {max_real:.3e}",
        inputs.len()
    );
    assert_eq!(bad, 0);
    assert_eq!(out_of_range, 0);
}
