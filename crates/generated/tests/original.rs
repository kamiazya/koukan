//! Compares the generated module with the reference implementation (`koukan_util::rng`,
//! a path dev-dependency) and with the vectors that the Lean model prints
//! (`lake exe generate vectors`). Written by hand.
//!
//! Run with `cargo test --release` (the large loops are slow without optimization).
//!
//! The uses of `black_box` on the reference keep a comparison at run time where the compiler
//! would otherwise prove both sides equal and remove it.

use koukan_evident_rng as generated;
use koukan_util::rng as reference;
use std::hint::black_box;

/// SplitMix64 from `seed`, used only to spread test inputs (written here so that the inputs
/// do not depend on either implementation under test).
fn spread(seed: u64, count: usize) -> Vec<u64> {
    let mut s = seed;
    (0..count)
        .map(|_| {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        })
        .collect()
}

const GOLDEN: u64 = 0x9e37_79b9_7f4a_7c15;

/// The edge seeds: 0, 1, 42, u64::MAX, 2^63, 2^32 - 1, 2^32, and the two seeds for which
/// one of the SplitMix64 inputs is 0 (so one half of the state comes from mix64(0) = 0).
const EDGE_SEEDS: [u64; 9] = [
    0,
    1,
    42,
    u64::MAX,
    1 << 63,
    0xffff_ffff,
    1 << 32,
    0u64.wrapping_sub(GOLDEN),
    0u64.wrapping_sub(GOLDEN.wrapping_mul(2)),
];

/// Runs `calls` calls on both implementations from `seed`, cycling next_u32, next_f32 and
/// signed, and compares every result (f32 by bits) and the state after every call.
/// Returns the number of compared values.
fn compare_sequence(seed: u64, calls: usize) -> usize {
    let mut g = generated::Rng::new(seed);
    let mut r = reference::Rng::new(seed);
    assert_eq!(g.state(), r.state(), "state after seeding, seed {seed:#x}");
    for i in 0..calls {
        match i % 3 {
            0 => assert_eq!(g.next_u32(), r.next_u32(), "next_u32, seed {seed:#x}, call {i}"),
            1 => assert_eq!(g.next_f32().to_bits(), r.next_f32().to_bits(), "next_f32, seed {seed:#x}, call {i}"),
            _ => assert_eq!(g.signed().to_bits(), r.signed().to_bits(), "signed, seed {seed:#x}, call {i}"),
        }
        assert_eq!(g.state(), r.state(), "state, seed {seed:#x}, call {i}");
    }
    calls + 1
}

#[test]
fn sequences_equal_reference_on_edge_seeds() {
    for seed in EDGE_SEEDS {
        compare_sequence(seed, 3000);
    }
}

#[test]
fn sequences_equal_reference_on_many_seeds() {
    let seeds = spread(0x6b6f_756b_616e, 100_000);
    let n: usize = seeds.iter().map(|&s| compare_sequence(s, 1000)).sum();
    println!("compared {n} values on {} seeds", seeds.len());
}

#[test]
fn free_functions_equal_reference() {
    let inputs = spread(0x5eed, 1 << 20);
    for &v in inputs.iter().chain(EDGE_SEEDS.iter()) {
        assert_eq!(generated::mix64(v), reference::mix64(v), "mix64 {v:#x}");
        assert_eq!(generated::unit_of(v).to_bits(), reference::unit_of(v).to_bits(), "unit_of {v:#x}");
        let w = v as u32;
        assert_eq!(generated::mix32(w), black_box(reference::mix32 as fn(u32) -> u32)(w), "mix32 {w:#x}");
        let (mut a, mut b) = (w, w);
        assert_eq!(generated::xorshift32(&mut a), black_box(reference::xorshift32 as fn(&mut u32) -> u32)(&mut b), "xorshift32 {w:#x}");
        assert_eq!(a, b);
        let (mut a, mut b) = (v, v);
        assert_eq!(generated::xorshift64(&mut a), reference::xorshift64(&mut b), "xorshift64 {v:#x}");
        assert_eq!(a, b);
        // The one-word forms of the functions that return several words.
        let (lo, hi) = (v as u32, (v >> 32) as u32);
        let m = reference::mix64(v);
        assert_eq!([generated::splitmix64_mix_lo(lo, hi), generated::splitmix64_mix_hi(lo, hi)],
            [m as u32, (m >> 32) as u32], "splitmix64_mix_lo/_hi {v:#x}");
        let x = { let mut s = v; reference::xorshift64(&mut s) };
        assert_eq!([generated::xorshift64_lo(lo, hi), generated::xorshift64_hi(lo, hi)],
            [x as u32, (x >> 32) as u32], "xorshift64_lo/_hi {v:#x}");
        assert_eq!(
            [generated::xoshiro128pp_seed_s0(lo, hi), generated::xoshiro128pp_seed_s1(lo, hi),
                generated::xoshiro128pp_seed_s2(lo, hi), generated::xoshiro128pp_seed_s3(lo, hi)],
            reference::Rng::new(v).state(), "xoshiro128pp_seed_s0 .. _s3 {v:#x}");
    }
    assert_eq!(generated::GOLDEN, reference::GOLDEN);
    assert_eq!(generated::MIX, reference::MIX);
}

/// The f32 tails on every value of `u >> 8` (and of `n` for unit_of), against the
/// expressions of the reference implementation, by bits.
#[test]
fn f32_tails_exhaustive() {
    let tails = |u: u32| {
        let unit = (u >> 8) as f32 * (1.0 / 16_777_216.0);
        [unit, unit * 2.0 - 1.0]
    };
    for v in 0u32..(1 << 24) {
        let u = (v << 8) | (v.wrapping_mul(0x9e37_79b9) >> 24);
        let [unit, signed] = black_box(tails as fn(u32) -> [f32; 2])(u);
        assert_eq!(generated::xoshiro128pp_unit_f32(u).to_bits(), unit.to_bits(), "unit {u:#x}");
        assert_eq!(generated::xoshiro128pp_signed_f32(u).to_bits(), signed.to_bits(), "signed {u:#x}");
    }
    for n in 0u32..(1 << 16) {
        let expected = f32::from(n as u16) / 65_536.0;
        assert_eq!(generated::unit_of_f32(n).to_bits(), expected.to_bits(), "unit_of_f32 {n}");
    }
}

/// The vectors that the Lean model prints, against the reference and the generated module.
#[test]
fn lean_model_vectors_equal_reference() {
    let text = include_str!("vectors.txt");
    let mut counts = [0usize; 6];
    for line in text.lines() {
        let mut parts = line.split(' ');
        let kind = parts.next().unwrap();
        let nums: Vec<u64> = parts.map(|p| p.parse().unwrap()).collect();
        match kind {
            "rng" => {
                let seed = nums[0];
                let mut r = reference::Rng::new(seed);
                let mut g = generated::Rng::new(seed);
                let state: Vec<u64> = r.state().iter().map(|&w| u64::from(w)).collect();
                assert_eq!(&nums[1..5], &state[..], "model state, seed {seed:#x}");
                for (k, &want) in nums[5..].iter().enumerate() {
                    assert_eq!(u64::from(r.next_u32()), want, "model output {k}, seed {seed:#x}");
                    assert_eq!(u64::from(g.next_u32()), want, "generated output {k}, seed {seed:#x}");
                }
                counts[0] += 1;
            }
            "mix64" => {
                assert_eq!(reference::mix64(nums[0]), nums[1], "model mix64 {:#x}", nums[0]);
                counts[1] += 1;
            }
            "unit_of" => {
                let want = nums[1] as f32 / 65_536.0;
                assert_eq!(reference::unit_of(nums[0]).to_bits(), want.to_bits(), "model unit_of {:#x}", nums[0]);
                counts[2] += 1;
            }
            "mix32" => {
                assert_eq!(u64::from(reference::mix32(nums[0] as u32)), nums[1]);
                counts[3] += 1;
            }
            "xorshift32" => {
                let mut x = nums[0] as u32;
                assert_eq!(u64::from(reference::xorshift32(&mut x)), nums[1]);
                counts[4] += 1;
            }
            "xorshift64" => {
                let mut x = nums[0];
                assert_eq!(reference::xorshift64(&mut x), nums[1]);
                counts[5] += 1;
            }
            other => panic!("unknown vector kind {other}"),
        }
    }
    println!("model vectors: {counts:?}");
    assert!(counts.iter().all(|&c| c > 0));
}
