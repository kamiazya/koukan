//! The shaders have the digits of the Rust, which `independent.rs` tests, and the curve those of IEC 61966-2-1. This compares
//! only the digits, not how a formula uses them: that takes a GPU (`koukan-gpu-check`).

use koukan_color::wgsl::{FROM_OKLAB, LINEAR_TO_SRGB, LUMA, OKLAB, SRGB_TO_LINEAR};

/// The numbers with at least `places` decimal places, in their order.
fn numbers(text: &str, places: usize) -> Vec<&str> {
    let words = text.split(|c: char| !c.is_ascii_digit() && c != '.');
    words
        .filter(|n| n.split_once('.').is_some_and(|(_, d)| d.len() >= places))
        .collect()
}

/// The numbers of the Rust from `start` to the next `end`.
fn rust(start: &str, end: &str, places: usize) -> Vec<&'static str> {
    let source = include_str!("../src/lib.rs");
    let from = source.split_once(start).unwrap().1;
    numbers(from.split_once(end).unwrap().0, places)
}

#[test]
fn the_shaders_have_the_digits_of_the_rust() {
    let matrix = |name: &str| rust(&format!("const {name}: [Row; 3] = ["), "];", 10);
    let [to_lms, to_lab, from_lab, to_rgb] = ["RGB_TO_LMS", "LMS_TO_LAB", "LAB_TO_LMS", "LMS_TO_RGB"].map(matrix);
    assert_eq!([to_lms.len(), to_lab.len(), from_lab.len(), to_rgb.len()], [9, 9, 6, 9]);
    assert_eq!(numbers(OKLAB, 10), [to_lms, to_lab].concat());
    assert_eq!(numbers(FROM_OKLAB, 10), [from_lab, to_rgb].concat());
    assert_eq!(numbers(LUMA, 1), rust("pub fn luminance(self)", "}", 1));
    for (shader, standard) in [
        (SRGB_TO_LINEAR, vec!["0.04045", "0.055", "1.055", "2.4", "12.92"]),
        (LINEAR_TO_SRGB, vec!["0.0031308", "0.055", "1.055", "2.4", "12.92"]),
    ] {
        let mut found = numbers(shader, 1);
        found.retain(|n| !["0.0", "1.0"].contains(n));
        found.sort_by_key(|n| standard.iter().position(|s| s == n));
        found.dedup();
        assert_eq!(found, standard);
    }
}
