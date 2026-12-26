//! Pseudo-random numbers determined by a seed (`xoshiro128++`, seeded by `SplitMix64`). No
//! dependencies, and the same sequence in every environment. Not for cryptography.
//!
//! The algorithms are not original to this crate:
//!
//! - `xoshiro128++`: David Blackman and Sebastiano Vigna, <https://prng.di.unimi.it/>
//! - `SplitMix64`: Guy L. Steele Jr., Doug Lea and Christine H. Flood, "Fast splittable
//!   pseudorandom number generators" (2014), with the constants of Vigna's `splitmix64.c`
//! - `xorshift`: George Marsaglia, "Xorshift RNGs" (2003)
//! - [`mix32`]: the 32-bit finalizer of `MurmurHash3` by Austin Appleby, after adding a constant

/// The same functions in WGSL (`xoshiro128pp_seed`, `xoshiro128pp_next_u32`, `splitmix64_mix`, `mix32` and others).
/// A 64-bit value is passed as two `u32`. It is one module without imports; put it in front of your shader. The same
/// seed gives the same words as [`Rng`].
pub const WGSL: &str = include_str!("../shaders/rng.wgsl");

/// A sequence of pseudo-random numbers.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u32; 4],
}

impl Rng {
    /// The sequence of `seed`. The same seed gives the same sequence.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut z = seed;
        let mut next = || {
            z = z.wrapping_add(GOLDEN);
            mix64(z)
        };
        let (a, b) = (next(), next());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "splits the word into its high and low 32 bits"
        )]
        let s = [a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32];
        // The all-zero state would give only zeros. No seed leads to it; this is a safeguard
        Self {
            s: if s == [0; 4] { [1, 0, 0, 0] } else { s },
        }
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> [u32; 4] {
        self.s
    }

    /// The next 32 bits.
    pub fn next_u32(&mut self) -> u32 {
        let [s0, s1, s2, s3] = &mut self.s;
        let out = s0.wrapping_add(*s3).rotate_left(7).wrapping_add(*s0);
        let t = *s1 << 9;
        *s2 ^= *s0;
        *s3 ^= *s1;
        *s1 ^= *s2;
        *s0 ^= *s3;
        *s2 ^= t;
        *s3 = s3.rotate_left(11);
        out
    }

    /// At least 0 and below 1 (the top 24 bits, which fit the significand of an f32).
    pub fn next_f32(&mut self) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "24 bits fit an f32 exactly")]
        let v = (self.next_u32() >> 8) as f32;
        v * (1.0 / 16_777_216.0)
    }

    /// At least -1 and below 1.
    pub fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// True or false, evenly.
    pub fn next_bool(&mut self) -> bool {
        self.next_u32() >> 31 != 0
    }

    /// An index into a slice of length `len` (0 if it is empty).
    pub fn index(&mut self, len: usize) -> usize {
        usize::try_from(self.next_int(u32::try_from(len).unwrap_or(u32::MAX))).unwrap_or(0)
    }

    /// At least 0 and below `until`, without bias (values that would bias it are redrawn).
    pub fn next_int(&mut self, until: u32) -> u32 {
        if until <= 1 {
            return 0;
        }
        // uses only the values below a multiple of `until`, so that the remainder is not biased
        let zone = u32::MAX - (u32::MAX % until + 1) % until;
        loop {
            let v = self.next_u32();
            if v <= zone {
                return v % until;
            }
        }
    }

    /// A double at least 0 and below 1 (53 bits).
    pub fn next_f64(&mut self) -> f64 {
        let hi = u64::from(self.next_u32() >> 6);
        let lo = u64::from(self.next_u32() >> 5);
        #[expect(clippy::cast_precision_loss, reason = "53 bits fit an f64 exactly")]
        let v = ((hi << 27) + lo) as f64;
        v / 9_007_199_254_740_992.0
    }
}

/// A number at least 0 and below 1 determined by `key` (one step of `SplitMix64`), for a fixed value
/// per index without keeping a sequence.
#[must_use]
pub fn unit_of(key: u64) -> f32 {
    let z = mix64(key.wrapping_add(GOLDEN));
    f32::from(u16::try_from(z >> 48).unwrap_or(0)) / 65_536.0
}

/// The increment of `SplitMix64` (2^64 divided by the golden ratio). Also a multiplier for
/// scattering indices.
pub const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
/// The first multiplier of the `SplitMix64` finalizer (also for scattering indices); the second
/// follows.
pub const MIX: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_2: u64 = 0x94D0_49BB_1331_11EB;

/// The `SplitMix64` finalizer, which scatters 64 bits. The caller adds [`GOLDEN`].
#[must_use]
pub const fn mix64(v: u64) -> u64 {
    let mut z = v;
    z = (z ^ (z >> 30)).wrapping_mul(MIX);
    z = (z ^ (z >> 27)).wrapping_mul(MIX_2);
    z ^ (z >> 31)
}

/// Scatters a 32-bit index: adds a constant, then applies the 32-bit finalizer of `MurmurHash3`.
#[must_use]
pub const fn mix32(x: u32) -> u32 {
    let mut z = x.wrapping_add(0x9e37_79b9);
    z = (z ^ (z >> 16)).wrapping_mul(0x85eb_ca6b);
    z = (z ^ (z >> 13)).wrapping_mul(0xc2b2_ae35);
    z ^ (z >> 16)
}

/// One step of xorshift32 (13, 17, 5). For existing sequences; new code should use [`Rng`].
pub fn xorshift32(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

/// One step of xorshift64 (13, 7, 17). For existing sequences; new code should use [`Rng`].
pub fn xorshift64(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}
