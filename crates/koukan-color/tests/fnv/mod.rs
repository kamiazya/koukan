//! FNV-1a (64 bits), for the grid of colours in the vectors. `examples/vectors.rs` uses this file too.

pub const START: u64 = 0xcbf2_9ce4_8422_2325;

/// Mixes a packed colour into the hash, high byte first.
pub fn mix(hash: u64, argb: u32) -> u64 {
    argb.to_be_bytes()
        .iter()
        .fold(hash, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}
