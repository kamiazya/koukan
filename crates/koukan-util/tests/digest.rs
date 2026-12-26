//! The published test vectors of 64-bit FNV-1a, and the difference between the two zeros.

use koukan_util::digest::{Digest, debug_digest};

#[test]
fn bytes_match_the_published_vectors() {
    assert_eq!(Digest::of_bytes(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(Digest::of_bytes(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(Digest::of_bytes(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn words_are_mixed_from_the_lowest_byte() {
    let word = Digest::new().u32(u32::from_le_bytes(*b"foob")).finish();
    assert_eq!(word, Digest::of_bytes(b"foob"));
}

#[test]
fn a_debug_digest_is_not_the_hash_of_the_text() {
    assert_eq!(debug_digest(&7), Digest::of_bytes(b"7\0\0\0"));
    assert_ne!(debug_digest(&7), Digest::of_bytes(b"7"));
}

#[test]
fn state_that_differs_only_in_bits_differs() {
    assert_ne!(Digest::new().f32(0.0).finish(), Digest::new().f32(-0.0).finish());
    assert_ne!(debug_digest(&(1, 0.1_f32)), debug_digest(&(1, 0.1_f32.next_up())));
    assert_eq!(debug_digest(&(1, 0.1_f32)), debug_digest(&(1, 0.1_f32)));
}
