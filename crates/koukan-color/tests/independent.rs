//! Values that do not come from this code: the matrices of CSS Color 4, the contrasts of WCAG, pictures counted by hand,
//! and what the documentation says about ends and about numbers that are not finite.
#![expect(
    clippy::excessive_precision,
    clippy::unreadable_literal,
    reason = "the digits as published"
)]
#![expect(clippy::float_cmp, reason = "exact results")]

use koukan_color::{
    Srgb8, f32 as single,
    f64::{Degrees, LinearRgb, Luminance, Oklab, Oklch, linear_to_srgb, srgb_to_linear},
    hue::{ChromaticRange, HueHistogram, MainHue, MainHueOptions},
};
use std::num::NonZeroU16;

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

// The same colours in f32, within the tolerance of SPEC.md
#[test]
fn f32_is_near_f64() {
    for i in 0..18 * 18 * 18_u32 {
        let [r, g, b] = [i % 18, i / 18 % 18, i / 324].map(|v| u8::try_from(v * 15).unwrap());
        let color = Srgb8 { r, g, b };
        let (near, want) = (single::Oklab::from(color), Oklab::from(color));
        for (a, b) in [(near.l, want.l), (near.a, want.a), (near.b, want.b)] {
            assert!((f64::from(a) - b).abs() < 1e-6, "{color:?} {a} {b}");
        }
    }
}

// The formulas of IEC 61966-2-1 on both sides of the two ends of the straight part
#[test]
fn the_transfer_of_srgb() {
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
    near(srgb_to_linear(0.0404), 0.0404 / 12.92);
    near(srgb_to_linear(0.0405), (0.0955_f64 / 1.055).powf(2.4));
    near(linear_to_srgb(0.0031), 0.0031 * 12.92);
    near(linear_to_srgb(0.0032), 1.055 * 0.0032_f64.powf(1.0 / 2.4) - 0.055);
}

// Black on white is 21; the lightest greys on white with a contrast of 4.5 and of 3, which guides to WCAG name
#[test]
fn contrasts_of_wcag() {
    let on_white = |grey: u32| {
        LinearRgb::from(Srgb8::from_argb(grey))
            .luminance()
            .contrast_ratio(Luminance(1.0))
    };
    assert!((on_white(0x00_0000) - 21.0).abs() < 1e-12);
    assert!(on_white(0x76_7676) >= 4.5 && on_white(0x77_7777) < 4.5);
    assert!(on_white(0x94_9494) >= 3.0 && on_white(0x95_9595) < 3.0);
}

#[test]
fn distances_by_hand() {
    let [black, white] = [0, 255].map(|v| Oklab::from(Srgb8 { r: v, g: v, b: v }));
    assert!((black.distance(white) - 1.0).abs() < 1e-7);
    let [one, two] = [(0.5, 0.1, -0.2), (0.7, 0.4, 0.4)].map(|(l, a, b)| Oklab { l, a, b });
    assert!((one.distance(two) - 0.7).abs() < 1e-12); // 0.2, 0.3, 0.6
    assert_eq!(one.distance(two), two.distance(one));
}

#[test]
fn channels_keep_their_places() {
    let color = Srgb8::from_argb(0x0012_3456);
    assert_eq!(
        color,
        Srgb8 {
            r: 0x12,
            g: 0x34,
            b: 0x56
        }
    );
    assert_eq!(color.to_argb(), 0xff12_3456);
}

#[test]
fn hues_are_below_a_full_turn() {
    let hue = |a, b| Oklch::from(Oklab { l: 0.5, a, b }).h.0;
    for (a, b, want) in [
        (1.0, -1e-20, 0.0),
        (1.0, 1e-20, 0.0),
        (0.0, -1.0, 270.0),
        (0.0, 1.0, 90.0),
        (-1.0, 0.0, 180.0),
    ] {
        assert!((hue(a, b) - want).abs() < 1e-12, "{a} {b}");
    }
    assert!(
        single::Oklch::from(single::Oklab {
            l: 0.5,
            a: 1.0,
            b: -1e-9
        })
        .h
        .0 < 360.0
    );
}

// Turns, also negative ones, do not change the colour, and the angle is kept as it was given
#[test]
fn any_finite_hue_is_an_angle() {
    let at = |h| Oklch {
        l: 0.6,
        c: 0.4,
        h: Degrees(h),
    };
    for h in (0..360).step_by(15).map(f64::from) {
        for turned in [h - 720.0, h - 360.0, h + 360.0, h + 3600.0] {
            let (one, other) = (at(h), at(turned));
            assert!(Oklab::from(one).distance(Oklab::from(other)) < 1e-12, "{h} {turned}");
            assert_eq!(one.to_srgb8(), other.to_srgb8(), "{h} {turned}");
            assert_eq!(other.to_gamut().h, Degrees(turned));
        }
    }
    // The type compares numbers, not hues
    assert_ne!(Degrees(0.0), Degrees(360.0));
}

// The hue of a grey has no meaning, but it is a number, and it does not show
#[test]
fn greys_have_a_hue_without_meaning() {
    for v in 0..=255 {
        let color = Srgb8 { r: v, g: v, b: v };
        let grey = Oklch::from(color);
        assert!(grey.c < 1e-6 && (0.0..360.0).contains(&grey.h.0), "{grey:?}");
        for h in [0.0, 90.0, 264.0] {
            assert_eq!(Oklch { h: Degrees(h), ..grey }.to_srgb8(), color);
        }
        let grey = single::Oklch::from(color);
        assert!(grey.c < 1e-6 && (0.0..360.0).contains(&grey.h.0), "{grey:?}");
    }
    assert_eq!(Oklch::from(Oklab { l: 0.5, a: 0.0, b: 0.0 }).h, Degrees(0.0));
    // The colours next to a grey, one of which has the least chroma of all others, are far from that limit
    for v in 0..255 {
        for bits in 1..7 {
            let [r, g, b] = [1, 2, 4].map(|bit| v + u8::from(bits & bit != 0));
            let color = Srgb8 { r, g, b };
            assert!(
                Oklch::from(color).c > 1.05e-3 && single::Oklch::from(color).c > 1.05e-3,
                "{color:?}"
            );
        }
    }
}

// Without a hue: grey in the gamut, on the screen, and everywhere with a chroma of 0. A NaN in `a` or `b` shows in the
// chroma, and the hue is 0
#[test]
fn hues_that_are_not_finite() {
    for bad in NOT_FINITE {
        for c in [0.0, -0.0, 0.1] {
            let color = Oklch {
                l: 0.6,
                c,
                h: Degrees(bad),
            };
            let grey = Oklch {
                l: 0.6,
                c: 0.0,
                h: Degrees(0.0),
            };
            assert_eq!(color.to_gamut(), grey);
            assert_eq!(color.to_srgb8(), grey.to_srgb8());
            let (lab, rgb) = (Oklab::from(color), LinearRgb::from(color));
            if c == 0.0 {
                assert_eq!((lab, rgb), (grey.into(), grey.into()));
            } else {
                assert!(
                    lab.l == 0.6 && lab.a.is_nan() && lab.b.is_nan() && rgb.g.is_nan(),
                    "{lab:?}"
                );
            }
        }
    }
    for (a, b) in [(f64::NAN, 0.1), (0.1, f64::NAN)] {
        let color = Oklch::from(Oklab { l: 0.6, a, b });
        assert!(color.c.is_nan() && color.h == Degrees(0.0), "{color:?}");
    }
    let (a, b) = (f64::NAN, f64::INFINITY);
    assert_eq!(Oklch::from(Oklab { l: 0.6, a, b }).c, f64::INFINITY);
}

// Far outside the gamut a cone response is negative: the cube root keeps the sign, so the way there and back ends where
// it began
#[test]
fn oklab_outside_the_gamut() {
    let from = Oklab {
        l: 0.1,
        a: -0.4,
        b: -0.4,
    };
    let back = Oklab::from(LinearRgb::from(from));
    assert!(back.distance(from) < 1e-6, "{back:?}");
}

#[test]
fn the_gamut() {
    let grey = |v| LinearRgb { r: v, g: v, b: v };
    assert!(grey(0.0).is_in_gamut() && grey(1.0).is_in_gamut());
    assert!(LinearRgb::from(Oklab::from(grey(1.0))).is_in_gamut());
    for out in [-0.001, 1.001] {
        for rgb in [
            LinearRgb { r: out, ..grey(0.5) },
            LinearRgb { g: out, ..grey(0.5) },
            LinearRgb { b: out, ..grey(0.5) },
        ] {
            assert!(!rgb.is_in_gamut(), "{rgb:?}");
        }
    }

    // Too colourful: the lightness and the hue stay, and a little more chroma would be too much
    let from = Oklch {
        l: 0.6,
        c: 0.4,
        h: Degrees(150.0),
    };
    let to = from.to_gamut();
    assert_eq!((to.l, to.h), (from.l, from.h));
    assert!(LinearRgb::from(to).is_in_gamut());
    assert!(!LinearRgb::from(Oklch { c: to.c + 1e-6, ..to }).is_in_gamut());
    // Where the gamut is left and entered again, the chroma found need not be the largest one
    let twice = Oklch {
        l: 0.345,
        c: 0.4,
        h: Degrees(264.0),
    };
    assert!(twice.to_gamut().c < 0.21 && LinearRgb::from(Oklch { c: 0.2394, ..twice }).is_in_gamut());
    // Within the gamut nothing changes
    let shown = Oklch { c: 0.05, ..from };
    assert_eq!(shown.to_gamut(), shown);
}

fn histogram(colors: &[(f64, f64, f64)]) -> HueHistogram {
    let chromatic = ChromaticRange {
        min_chroma: 0.03,
        lightness: 0.15..=0.97,
    };
    let colors = colors.iter().map(|&(l, c, h)| Oklch { l, c, h: Degrees(h) });
    HueHistogram::new(colors, NonZeroU16::new(36).unwrap(), &chromatic)
}

fn main_hues(histogram: &HueHistogram, min_bins_apart: usize, bins_each_side: usize) -> Vec<MainHue> {
    histogram.main_hues(MainHueOptions {
        min_bins_apart,
        bins_each_side,
    })
}

fn bins(histogram: &HueHistogram, min_bins_apart: usize) -> Vec<usize> {
    main_hues(histogram, min_bins_apart, 1).iter().map(|h| h.bin).collect()
}

// Bins of 10 degrees. By hand: 5 and 35 are 3 bins apart, 355 and 5 are one apart around the circle
#[test]
fn hues_counted_by_hand() {
    let near = |hue: MainHue, mean_chroma: f64, share: f64| {
        assert!(
            (hue.mean_chroma - mean_chroma).abs() < 1e-12 && (hue.share - share).abs() < 1e-12,
            "{hue:?}"
        );
    };
    let picture = histogram(&[
        (0.5, 0.2, 5.0),
        (0.5, 0.1, 35.0),
        (0.5, 0.15, 355.0),
        (0.5, 0.12, 200.0),
        (0.5, 0.01, 90.0),
        (0.1, 0.2, 120.0),
    ]);
    // 355 is too near to 5; the grey one and the dark one do not count
    assert_eq!(bins(&picture, 3), [0, 20, 3]);
    assert_eq!(bins(&picture, 1), [0, 35, 20, 3]);
    assert_eq!(bins(&picture, 0), [0, 35, 20, 3]);
    assert_eq!(bins(&picture, 4), [0, 20]);
    let first = main_hues(&picture, 3, 1)[0];
    assert_eq!(first.hue, Degrees(5.0));
    near(first, 0.175, 2.0 / 6.0);
    near(main_hues(&picture, 3, 0)[0], 0.2, 1.0 / 6.0);
    // The whole circle, each bin once: the four colours that count
    near(main_hues(&picture, 3, 100)[0], 0.57 / 4.0, 4.0 / 6.0);
    // Two opposite hues: the bin on the far side counts once
    near(
        main_hues(&histogram(&[(0.5, 0.2, 5.0), (0.5, 0.1, 185.0)]), 1, 100)[0],
        0.15,
        1.0,
    );
    // The limits count; equal sums come in the order of the hue
    assert_eq!(bins(&histogram(&[(0.15, 0.03, 100.0), (0.97, 0.03, 40.0)]), 1), [4, 10]);
    // Angles outside 0 to 360 are the same hues
    assert_eq!(
        bins(
            &histogram(&[(0.5, 0.1, -30.0), (0.5, 0.05, 365.0), (0.5, 0.01, 90.0)]),
            1
        ),
        [33, 0]
    );
    // Just below 0, the remainder of the division by 360 rounds up to 360: still the first bin
    assert_eq!(bins(&histogram(&[(0.5, 0.1, -1e-20)]), 1), [0]);
    assert!(bins(&histogram(&[]), 3).is_empty());
}

const NOT_FINITE: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

#[test]
fn colors_that_are_not_finite() {
    let pack = |l, c, h| Oklch { l, c, h: Degrees(h) }.to_srgb8().to_argb();
    let grey = pack(0.6, 0.0, 0.0);
    let pack32 = |l, c, h| {
        single::Oklch {
            l,
            c,
            h: single::Degrees(h),
        }
        .to_srgb8()
        .to_argb()
    };
    for bad in NOT_FINITE {
        assert_eq!(pack(bad, 0.1, 30.0), 0xff00_0000);
        assert_eq!(pack(0.6, bad, 30.0), grey);
        assert_eq!(pack(0.6, 0.1, bad), grey);
    }
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(pack32(bad, 0.1, 30.0), 0xff00_0000);
        assert_eq!(pack32(0.6, bad, 30.0), grey);
        assert_eq!(pack32(0.6, 0.1, bad), grey);
    }
    // A linear colour is clamped component by component, and a NaN is 0
    let rgb = LinearRgb {
        r: f64::NAN,
        g: f64::INFINITY,
        b: f64::NEG_INFINITY,
    };
    assert_eq!(rgb.to_srgb8(), Srgb8 { r: 0, g: 255, b: 0 });
    for bad in NOT_FINITE {
        assert!(!LinearRgb { r: 0.5, g: bad, b: 0.5 }.is_in_gamut());
    }
}

// The ends of the lightness, as the documentation gives them
#[test]
fn lightness_outside_0_to_1() {
    let grey = |l| {
        Oklch {
            l,
            c: 0.0,
            h: Degrees(0.0),
        }
        .to_srgb8()
        .to_argb()
    };
    assert_eq!(
        [-1e103, -0.05, 1.05, 1e102, 1e103].map(grey),
        [0xff00_0000, 0xff00_0000, !0, !0, 0xff00_0000]
    );
    let grey = |l| {
        single::Oklch {
            l,
            c: 0.0,
            h: single::Degrees(0.0),
        }
        .to_srgb8()
        .to_argb()
    };
    assert_eq!([1e12, 1e13].map(grey), [!0, 0xff00_0000]);
    // A little below 0 some chroma is still within the slack of the gamut
    for h in 0..360 {
        let to = |l| {
            Oklch {
                l,
                c: 0.4,
                h: Degrees(h.into()),
            }
            .to_gamut()
        };
        assert!(to(-0.04).c > 0.0 && to(-0.047).c == 0.0 && to(1.001).c == 0.0, "{h}");
        let Srgb8 { r, g, b } = to(-0.04).to_srgb8();
        assert!(r.max(g).max(b) <= 3, "{h}");
    }
}

#[test]
fn numbers_that_are_nan() {
    assert!(srgb_to_linear(f64::NAN).is_nan() && linear_to_srgb(f64::NAN).is_nan());
    let grey = Oklab { l: 0.5, a: 0.0, b: 0.0 };
    assert!(Oklab { l: f64::NAN, ..grey }.distance(grey).is_nan());
    // An unknown luminance never passes for a readable contrast
    let [nan, white] = [Luminance(f64::NAN), Luminance(1.0)];
    assert_eq!(nan.contrast_ratio(white), 1.0);
    assert_eq!(white.contrast_ratio(nan), 1.0);
    assert!(nan.contrast_ratio(nan).is_nan());
}

#[test]
fn hues_of_colors_that_are_not_finite() {
    let good = (0.5, 0.05, 5.0);
    for bad in NOT_FINITE {
        for color in [(bad, 0.2, 100.0), (0.5, 0.2, bad)] {
            let main = main_hues(&histogram(&[good, color]), 1, 0);
            assert_eq!(
                main.iter().map(|h| (h.bin, h.share)).collect::<Vec<_>>(),
                [(0, 0.5)],
                "{color:?}"
            );
        }
    }
    assert_eq!(
        bins(
            &histogram(&[good, (0.5, f64::NAN, 100.0), (0.5, f64::NEG_INFINITY, 100.0)]),
            1
        ),
        [0]
    );
    // An infinite chroma is the most colourful one
    let main = main_hues(&histogram(&[good, (0.5, f64::INFINITY, 105.0)]), 1, 0);
    assert_eq!((main[0].bin, main[0].mean_chroma, main[1].bin), (10, f64::INFINITY, 0));
}
