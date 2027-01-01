//! Seeded pseudo-random numbers: independent reference values, the recorded vectors, and
//! properties.
#![cfg_attr(
    feature = "rng",
    expect(clippy::float_cmp, reason = "exact values are the point of these tests")
)]
#![cfg(feature = "rng")]

use koukan_util::rng::{Rng, mix32, mix64, unit_of, xorshift32, xorshift64};
use proptest::prelude::*;

// The answers of an independent Python implementation of xoshiro128++ and SplitMix64
#[test]
fn the_numbers_match_the_reference() {
    let mut r = Rng::new(42);
    let first: Vec<u32> = (0..4).map(|_| r.next_u32()).collect();
    assert_eq!(first, [2_643_743_425, 1_762_251_840, 1_632_151_183, 1_417_845_339]);
    assert_eq!(r.state(), [3_961_340_651, 227_163_567, 3_295_419_526, 2_811_696_203]);
}

/// `test-vectors/rng.txt` at the root of the repository: 210 inputs per function (edge seeds and
/// spread seeds), recorded from an independent model of the same functions (the Lean model of
/// koukan up to commit edc6370).
/// `rng SEED S0 S1 S2 S3 OUT...` is the state after seeding and the next 16 outputs of
/// `next_u32`; `unit_of K N` means `unit_of(K) = N / 65536`.
#[test]
fn the_recorded_vectors_hold() {
    let mut counts = [0usize; 6];
    for line in include_str!("../../../test-vectors/rng.txt").lines() {
        let mut parts = line.split(' ');
        let kind = parts.next().unwrap();
        let nums: Vec<u64> = parts.map(|p| p.parse().unwrap()).collect();
        match kind {
            "rng" => {
                let seed = nums[0];
                let mut r = Rng::new(seed);
                let state: Vec<u64> = r.state().iter().map(|&w| u64::from(w)).collect();
                assert_eq!(&nums[1..5], &state[..], "state, seed {seed:#x}");
                for (k, &want) in nums[5..].iter().enumerate() {
                    assert_eq!(u64::from(r.next_u32()), want, "output {k}, seed {seed:#x}");
                }
                counts[0] += 1;
            }
            "mix64" => {
                assert_eq!(mix64(nums[0]), nums[1], "mix64 {:#x}", nums[0]);
                counts[1] += 1;
            }
            "unit_of" => {
                #[expect(clippy::cast_precision_loss, reason = "N < 2^16")]
                let want = nums[1] as f32 / 65_536.0;
                assert_eq!(unit_of(nums[0]).to_bits(), want.to_bits(), "unit_of {:#x}", nums[0]);
                counts[2] += 1;
            }
            "mix32" => {
                assert_eq!(u64::from(mix32(u32::try_from(nums[0]).unwrap())), nums[1]);
                counts[3] += 1;
            }
            "xorshift32" => {
                let mut x = u32::try_from(nums[0]).unwrap();
                assert_eq!(u64::from(xorshift32(&mut x)), nums[1]);
                counts[4] += 1;
            }
            "xorshift64" => {
                let mut x = nums[0];
                assert_eq!(xorshift64(&mut x), nums[1]);
                counts[5] += 1;
            }
            other => panic!("unknown vector kind {other}"),
        }
    }
    assert_eq!(counts, [210; 6]);
}

/// An `f32` is exactly the top 24 bits of the next word over 2^24, so below 1, and `signed` is exactly 2 of it less 1.
/// Tried on 2^24 words of the generator, not on every value.
#[test]
fn an_f32_is_the_top_bits_exactly() {
    let mut r = Rng::new(3);
    for _ in 0..1 << 24 {
        let (mut unit, mut signed) = (r.clone(), r.clone());
        let want = f64::from(r.next_u32() >> 8) / 16_777_216.0;
        assert_eq!(f64::from(unit.next_f32()), want);
        assert_eq!(f64::from(signed.signed()), 2.0 * want - 1.0);
    }
}

#[test]
fn numbers_are_spread_evenly() {
    let mut r = Rng::new(7);
    let mut bins = [0u32; 10];
    let mut heads = 0;
    for _ in 0..100_000 {
        let v = r.next_f32();
        assert!((0.0..1.0).contains(&v), "{v}");
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "v in [0, 1)")]
        let bin = (v * 10.0) as usize;
        bins[bin] += 1;
        let s = r.signed();
        assert!((-1.0..1.0).contains(&s), "{s}");
        heads += u32::from(r.next_bool());
    }
    for b in bins {
        assert!((9_000..11_000).contains(&b), "{bins:?}");
    }
    assert!((48_000..52_000).contains(&heads), "{heads}");
}

#[test]
fn ints_and_doubles_stay_in_range_and_spread() {
    let mut r = Rng::new(3);
    let mut seen = [0u32; 7];
    for _ in 0..7_000 {
        let v = r.next_int(7);
        seen[v as usize] += 1;
        assert!((0.0..1.0).contains(&r.next_f64()));
    }
    assert!(seen.iter().all(|n| (800..1_200).contains(n)), "{seen:?}");
    assert_eq!((r.next_int(1), r.next_int(0), r.index(0)), (0, 0, 0));
}

// The formulas written out with `u64` and `u32` operators, as their authors publish them
#[test]
fn the_mixing_functions_match_their_formulas() {
    for x in [0u64, 1, 42, 0x0123_4567_89AB_CDEF, u64::MAX] {
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        assert_eq!(mix64(x), z ^ (z >> 31));
        assert!((0.0..1.0).contains(&unit_of(x)));
    }
    // SplitMix64 from seed 0 (the first output of the reference implementation)
    assert_eq!(mix64(0x9E37_79B9_7F4A_7C15), 0xE220_A839_7B1D_CDAF);
    // Marsaglia's xorshift32 from 1
    let mut s = 1;
    assert_eq!(xorshift32(&mut s), 270_369);
    let mut s = 1u64;
    assert_eq!(xorshift64(&mut s), 1_082_269_761);
    assert_ne!(mix32(0), mix32(1));
}

proptest! {
    #[test]
    fn any_seed_gives_numbers_that_change(seed in any::<u64>()) {
        let mut r = Rng::new(seed);
        let first = r.next_u32();
        prop_assert!((0..64).any(|_| r.next_u32() != first));
    }
}
