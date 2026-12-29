//! Benchmarks of `koukan-color` on the pixels of a small picture: sRGB to `OKLab` and back, `OKLCH`
//! colours brought into the gamut, and the main hues. They are here because `koukan-color` has no
//! dependencies outside this repository, not even for tests, and this crate has the benchmark harness.
//!
//! Run locally with `cargo bench -p koukan-art --bench color` (wall time, divan), or with
//! `cargo codspeed build -p koukan-art --bench color && cargo codspeed run`.
//!
//! Inputs are made outside the timed call and are the same on every run. Every timed call returns
//! what it computed or a sum over it, so the optimizer cannot drop the work.

use divan::{Bencher, black_box};
use koukan_color::hue::{ChromaticRange, HueHistogram, MainHueOptions};
use koukan_color::{Srgb8, f32, f64};
use koukan_util::units::Degrees64;
use std::num::NonZeroU16;

fn main() {
    divan::main();
}

/// `n` colours spread over all colours of the screen.
fn pixels(n: u32) -> Vec<Srgb8> {
    (0..n)
        .map(|k| Srgb8::from_argb(0xff00_0000 | (k.wrapping_mul(2_654_435_761) >> 8)))
        .collect()
}

/// 65,536 pixels to `OKLab` in `f32` and back to the screen.
#[divan::bench]
fn srgb_oklab_round_trip(bencher: Bencher) {
    let pixels = pixels(65_536);
    bencher.bench_local(|| {
        black_box(&pixels)
            .iter()
            .map(|&p| f32::LinearRgb::from(f32::Oklab::from(p)).to_srgb8().to_argb())
            .fold(0, u32::wrapping_add)
    });
}

/// 4,096 colours in `f64`. The chroma of 0.4 is outside the gamut for every lightness and hue here, so each takes
/// all the halvings.
#[divan::bench]
fn oklch_to_gamut(bencher: Bencher) {
    let colors: Vec<f64::Oklch> = (0..4_096_u32)
        .map(|k| f64::Oklch {
            l: 0.1 + 0.8 * f64::from(k / 64) / 63.0,
            c: 0.4,
            h: Degrees64(360.0 * f64::from(k % 64) / 64.0),
        })
        .collect();
    assert!(colors.iter().all(|&c| c.to_gamut() != c));
    bencher.bench_local(|| black_box(&colors).iter().map(|c| c.to_gamut().c).sum::<f64>());
}

/// The histogram of 65,536 colours in 36 bins, and its main hues.
#[divan::bench]
fn main_hues(bencher: Bencher) {
    let colors: Vec<f64::Oklch> = pixels(65_536).into_iter().map(f64::Oklch::from).collect();
    let bins = NonZeroU16::new(36).expect("36 is not 0");
    let chromatic = ChromaticRange {
        min_chroma: 0.03,
        lightness: 0.15..=0.97,
    };
    let options = MainHueOptions {
        min_bins_apart: 3,
        bins_each_side: 1,
    };
    bencher.bench_local(|| HueHistogram::new(black_box(&colors).iter().copied(), bins, &chromatic).main_hues(options));
}
