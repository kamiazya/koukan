//! The Rayleigh coefficient: the recorded vectors, the coefficients in `Atmosphere`, and the error
//! against the real formula.
#![cfg(feature = "sky")]

use koukan_nature::sky::atmosphere::Atmosphere;
use koukan_nature::sky::{Place, almanac, rayleigh_band, rayleigh_nm, sun};
use koukan_util::units::{EpochMillis, Km, Millis};

const BANDS: u32 = 10;
/// u = 2^-24, the unit roundoff of binary32 with round to nearest.
const U: f64 = 1.0 / 16_777_216.0;

/// `tests/sky-vectors.txt`: `band K BITS`, the bits of the coefficient of band `K`, recorded from
/// an independent model (the Lean model of koukan up to commit edc6370, binary32 with round to
/// nearest even). The same bits in every build profile.
#[test]
fn the_recorded_bands_hold() {
    let mut n = 0;
    for line in include_str!("sky-vectors.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f[0], "band");
        let k: u32 = f[1].parse().unwrap();
        let bits: u32 = f[2].parse().unwrap();
        assert_eq!(rayleigh_band(k).to_bits(), bits, "band {k}");
        #[expect(clippy::cast_precision_loss, reason = "small")]
        let nm = 415.0 + 30.0 * k as f32;
        assert_eq!(rayleigh_nm(nm).to_bits(), bits, "nm of band {k}");
        n += 1;
    }
    assert_eq!(n, BANDS);
}

/// The bits of the coefficients in `Atmosphere`, which rounds λ⁴ once: within 1 ULP of the bands above, and the same
/// in every build profile. (The field is private; its `Debug` output prints each f32 in the shortest round-trip
/// form, so parsing gives the bits back.)
#[test]
fn atmosphere_rounds_the_fourth_power_once() {
    let text = format!("{:?}", Atmosphere::new(Km(20.0)));
    let start = text.find("rayleigh: [").expect("no rayleigh field") + "rayleigh: [".len();
    let end = start + text[start..].find(']').expect("unterminated rayleigh field");
    let got: Vec<u32> = text[start..end]
        .split(", ")
        .map(|s| s.parse::<f32>().unwrap().to_bits())
        .collect();
    let want = [
        1_026_249_152,
        1_023_514_128,
        1_019_716_770,
        1_016_873_979,
        1_014_504_461,
        1_011_316_437,
        1_008_872_821,
        1_006_974_439,
        1_004_330_243,
        1_001_956_329,
    ];
    assert_eq!(got, want);
    for (k, b) in (0..BANDS).zip(got) {
        assert!(rayleigh_band(k).to_bits().abs_diff(b) <= 1, "band {k}");
    }
}

/// K / λ⁴ in f64 (λ in nm): within about 1e-15 of the real number, relative.
fn real(nm: f64) -> f64 {
    let x = nm / 1000.0;
    0.001_240_62 / (x * x * (x * x))
}

/// Every f32 wavelength from 360 to 830 nm: the measured maximum error of the f32 formula
/// (one rounding per operation), 7.9534 u relative, below the 9.0001 u of the standard model.
#[test]
fn every_visible_wavelength_is_within_the_measured_error() {
    let (lo, hi) = (360.0f32.to_bits(), 830.0f32.to_bits());
    let mut max_rel = 0.0f64;
    for b in lo..=hi {
        let nm = f32::from_bits(b);
        let r = real(f64::from(nm));
        max_rel = max_rel.max((f64::from(rayleigh_nm(nm)) - r).abs() / r);
    }
    assert!(max_rel <= 7.9534 * U, "{} u", max_rel / U);
    assert!(max_rel > 7.9 * U, "the measured maximum moved: {} u", max_rel / U);
}

// Straight above or below, rounding can give a sine just outside -1 to 1, which has no arcsine
#[test]
fn elevation_at_the_zenith_and_the_nadir() {
    let midnight = EpochMillis(1_778_371_200_000); // 2026-05-10 00:00 UTC
    let below = Place { latitude: -17.827_115_672_225_926, longitude: 0.351_496_351_921_651_3 };
    let near = Place { latitude: below.latitude + 0.001, ..below };
    let (day, other) = (almanac::day(below, midnight), almanac::day(near, midnight));
    assert!((day.set.unwrap() - other.set.unwrap()).abs() < 0.1, "{day:?} {other:?}");

    for i in 0..20_000 {
        let at = midnight + i * Millis(1_234_567);
        // From the pole, the elevation is the declination and the azimuth is the hour angle
        let pole = Place { latitude: 90.0, longitude: 0.0 };
        let (declination, hour_angle) = (sun::elevation(pole, at).0, sun::azimuth(pole, at).0.to_degrees());
        let longitude = |turn: f64| (180.0 - hour_angle + turn).rem_euclid(360.0) - 180.0;
        for (latitude, turn, expected) in [(declination, 0.0, 90.0), (-declination, 180.0, -90.0)] {
            let place = Place { latitude, longitude: longitude(turn) };
            let elevation = sun::elevation(place, at).0;
            assert!((elevation - expected).abs() < 1e-5, "{elevation} at {place:?} {at:?}");
        }
    }
}
