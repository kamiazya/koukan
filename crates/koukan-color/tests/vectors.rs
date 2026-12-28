//! The shared vectors (`vectors/color.txt`). They were recorded from this code: they show that a value changed, not that
//! it is right. `tests/independent.rs` compares with values of others.

use koukan_color::{
    Srgb8, f32 as single,
    f64::{LinearRgb, Oklch},
    hue::{ChromaticRange, HueHistogram, MainHueOptions},
};
use koukan_util::{digest::Digest, units::Degrees64};
use std::num::NonZeroU16;

const VECTORS: &str = include_str!("../vectors/color.txt");

/// The fields of each record of one kind, which must be `count` records.
fn records(kind: &str, count: usize) -> Vec<Vec<&'static str>> {
    let rows = VECTORS.lines().map(|line| line.split(' ').collect::<Vec<_>>());
    let rows: Vec<_> = rows.filter(|row| row[0] == kind).map(|row| row[1..].to_vec()).collect();
    assert_eq!(rows.len(), count, "{kind}");
    rows
}

fn number(text: &str) -> f64 {
    text.parse().unwrap()
}

fn color(text: &str) -> Srgb8 {
    Srgb8::from_argb(u32::from_str_radix(text, 16).unwrap())
}

fn assert_near(got: f64, want: &str) {
    let allowed = number(records("tolerance", 1)[0][0]);
    assert!((got - number(want)).abs() <= allowed, "{got} {want}");
}

#[test]
fn colors_to_oklch_and_luminance() {
    let grey = number(records("tolerance", 1)[0][1]);
    for row in records("of", 313) {
        let got = Oklch::from(color(row[0]));
        assert_near(got.l, row[1]);
        assert_near(got.c, row[2]);
        if got.c > grey {
            assert_near(got.h.0, row[3]);
        }
        assert_near(LinearRgb::from(color(row[0])).luminance().0, row[4]);
        assert_eq!(got.to_srgb8(), color(row[0]));
        assert_eq!(single::Oklch::from(color(row[0])).to_srgb8(), color(row[0]));
    }
}

#[test]
fn oklch_to_colors() {
    for row in records("pack", 520) {
        let [l, c, h] = [row[0], row[1], row[2]].map(number);
        assert_eq!(Oklch { l, c, h: Degrees64(h) }.to_srgb8(), color(row[3]), "{row:?}");
    }
}

#[test]
fn contrasts() {
    for row in records("contrast", 7) {
        let [a, b] = [row[0], row[1]].map(|c| LinearRgb::from(color(c)).luminance());
        assert_near(a.contrast_ratio(b), row[2]);
    }
}

#[test]
fn main_hues() {
    let list = |text: &'static str| text.split(',').filter(|v| !v.is_empty());
    let chromatic = ChromaticRange {
        min_chroma: 0.03,
        lightness: 0.15..=0.97,
    };
    for row in records("hues", 8) {
        let pixels = list(row[0]).map(|p| Oklch::from(color(p)));
        let got = HueHistogram::new(pixels, NonZeroU16::new(36).unwrap(), &chromatic).main_hues(MainHueOptions {
            min_bins_apart: 3,
            bins_each_side: 1,
        });
        let want: Vec<Vec<&str>> = list(row[2]).map(|h| h.split(':').collect()).collect();
        assert_eq!(got.len(), want.len());
        for (got, want) in got.iter().zip(&want) {
            assert_eq!(got.bin.to_string(), want[0]);
            assert_near(got.mean_chroma, want[1]);
            assert_near(got.share, want[2]);
        }
    }
}

// 1,490,760 colours, 1,064,929 of them outside the gamut. In f32 a few differ, by one step of a channel
#[test]
fn a_grid_of_oklch() {
    let mut digest = Digest::new();
    for l in 0..=100_u8 {
        for c in 0..=40_u8 {
            for h in 0..360_u16 {
                let [l64, c64] = [l, c].map(|v| f64::from(v) / 100.0);
                let got = Oklch {
                    l: l64,
                    c: c64,
                    h: Degrees64(h.into()),
                }
                .to_srgb8();
                // High byte first
                digest = digest.u32(got.to_argb().swap_bytes());
                let [l32, c32] = [l, c].map(|v| f32::from(v) / 100.0);
                let near = single::Oklch {
                    l: l32,
                    c: c32,
                    h: koukan_util::units::Degrees(h.into()),
                }
                .to_srgb8();
                for (a, b) in [(got.r, near.r), (got.g, near.g), (got.b, near.b)] {
                    assert!(a.abs_diff(b) <= 1, "{l} {c} {h}: {got:?} {near:?}");
                }
            }
        }
    }
    assert_eq!(format!("{:016x}", digest.finish()), records("grid", 1)[0][0]);
}
