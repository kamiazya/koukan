//! xoshiro128++ with SplitMix64 seeding, and the free functions `mix64`, `unit_of`,
//! `mix32`, `xorshift32` and `xorshift64`. Generated from a Lean model by koukan-evident;
//! do not edit. The claims about this file, with their evidence, are in manifest.json.
//!
//! Functions on words come first, then the `f32` functions; all are printed from Rust ASTs
//! that evidentc's lowerings prove to return the model's values. The `Rng` type and the
//! free functions at the end, including the one-word forms of the functions that return
//! several words, are fixed text of the generator.

pub mod brush;
pub mod color;
pub mod grading;
pub mod marks;
pub mod pigment;
pub mod pond;
pub mod print;
pub mod sky;
pub mod sumi;
pub mod water;

pub fn xoshiro128pp_next_s0(s0: u32, s1: u32, s3: u32) -> u32 {
    s0 ^ (s3 ^ s1)
}

pub fn xoshiro128pp_next_s1(s0: u32, s1: u32, s2: u32) -> u32 {
    s1 ^ (s2 ^ s0)
}

pub fn xoshiro128pp_next_s2(s0: u32, s1: u32, s2: u32) -> u32 {
    (s2 ^ s0) ^ (s1 << 9u32)
}

pub fn xoshiro128pp_next_s3(s1: u32, s3: u32) -> u32 {
    (s3 ^ s1).rotate_left(11u32)
}

pub fn xorshift32_step(state: u32) -> u32 {
    let mut x = state;
    x = x ^ (x << 13u32);
    x = x ^ (x >> 17u32);
    x = x ^ (x << 5u32);
    x
}

pub fn xorshift64_step(state_lo: u32, state_hi: u32) -> [u32; 2] {
    let a_hi = state_hi ^ ((state_hi << 13u32) ^ (state_lo >> 19u32));
    let a_lo = state_lo ^ (state_lo << 13u32);
    let cse_0 = a_lo ^ ((a_lo >> 7u32) ^ (a_hi << 25u32));
    let cse_1 = a_hi ^ (a_hi >> 7u32);
    [cse_0 ^ (cse_0 << 17u32), cse_1 ^ ((cse_1 << 17u32) ^ (cse_0 >> 15u32))]
}

pub fn xoshiro128pp_output(s0: u32, s3: u32) -> u32 {
    s0.wrapping_add(s3).rotate_left(7u32).wrapping_add(s0)
}

pub fn xoshiro128pp_seed_words(seed_lo: u32, seed_hi: u32) -> [u32; 4] {
    let cse_14 = seed_lo.wrapping_add(2135587861u32);
    let x_hi = seed_hi.wrapping_add(2654435769u32).wrapping_add(if cse_14 < seed_lo { 1u32 } else { 0u32 });
    let x_lo = cse_14;
    let a_hi = x_hi ^ (x_hi >> 30u32);
    let a_lo = x_lo ^ ((x_lo >> 30u32) ^ (x_hi << 2u32));
    let cse_6 = (a_lo << 16u32) >> 16u32;
    let cse_2 = cse_6.wrapping_mul(7396u32);
    let cse_15 = a_lo >> 16u32;
    let cse_7 = cse_15.wrapping_mul(58809u32);
    let b_hi = cse_15.wrapping_mul(7396u32).wrapping_add(cse_2 >> 16u32).wrapping_add(cse_7 >> 16u32).wrapping_add((cse_6.wrapping_mul(58809u32) >> 16u32).wrapping_add((cse_2 << 16u32) >> 16u32).wrapping_add((cse_7 << 16u32) >> 16u32) >> 16u32).wrapping_add(a_hi.wrapping_mul(484763065u32)).wrapping_add(a_lo.wrapping_mul(3210233709u32));
    let b_lo = a_lo.wrapping_mul(484763065u32);
    let c_hi = b_hi ^ (b_hi >> 27u32);
    let c_lo = b_lo ^ ((b_lo >> 27u32) ^ (b_hi << 5u32));
    let cse_16 = seed_lo.wrapping_add(4271175722u32);
    let x2_hi = seed_hi.wrapping_add(1013904242u32).wrapping_add(if cse_16 < seed_lo { 1u32 } else { 0u32 });
    let x2_lo = cse_16;
    let a2_hi = x2_hi ^ (x2_hi >> 30u32);
    let a2_lo = x2_lo ^ ((x2_lo >> 30u32) ^ (x2_hi << 2u32));
    let cse_8 = (a2_lo << 16u32) >> 16u32;
    let cse_3 = cse_8.wrapping_mul(7396u32);
    let cse_17 = a2_lo >> 16u32;
    let cse_9 = cse_17.wrapping_mul(58809u32);
    let b2_hi = cse_17.wrapping_mul(7396u32).wrapping_add(cse_3 >> 16u32).wrapping_add(cse_9 >> 16u32).wrapping_add((cse_8.wrapping_mul(58809u32) >> 16u32).wrapping_add((cse_3 << 16u32) >> 16u32).wrapping_add((cse_9 << 16u32) >> 16u32) >> 16u32).wrapping_add(a2_hi.wrapping_mul(484763065u32)).wrapping_add(a2_lo.wrapping_mul(3210233709u32));
    let b2_lo = a2_lo.wrapping_mul(484763065u32);
    let c2_hi = b2_hi ^ (b2_hi >> 27u32);
    let c2_lo = b2_lo ^ ((b2_lo >> 27u32) ^ (b2_hi << 5u32));
    let cse_10 = (c_lo << 16u32) >> 16u32;
    let cse_4 = cse_10.wrapping_mul(4913u32);
    let cse_18 = c_lo >> 16u32;
    let cse_11 = cse_18.wrapping_mul(4587u32);
    let cse_0 = cse_18.wrapping_mul(4913u32).wrapping_add(cse_4 >> 16u32).wrapping_add(cse_11 >> 16u32).wrapping_add((cse_10.wrapping_mul(4587u32) >> 16u32).wrapping_add((cse_4 << 16u32) >> 16u32).wrapping_add((cse_11 << 16u32) >> 16u32) >> 16u32).wrapping_add(c_hi.wrapping_mul(321982955u32)).wrapping_add(c_lo.wrapping_mul(2496678331u32));
    let cse_12 = (c2_lo << 16u32) >> 16u32;
    let cse_5 = cse_12.wrapping_mul(4913u32);
    let cse_19 = c2_lo >> 16u32;
    let cse_13 = cse_19.wrapping_mul(4587u32);
    let cse_1 = cse_19.wrapping_mul(4913u32).wrapping_add(cse_5 >> 16u32).wrapping_add(cse_13 >> 16u32).wrapping_add((cse_12.wrapping_mul(4587u32) >> 16u32).wrapping_add((cse_5 << 16u32) >> 16u32).wrapping_add((cse_13 << 16u32) >> 16u32) >> 16u32).wrapping_add(c2_hi.wrapping_mul(321982955u32)).wrapping_add(c2_lo.wrapping_mul(2496678331u32));
    let cse_20 = c_lo.wrapping_mul(321982955u32);
    let cse_21 = c2_lo.wrapping_mul(321982955u32);
    [cse_20 ^ ((cse_20 >> 31u32) ^ (cse_0 << 1u32)), cse_0 ^ (cse_0 >> 31u32), cse_21 ^ ((cse_21 >> 31u32) ^ (cse_1 << 1u32)), cse_1 ^ (cse_1 >> 31u32)]
}

pub fn splitmix64_mix(x_lo: u32, x_hi: u32) -> [u32; 2] {
    let a_hi = x_hi ^ (x_hi >> 30u32);
    let a_lo = x_lo ^ ((x_lo >> 30u32) ^ (x_hi << 2u32));
    let cse_3 = (a_lo << 16u32) >> 16u32;
    let cse_1 = cse_3.wrapping_mul(7396u32);
    let cse_7 = a_lo >> 16u32;
    let cse_4 = cse_7.wrapping_mul(58809u32);
    let b_hi = cse_7.wrapping_mul(7396u32).wrapping_add(cse_1 >> 16u32).wrapping_add(cse_4 >> 16u32).wrapping_add((cse_3.wrapping_mul(58809u32) >> 16u32).wrapping_add((cse_1 << 16u32) >> 16u32).wrapping_add((cse_4 << 16u32) >> 16u32) >> 16u32).wrapping_add(a_hi.wrapping_mul(484763065u32)).wrapping_add(a_lo.wrapping_mul(3210233709u32));
    let b_lo = a_lo.wrapping_mul(484763065u32);
    let c_hi = b_hi ^ (b_hi >> 27u32);
    let c_lo = b_lo ^ ((b_lo >> 27u32) ^ (b_hi << 5u32));
    let cse_5 = (c_lo << 16u32) >> 16u32;
    let cse_2 = cse_5.wrapping_mul(4913u32);
    let cse_8 = c_lo >> 16u32;
    let cse_6 = cse_8.wrapping_mul(4587u32);
    let cse_0 = cse_8.wrapping_mul(4913u32).wrapping_add(cse_2 >> 16u32).wrapping_add(cse_6 >> 16u32).wrapping_add((cse_5.wrapping_mul(4587u32) >> 16u32).wrapping_add((cse_2 << 16u32) >> 16u32).wrapping_add((cse_6 << 16u32) >> 16u32) >> 16u32).wrapping_add(c_hi.wrapping_mul(321982955u32)).wrapping_add(c_lo.wrapping_mul(2496678331u32));
    let cse_9 = c_lo.wrapping_mul(321982955u32);
    [cse_9 ^ ((cse_9 >> 31u32) ^ (cse_0 << 1u32)), cse_0 ^ (cse_0 >> 31u32)]
}

pub fn unit_of_numerator(seed_lo: u32, seed_hi: u32) -> u32 {
    let x_hi = seed_hi.wrapping_add(2654435769u32).wrapping_add(if seed_lo.wrapping_add(2135587861u32) < seed_lo { 1u32 } else { 0u32 });
    let x_lo = seed_lo.wrapping_add(2135587861u32);
    let a_hi = x_hi ^ (x_hi >> 30u32);
    let a_lo = x_lo ^ ((x_lo >> 30u32) ^ (x_hi << 2u32));
    let b_hi = (a_lo >> 16u32).wrapping_mul(7396u32).wrapping_add(((a_lo << 16u32) >> 16u32).wrapping_mul(7396u32) >> 16u32).wrapping_add((a_lo >> 16u32).wrapping_mul(58809u32) >> 16u32).wrapping_add((((a_lo << 16u32) >> 16u32).wrapping_mul(58809u32) >> 16u32).wrapping_add((((a_lo << 16u32) >> 16u32).wrapping_mul(7396u32) << 16u32) >> 16u32).wrapping_add(((a_lo >> 16u32).wrapping_mul(58809u32) << 16u32) >> 16u32) >> 16u32).wrapping_add(a_hi.wrapping_mul(484763065u32)).wrapping_add(a_lo.wrapping_mul(3210233709u32));
    let b_lo = a_lo.wrapping_mul(484763065u32);
    let c_hi = b_hi ^ (b_hi >> 27u32);
    let c_lo = b_lo ^ ((b_lo >> 27u32) ^ (b_hi << 5u32));
    let d_hi = (c_lo >> 16u32).wrapping_mul(4913u32).wrapping_add(((c_lo << 16u32) >> 16u32).wrapping_mul(4913u32) >> 16u32).wrapping_add((c_lo >> 16u32).wrapping_mul(4587u32) >> 16u32).wrapping_add((((c_lo << 16u32) >> 16u32).wrapping_mul(4587u32) >> 16u32).wrapping_add((((c_lo << 16u32) >> 16u32).wrapping_mul(4913u32) << 16u32) >> 16u32).wrapping_add(((c_lo >> 16u32).wrapping_mul(4587u32) << 16u32) >> 16u32) >> 16u32).wrapping_add(c_hi.wrapping_mul(321982955u32)).wrapping_add(c_lo.wrapping_mul(2496678331u32));
    (d_hi ^ (d_hi >> 31u32)) >> 16u32
}

pub fn mix32(x: u32) -> u32 {
    let mut z = x.wrapping_add(2654435769u32);
    z = (z ^ (z >> 16u32)).wrapping_mul(2246822507u32);
    z = (z ^ (z >> 13u32)).wrapping_mul(3266489909u32);
    z ^ (z >> 16u32)
}

pub fn xoshiro128pp_unit_f32(u: u32) -> f32 {
    ((u >> 8u32) as f32) * (0.000000059604644775390625)
}

pub fn xoshiro128pp_signed_f32(u: u32) -> f32 {
    ((((u >> 8u32) as f32) * (0.000000059604644775390625)) * (2.)) - (1.)
}

pub fn unit_of_f32(n: u32) -> f32 {
    (n as f32) * (0.0000152587890625)
}

/// The SplitMix64 increment (the golden ratio times 2^64).
pub const GOLDEN: u64 = 0x9e3779b97f4a7c15;
/// The first multiplier of the SplitMix64 finalizer.
pub const MIX: u64 = 0xbf58476d1ce4e5b9;

/// A sequence of pseudo-random numbers (xoshiro128++), determined by its seed.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u32; 4],
}

impl Rng {
    /// The sequence of `seed`: two SplitMix64 outputs from `seed`, split into four words.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            s: xoshiro128pp_seed_words(seed as u32, (seed >> 32) as u32),
        }
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> [u32; 4] {
        self.s
    }

    /// The next 32 bits.
    pub fn next_u32(&mut self) -> u32 {
        let [s0, s1, s2, s3] = self.s;
        self.s = [
            xoshiro128pp_next_s0(s0, s1, s3),
            xoshiro128pp_next_s1(s0, s1, s2),
            xoshiro128pp_next_s2(s0, s1, s2),
            xoshiro128pp_next_s3(s1, s3),
        ];
        xoshiro128pp_output(s0, s3)
    }

    /// In [0, 1): the top 24 bits of `next_u32` times 2^-24 (exact).
    pub fn next_f32(&mut self) -> f32 {
        xoshiro128pp_unit_f32(self.next_u32())
    }

    /// In [-1, 1): `next_f32() * 2 - 1` (exact).
    pub fn signed(&mut self) -> f32 {
        xoshiro128pp_signed_f32(self.next_u32())
    }
}

/// The SplitMix64 finalizer.
#[must_use]
pub fn mix64(v: u64) -> u64 {
    let [lo, hi] = splitmix64_mix(v as u32, (v >> 32) as u32);
    u64::from(lo) | (u64::from(hi) << 32)
}

/// In [0, 1), determined by `key`: the top 16 bits of `mix64(key + GOLDEN)` times 2^-16.
#[must_use]
pub fn unit_of(key: u64) -> f32 {
    unit_of_f32(unit_of_numerator(key as u32, (key >> 32) as u32))
}

/// One xorshift32 step (13, 17, 5): stores the new state and returns it.
pub fn xorshift32(state: &mut u32) -> u32 {
    *state = xorshift32_step(*state);
    *state
}

/// One xorshift64 step (13, 7, 17): stores the new state and returns it.
pub fn xorshift64(state: &mut u64) -> u64 {
    let [lo, hi] = xorshift64_step(*state as u32, (*state >> 32) as u32);
    *state = u64::from(lo) | (u64::from(hi) << 32);
    *state
}

/// State word 0 of the seed (seed_lo, seed_hi); the four words at once: `xoshiro128pp_seed_words`.
#[must_use]
pub fn xoshiro128pp_seed_s0(seed_lo: u32, seed_hi: u32) -> u32 {
    xoshiro128pp_seed_words(seed_lo, seed_hi)[0]
}

/// State word 1 of the seed.
#[must_use]
pub fn xoshiro128pp_seed_s1(seed_lo: u32, seed_hi: u32) -> u32 {
    xoshiro128pp_seed_words(seed_lo, seed_hi)[1]
}

/// State word 2 of the seed.
#[must_use]
pub fn xoshiro128pp_seed_s2(seed_lo: u32, seed_hi: u32) -> u32 {
    xoshiro128pp_seed_words(seed_lo, seed_hi)[2]
}

/// State word 3 of the seed.
#[must_use]
pub fn xoshiro128pp_seed_s3(seed_lo: u32, seed_hi: u32) -> u32 {
    xoshiro128pp_seed_words(seed_lo, seed_hi)[3]
}

/// The low word of `mix64` of (x_lo, x_hi); both words at once: `splitmix64_mix`.
#[must_use]
pub fn splitmix64_mix_lo(x_lo: u32, x_hi: u32) -> u32 {
    splitmix64_mix(x_lo, x_hi)[0]
}

/// The high word of `mix64` of (x_lo, x_hi).
#[must_use]
pub fn splitmix64_mix_hi(x_lo: u32, x_hi: u32) -> u32 {
    splitmix64_mix(x_lo, x_hi)[1]
}

/// The low word of one xorshift64 step; both words at once: `xorshift64_step`.
#[must_use]
pub fn xorshift64_lo(state_lo: u32, state_hi: u32) -> u32 {
    xorshift64_step(state_lo, state_hi)[0]
}

/// The high word of one xorshift64 step.
#[must_use]
pub fn xorshift64_hi(state_lo: u32, state_hi: u32) -> u32 {
    xorshift64_step(state_lo, state_hi)[1]
}
