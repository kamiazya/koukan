//! The hues of a picture: how much of each hue it has, and the main hues that are far enough apart.
//!
//! ```
//! use koukan_color::{Srgb8, f64::Oklch, hue::{ChromaticRange, HueHistogram, MainHueOptions}};
//! use std::num::NonZeroU16;
//!
//! // Two blues, an orange and a grey
//! let pixels = [0xff1f_3a5f, 0xff20_4a80, 0xffe0_7020, 0xff80_8080].map(Srgb8::from_argb);
//! let bins = NonZeroU16::new(36).unwrap(); // 10 degrees each
//! let chromatic = ChromaticRange { min_chroma: 0.03, lightness: 0.15..=0.97 };
//! let histogram = HueHistogram::new(pixels.map(Oklch::from), bins, &chromatic);
//!
//! let main = histogram.main_hues(MainHueOptions { min_bins_apart: 3, bins_each_side: 1 });
//! assert_eq!(main.len(), 2); // the blue and the orange
//! assert_eq!(main[0].share + main[1].share, 0.75);
//! ```
//!
//! Which hues to use, and for what, is up to the caller. So are the limits below which a colour counts as grey.

use crate::f64::Oklch;
use koukan_util::units::Degrees64;
use std::{num::NonZeroU16, ops::RangeInclusive};

/// The colours whose hue counts: grey, nearly black and nearly white ones have no clear hue. The limits count too.
///
/// A closed set of settings: no field will be added, so it can be written out in full.
#[derive(Clone, Debug, PartialEq)]
pub struct ChromaticRange {
    pub min_chroma: f64,
    pub lightness: RangeInclusive<f64>,
}

/// How [`HueHistogram::main_hues`] keeps hues apart and what it takes together. One bin is 360 degrees divided by the
/// number of bins.
///
/// A closed set of settings: no field will be added, so it can be written out in full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainHueOptions {
    /// A main hue is at least this many bins away from every stronger one. With 0 or 1, every bin with a colour is a main
    /// hue.
    pub min_bins_apart: usize,
    /// The chroma and the share of a main hue are over its bin and this many bins on each side (each bin once, however
    /// large the number is).
    pub bins_each_side: usize,
}

/// The hues of a picture in bins of equal width, the first from 0 degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct HueHistogram {
    /// The sum of the chroma in each bin.
    chroma: Vec<f64>,
    count: Vec<u64>,
    colors: u64,
}

/// A main hue of a picture, see [`HueHistogram::main_hues`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct MainHue {
    /// The number of its bin, from 0.
    pub bin: usize,
    /// The middle of the bin.
    pub hue: Degrees64,
    /// The mean chroma of the colours in the bin and those beside it.
    pub mean_chroma: f64,
    /// The share of these colours in all colours of the picture, also those without a clear hue: 0 to 1.
    pub share: f64,
}

impl HueHistogram {
    /// Counts `colors` in `bins` bins. A hue is an angle: -30 and 330 degrees are the same. A colour with a NaN, or with an
    /// infinite hue, has no hue; an infinite chroma is taken as very colourful, and makes the mean infinite.
    #[must_use]
    pub fn new(colors: impl IntoIterator<Item = Oklch>, bins: NonZeroU16, chromatic: &ChromaticRange) -> Self {
        let width = 360.0 / f64::from(bins.get());
        let bins = usize::from(bins.get());
        let mut all = Self {
            chroma: vec![0.0; bins],
            count: vec![0; bins],
            colors: 0,
        };
        for color in colors {
            all.colors += 1;
            if color.c >= chromatic.min_chroma && chromatic.lightness.contains(&color.l) && color.h.is_finite() {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "0 to the number of bins"
                )]
                let bin = (color.h.0.rem_euclid(360.0) / width) as usize % bins;
                all.chroma[bin] += color.c;
                all.count[bin] += 1;
            }
        }
        all
    }

    /// The main hues, the strongest first: the bins with a colour, from the largest sum of the chroma (equal sums in the
    /// order of the hue), leaving out each that is too near to one taken before it. Empty if no colour has a clear hue.
    #[must_use]
    pub fn main_hues(&self, options: MainHueOptions) -> Vec<MainHue> {
        let bins = self.count.len();
        let mut order: Vec<usize> = (0..bins).filter(|&b| self.count[b] > 0).collect();
        order.sort_by(|&a, &b| self.chroma[b].total_cmp(&self.chroma[a]));
        let mut picked: Vec<usize> = Vec::new();
        for bin in order {
            let far = |&other: &usize| {
                let d = other.abs_diff(bin);
                d.min(bins - d) >= options.min_bins_apart
            };
            if picked.iter().all(far) {
                picked.push(bin);
            }
        }
        picked
            .into_iter()
            .map(|bin| self.around(bin, options.bins_each_side.min(bins / 2)))
            .collect()
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "at most 65535 bins, and far fewer than 2^53 colours"
    )]
    fn around(&self, bin: usize, each_side: usize) -> MainHue {
        let bins = self.count.len();
        let (mut chroma, mut count) = (0.0, 0);
        for k in 0..(2 * each_side + 1).min(bins) {
            let at = (bin + bins - each_side + k) % bins;
            chroma += self.chroma[at];
            count += self.count[at];
        }
        MainHue {
            bin,
            hue: Degrees64((bin as f64 + 0.5) * 360.0 / bins as f64),
            mean_chroma: chroma / count as f64,
            share: count as f64 / self.colors as f64,
        }
    }
}
