//! Writes the shared vectors to the standard output, from the `f64` implementation:
//! `cargo run --release -p koukan-color --example vectors > crates/koukan-color/vectors/color.txt`

use koukan_color::{
    Srgb8,
    f64::{LinearRgb, Oklch},
    hue::{ChromaticRange, HueHistogram, MainHueOptions},
};
use koukan_util::{digest::Digest, units::Degrees64};
use std::num::NonZeroU16;

fn rgb(argb: u32) -> u32 {
    argb & 0x00ff_ffff
}

fn pack(l: f64, c: f64, h: f64) -> u32 {
    Oklch { l, c, h: Degrees64(h) }.to_srgb8().to_argb()
}

/// A number as Rust, Kotlin and JavaScript read it.
fn text(v: f64) -> String {
    if v.is_infinite() {
        format!("{}Infinity", if v < 0.0 { "-" } else { "" })
    } else {
        format!("{v:?}")
    }
}

/// Lightness, chroma and hue at the ends: darker than black, lighter than white, far outside the gamut, hues beyond one
/// turn; then not finite.
const ENDS: [(f64, f64, f64); 20] = [
    (0.0, 0.0, 0.0),
    (1.0, 0.0, 0.0),
    (0.0, 0.4, 30.0),
    (1.0, 0.4, 30.0),
    (-0.1, 0.1, 200.0),
    (1.2, 0.1, 200.0),
    (0.6, 2.0, 264.0),
    (0.6, 0.2, -30.0),
    (0.6, 0.2, 330.0),
    (0.6, 0.2, 690.0),
    (0.6, 0.2, 360.0),
    (f64::NAN, 0.1, 30.0),
    (f64::INFINITY, 0.1, 30.0),
    (-f64::INFINITY, 0.0, 0.0),
    (0.6, f64::NAN, 30.0),
    (0.6, f64::INFINITY, 30.0),
    (0.6, 0.1, f64::NAN),
    (0.6, 0.1, f64::INFINITY),
    (0.6, 0.1, -f64::INFINITY),
    (f64::NAN, f64::NAN, f64::NAN),
];

fn main() {
    // xorshift32
    let mut x = 1_u32;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x
    };

    println!(
        "# largest difference allowed in f64, and the chroma up to which a colour is grey (its hue is not compared)"
    );
    println!("tolerance 1e-9 1e-6");

    println!("# argb l c h luminance");
    let mut colors = vec![
        0x00_0000, 0xff_ffff, 0xff_0000, 0x00_ff00, 0x00_00ff, 0x00_ffff, 0xff_00ff, 0xff_ff00, 0x80_8080, 0x0a_0a0a,
        0x0b_0b0b, 0x01_0101, 0xfe_fefe,
    ];
    colors.extend((0..300).map(|_| rgb(next())));
    for argb in colors {
        let color = Srgb8::from_argb(argb);
        let Oklch { l, c, h } = color.into();
        println!(
            "of {argb:06x} {l:?} {c:?} {:?} {:?}",
            h.0,
            LinearRgb::from(color).luminance().0
        );
    }

    println!("# l c h argb");
    for _ in 0..500 {
        let [l, c] = [1001, 401].map(|n| f64::from(next() % n) / 1000.0);
        let h = f64::from(next() % 3600) / 10.0;
        println!("pack {l:?} {c:?} {h:?} {:06x}", rgb(pack(l, c, h)));
    }
    for (l, c, h) in ENDS {
        println!("pack {} {} {} {:06x}", text(l), text(c), text(h), rgb(pack(l, c, h)));
    }

    println!("# argb argb contrast");
    let luminance = |argb| LinearRgb::from(Srgb8::from_argb(argb)).luminance();
    for (a, b) in [
        (0x00_0000, 0xff_ffff),
        (0xff_ffff, 0x00_0000),
        (0x80_8080, 0x80_8080),
        (0x76_7676, 0xff_ffff),
        (0x77_7777, 0xff_ffff),
        (0xff_0000, 0x00_00ff),
        (0x0a_0a0a, 0x0b_0b0b),
    ] {
        println!(
            "contrast {a:06x} {b:06x} {:?}",
            luminance(a).contrast_ratio(luminance(b))
        );
    }

    println!("# pixels / main hues as bin:chroma:share (36 bins, 3 apart, reach 1)");
    let chromatic = ChromaticRange {
        min_chroma: 0.03,
        lightness: 0.15..=0.97,
    };
    for n in [0, 1, 2, 5, 20, 60, 60, 60] {
        let pixels: Vec<u32> = (0..n).map(|_| rgb(next())).collect();
        let colors = pixels.iter().map(|&p| Oklch::from(Srgb8::from_argb(p)));
        let main: Vec<String> = HueHistogram::new(colors, NonZeroU16::new(36).unwrap(), &chromatic)
            .main_hues(MainHueOptions {
                min_bins_apart: 3,
                bins_each_side: 1,
            })
            .iter()
            .map(|h| format!("{}:{:?}:{:?}", h.bin, h.mean_chroma, h.share))
            .collect();
        let pixels: Vec<String> = pixels.iter().map(|p| format!("{p:06x}")).collect();
        println!("hues {} / {}", pixels.join(","), main.join(","));
    }

    let mut digest = Digest::new();
    for l in 0..=100 {
        for c in 0..=40 {
            for h in 0..360 {
                let argb = pack(f64::from(l) / 100.0, f64::from(c) / 100.0, f64::from(h));
                // High byte first
                digest = digest.u32(argb.swap_bytes());
            }
        }
    }
    println!("grid {:016x}", digest.finish());
}
