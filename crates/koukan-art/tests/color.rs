//! `koukan_art::color` follows a shader. It calls `koukan-color`, but for the way to `OKLab`, which has its own formula.
//! The two must not drift apart.

use koukan_art::color;
use koukan_color::{Srgb8, f32::LinearRgb, f32::Oklab};

/// Every third value of each channel: the same bits for luma and the way back from `OKLab`. The way there differs a
/// little, because the shader has no cube root and takes `pow(x, 1.0 / 3.0)`.
#[test]
fn the_formulas_of_koukan_art() {
    let steps = || (0..=255u8).step_by(3);
    let mut largest = 0.0f32;
    for [r, g, b] in steps().flat_map(|r| steps().flat_map(move |g| steps().map(move |b| [r, g, b]))) {
        let linear = LinearRgb::from(Srgb8 { r, g, b });
        let rgb = [linear.r, linear.g, linear.b];
        assert_eq!(
            color::luma(rgb).to_bits(),
            linear.luminance().0.to_bits(),
            "{r} {g} {b}"
        );

        let [l, a, b] = color::oklab(rgb);
        let exact = Oklab::from(linear);
        largest = [l - exact.l, a - exact.a, b - exact.b]
            .iter()
            .fold(largest, |m, d| m.max(d.abs()));

        // The shader has no negative light
        let back = LinearRgb::from(Oklab { l, a, b });
        assert_eq!(
            color::from_oklab([l, a, b]).map(f32::to_bits),
            [back.r, back.g, back.b].map(|v| v.max(0.0).to_bits()),
            "{rgb:?}"
        );
    }
    println!("oklab: largest difference {largest:e}");
    assert!(largest <= 3e-7, "{largest:e}");
}
