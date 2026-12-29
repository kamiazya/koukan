//! `OKLab` and luminance of `kasane` against the matrices of CSS Color 4, which do not come from its code. `kasane` does not
//! have this comparison.
#![expect(
    clippy::excessive_precision,
    clippy::unreadable_literal,
    reason = "the digits as published"
)]

use kasane::f64::{LinearRgb, Oklab, srgb_to_linear};

fn mul(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

// Linear sRGB to XYZ, XYZ to LMS, LMS to OKLab. They go through XYZ and have other digits than the matrices of the crate.
//
// This software includes material copied from or derived from the sample code of CSS Color Module Level 4,
// https://github.com/w3c/csswg-drafts/blob/main/css-color-4/conversions.js (read on 2026-12-28). Copyright (c) W3C®
// (MIT, ERCIM, Keio, Beihang). W3C Software and Document License (LICENSES/W3C-20150513.txt at the root of the
// repository). Changed: three matrices copied and rewritten as Rust constants.
const RGB_TO_XYZ: [[f64; 3]; 3] = [
    [506752.0 / 1228815.0, 87881.0 / 245763.0, 12673.0 / 70218.0],
    [87098.0 / 409605.0, 175762.0 / 245763.0, 12673.0 / 175545.0],
    [7918.0 / 409605.0, 87881.0 / 737289.0, 1001167.0 / 1053270.0],
];
const XYZ_TO_LMS: [[f64; 3]; 3] = [
    [0.8190224379967030, 0.3619062600528904, -0.1288737815209879],
    [0.0329836539323885, 0.9292868615863434, 0.0361446663506424],
    [0.0481771893596242, 0.2642395317527308, 0.6335478284694309],
];
const LMS_TO_LAB: [[f64; 3]; 3] = [
    [0.2104542683093140, 0.7936177747023054, -0.0040720430116193],
    [1.9779985324311684, -2.4285922420485799, 0.4505937096174110],
    [0.0259040424655478, 0.7827717124575296, -0.8086757549230774],
];

#[test]
fn oklab_and_luminance_agree_with_css_color_4() {
    // Every 15th step of each channel
    for i in 0..18 * 18 * 18_u32 {
        let c = [i % 18, i / 18 % 18, i / 324].map(|v| srgb_to_linear(f64::from(v * 15) / 255.0));
        let xyz = mul(RGB_TO_XYZ, c);
        let want = mul(LMS_TO_LAB, mul(XYZ_TO_LMS, xyz).map(f64::cbrt));
        let rgb = LinearRgb {
            r: c[0],
            g: c[1],
            b: c[2],
        };
        let lab = Oklab::from(rgb);
        for (a, b) in [lab.l, lab.a, lab.b].into_iter().zip(want) {
            assert!((a - b).abs() < 1e-7, "{c:?} {a} {b}");
        }
        let back = LinearRgb::from(Oklab {
            l: want[0],
            a: want[1],
            b: want[2],
        });
        for (a, b) in [back.r, back.g, back.b].into_iter().zip(c) {
            assert!((a - b).abs() < 1e-6, "{c:?} {a} {b}");
        }
        // Y of XYZ is the relative luminance; WCAG rounds the weights to four digits
        assert!((rgb.luminance().0 - xyz[1]).abs() < 1e-4);
    }
}
