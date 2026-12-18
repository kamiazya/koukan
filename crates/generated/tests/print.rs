//! The generated tone steps (src/print.rs) against a CPU reading of the original
//! (tests/common/print_reading.rs, from tests/print_original.wgsl) and against the Lean model's
//! vectors. Written by hand.
//!
//! The original reads `steps` and `soft` from a parameter struct whose values are not part of the
//! library; the tests choose their own ranges: `steps` in {3, 4, 5, 6, 8} and `soft` in [0, 0.5).
//! Prints the measurements of print-manifest.json and asserts the claims stated there.

use koukan_evident_rng::print::print_steps;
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
    assert_eq!(n, 3195);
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
        let o = orig::print_steps(p[0], p[1], p[2]);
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
            bad += u64::from(!same(print_steps(x, 5.0, 0.125), orig::print_steps(x, 5.0, 0.125)));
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

/// 2^-26: the largest `soft` for which `0.5 - soft` and `0.5 + soft` both round to `0.5` in f32.
/// Below `0.5` the spacing is 2^-25, so `0.5 - 2^-26` is a tie and rounds to the even `0.5`.
const THRESHOLD: u32 = 0x3280_0000;

/// `soft > 0` where the two rounded edges of the smoothstep coincide (the f32 precondition fails
/// although the real-number one holds): the smallest and largest subnormal, the smallest normal,
/// the f32 before 2^-26, and 2^-26.
const SOFT_COINCIDE: [u32; 5] = [0x0000_0001, 0x007F_FFFF, 0x0080_0000, THRESHOLD - 1, THRESHOLD];

/// `soft` just above the threshold, where the edges differ: the f32 after 2^-26, the f32 before
/// 2^-25, 2^-25 (the smallest positive `soft` of `random`) and the f32 after it.
const SOFT_DIFFER: [u32; 4] = [THRESHOLD + 1, 0x32FF_FFFF, 0x3300_0000, 0x3300_0001];

/// Whether the rounded edges of the smoothstep coincide, as the generated code computes them:
/// `(0.5 + soft) - (0.5 - soft)` is not greater than 0 in f32.
fn edges_coincide(soft: f32) -> bool {
    !((0.5 + soft) - (0.5 - soft) > 0.0)
}

/// The boundary inputs that `grid` and `random` cannot reach (their smallest positive `soft` is
/// 1/256 and 2^-25): every `soft` of `SOFT_COINCIDE` and `SOFT_DIFFER`, `steps` in STEPS, and `l`
/// in {0, 1/64, ..., 1} and {0.1, 0.3, 0.7} (9 · 5 · 68 = 3060 inputs).
fn boundary() -> Vec<[f32; 3]> {
    let softs = SOFT_COINCIDE.iter().chain(&SOFT_DIFFER);
    let mut v = Vec::new();
    for &w in softs {
        for n in STEPS {
            for l in (0..=64).map(|k| k as f32 / 64.0).chain([0.1, 0.3, 0.7]) {
                v.push([l, n, f32::from_bits(w)]);
            }
        }
    }
    v
}

/// The f32 precondition of the smoothstep, `(0.5 + soft) - (0.5 - soft) > 0`, holds for every f32
/// `soft` in [0, 0.5] exactly when `soft > 2^-26`; and `print_steps(1/8, 4, soft)`, where
/// `fract(s) = 1/2`, equals the reading bit for bit on every one of them and is NaN exactly when
/// it fails (soft = 0 and the 847,249,408 values in (0, 2^-26]).
#[test]
fn rounded_edges_threshold() {
    let parts = par(0x3F00_0001, |lo, hi| {
        let (mut wrong_edges, mut wrong_nan, mut differ, mut nan) = (0u64, 0u64, 0u64, 0u64);
        for b in lo..hi {
            let w = f32::from_bits(b as u32);
            let below = b <= u64::from(THRESHOLD);
            wrong_edges += u64::from(edges_coincide(w) != below);
            let g = print_steps(0.125, 4.0, w);
            differ += u64::from(!same(g, orig::print_steps(0.125, 4.0, w)));
            wrong_nan += u64::from(g.is_nan() != below);
            nan += u64::from(g.is_nan());
        }
        (wrong_edges, wrong_nan, differ, nan)
    });
    let (wrong_edges, wrong_nan, differ, nan) = parts.into_iter().fold((0, 0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3));
    println!(
        "print edges: {} f32 soft in [0, 0.5]: the rounded edges coincide exactly up to 2^-26 ({wrong_edges} exceptions); print_steps(1/8, 4, soft): {nan} NaN, {wrong_nan} not as predicted, {differ} differ from the reading",
        0x3F00_0001u64
    );
    assert_eq!(wrong_edges, 0);
    assert_eq!(wrong_nan, 0);
    assert_eq!(differ, 0);
    assert_eq!(nan, u64::from(THRESHOLD) + 1);
    // Pinned bits on both sides of the threshold; the same formula over the reals gives 1/8.
    assert!(print_steps(0.125, 4.0, f32::from_bits(THRESHOLD)).is_nan());
    assert_eq!(print_steps(0.125, 4.0, f32::from_bits(THRESHOLD + 1)).to_bits(), 0.25f32.to_bits());
    assert_eq!(print_steps(0.125, 4.0, f32::from_bits(0x3300_0000)).to_bits(), 0.25f32.to_bits());
}

/// On the boundary inputs the generated function equals the reading bit for bit (NaN: both NaN);
/// a result is NaN exactly when the rounded edges coincide and `fract(s) = 1/2`; every other
/// result is in [0, 1].
#[test]
fn boundary_matches_reading() {
    let inputs = boundary();
    let (mut nan, mut coincide) = (0u64, 0u64);
    for p in &inputs {
        let g = print_steps(p[0], p[1], p[2]);
        let o = orig::print_steps(p[0], p[1], p[2]);
        assert!(same(g, o), "print_steps at {p:?} (soft {:08x}): generated {g:?}, reading {o:?}", p[2].to_bits());
        let s = p[0] * p[1];
        let half = s - s.floor() == 0.5;
        assert_eq!(g.is_nan(), edges_coincide(p[2]) && half, "print_steps at {p:?} (soft {:08x}) = {g:?}", p[2].to_bits());
        if !g.is_nan() {
            assert!((0.0..=1.0).contains(&g), "print_steps at {p:?} (soft {:08x}) = {g:?}", p[2].to_bits());
        }
        nan += u64::from(g.is_nan());
        coincide += u64::from(edges_coincide(p[2]));
    }
    println!("print boundary: {} inputs equal the reading; {coincide} with coinciding edges, {nan} of them NaN", inputs.len());
    assert_eq!(inputs.len(), 3060);
    assert_eq!((coincide, nan), (1700, 95));
}

/// Coverage control. The inputs of `matches_reading` (grid and random) have no `soft` in
/// (0, 2^-26], where the rounded edges coincide although `soft > 0`: the grid's `soft` are
/// multiples of 1/256, and the random `soft` are `0.5 · k / 2^24`, multiples of 2^-25, for any
/// seed. All the inputs of the CPU tests above (grid, random, boundary) together reach it: 2^-26
/// and the f32 on each side of it, a subnormal `soft`, and an input there with `fract(s) = 1/2`.
#[test]
fn cpu_inputs_reach_threshold() {
    let min_pos = |v: &[[f32; 3]]| v.iter().map(|p| p[2]).filter(|&w| w > 0.0).fold(f32::INFINITY, f32::min);
    let in_region = |v: &[[f32; 3]]| v.iter().filter(|p| p[2] > 0.0 && p[2] <= f32::from_bits(THRESHOLD)).count();
    let (g, r, b) = (grid(), random(0x9E37_79B9_7F4A_7C15, 10_000_000), boundary());
    println!(
        "print coverage: smallest positive soft: grid {:e}, random {:e}, boundary {:e} (2^-26 = {:e}); inputs with 0 < soft <= 2^-26: grid {}, random {}, boundary {}",
        min_pos(&g),
        min_pos(&r),
        min_pos(&b),
        f32::from_bits(THRESHOLD),
        in_region(&g),
        in_region(&r),
        in_region(&b)
    );
    assert_eq!((in_region(&g), in_region(&r)), (0, 0), "the inputs of matches_reading reach 0 < soft <= 2^-26");
    assert!(r.iter().all(|p| (p[2] * (1u32 << 25) as f32).fract() == 0.0), "a random soft is not a multiple of 2^-25");
    let all: Vec<[f32; 3]> = g.into_iter().chain(r).chain(b).collect();
    let has = |bits: u32| all.iter().any(|p| p[2].to_bits() == bits);
    assert!(min_pos(&all) <= f32::from_bits(THRESHOLD), "no input with 0 < soft <= 2^-26");
    for bits in [THRESHOLD - 1, THRESHOLD, THRESHOLD + 1] {
        assert!(has(bits), "no input with soft = {bits:08x}");
    }
    assert!(all.iter().any(|p| p[2] > 0.0 && !p[2].is_normal()), "no input with a subnormal soft");
    assert!(
        all.iter().any(|p| {
            let s = p[0] * p[1];
            p[2] > 0.0 && edges_coincide(p[2]) && s - s.floor() == 0.5
        }),
        "no input with soft > 0, coinciding edges and fract(s) = 1/2"
    );
}
