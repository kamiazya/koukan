//! Digests of state (FNV-1a, 64 bits), to compare whether two states are the same.
//! [`debug_digest`] digests the `Debug` text of a whole value, so a new field cannot be
//! forgotten; `Debug` prints a float in its shortest round-trip form, so different finite
//! values give different texts. It builds a string, so it is not meant for hot loops.
//!
//! FNV-1a is by Glenn Fowler, Landon Curt Noll and Kiem-Phong Vo.

/// An FNV-1a (64-bit) digest being built.
#[derive(Clone, Copy, Debug)]
pub struct Digest(u64);

impl Digest {
    #[must_use]
    pub const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    /// Mixes in 32 bits, one byte at a time from the lowest.
    #[must_use]
    pub const fn u32(mut self, v: u32) -> Self {
        let mut i = 0;
        while i < 4 {
            self = self.byte(((v >> (i * 8)) & 0xff) as u8);
            i += 1;
        }
        self
    }

    /// Mixes in one byte.
    #[must_use]
    pub const fn byte(self, b: u8) -> Self {
        Self((self.0 ^ b as u64).wrapping_mul(0x0100_0000_01b3))
    }

    /// The 64-bit FNV-1a hash of `bytes`.
    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> u64 {
        bytes.iter().fold(Self::new(), |d, &b| d.byte(b)).finish()
    }

    /// Mixes in the bits of a float (0.0 and -0.0 differ: this digests state, not values).
    #[must_use]
    pub const fn f32(self, v: f32) -> Self {
        self.u32(v.to_bits())
    }

    #[must_use]
    pub const fn finish(self) -> u64 {
        self.0
    }
}

impl Default for Digest {
    fn default() -> Self {
        Self::new()
    }
}

/// The digest of everything `value` prints with `Debug`.
///
/// Each byte of the text is mixed in as a 32-bit word (the byte, then three zero bytes), so the
/// result is not the FNV-1a hash of the text ([`Digest::of_bytes`]).
#[must_use]
pub fn debug_digest(value: &impl std::fmt::Debug) -> u64 {
    format!("{value:?}")
        .bytes()
        .fold(Digest::new(), |d, b| d.u32(u32::from(b)))
        .finish()
}
