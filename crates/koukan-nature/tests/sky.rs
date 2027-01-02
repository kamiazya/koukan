//! The Rayleigh coefficient: the recorded vectors, the coefficients in `Atmosphere`, and the error
//! against the real formula.
#![cfg(feature = "sky")]

use koukan_nature::sky::atmosphere::Atmosphere;
use koukan_nature::sky::rainbow::{GLOW_FROM, GLOW_STEP, glow_table};
use koukan_nature::sky::{Place, Rgb, air_mass, almanac, clouds, rayleigh_band, rayleigh_nm, sun, white_balance};
use koukan_util::units::{Degrees, EpochMillis, Km, Millis};

mod limits;
use limits::limit;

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
    assert!(max_rel <= limit("rayleigh") * U, "{} u", max_rel / U);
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

/// How far the largest channel is above the smallest, after the balance that `temperature_of` picks.
fn tint_left(light: Rgb) -> f32 {
    let c = white_balance::apply(light, white_balance::temperature_of(light));
    c.r.max(c.g).max(c.b) / c.r.min(c.g).min(c.b) - 1.0
}

// The documentation of `white_balance`: white for daylight between the two ends, and what stays elsewhere
#[test]
fn the_balance_makes_daylight_white_and_leaves_other_tints() {
    // y of the daylight locus of the CIE at x, and the matrix from XYZ to linear sRGB
    let daylight = |x: f64| {
        let y = 2.87 * x - 3.0 * x * x - 0.275;
        let (x, z) = (x / y, (1.0 - x - y) / y);
        #[expect(clippy::cast_possible_truncation, reason = "a colour in f32 is meant")]
        let row = |a: f64, b: f64, c: f64| (a * x + b + c * z) as f32;
        Rgb::new(
            row(3.240_454_2, -1.537_138_5, -0.498_531_4),
            row(-0.969_266_0, 1.876_010_8, 0.041_556_0),
            row(0.055_643_4, -0.204_025_9, 1.057_225_2),
        )
    };
    for i in 0..=100 {
        let left = tint_left(daylight(0.2468 + (0.3341 - 0.2468) * f64::from(i) / 100.0));
        assert!(left < 1e-3, "{i}: {left}");
    }
    let white = Rgb::new(1.0, 1.0, 1.0);
    assert!(tint_left(white) < 1e-3, "white");
    assert!(tint_left(Rgb::new(0.8, 1.0, 0.8)) > 0.2, "green");
    assert!(tint_left(Rgb::new(1.0, 0.8, 1.0)) > 0.2, "purple");
    let low_sun = Rgb::new(1.0, 0.6, 0.3);
    assert_eq!(white_balance::temperature_of(low_sun).to_bits(), (-1.0_f32).to_bits());
    let c = white_balance::apply(low_sun, -1.0);
    assert!(c.r > c.g && c.g > c.b, "{c:?}");
    let c = white_balance::apply(daylight(0.24), 1.0);
    assert!(c.b > c.g * 1.05, "bluer than the other end: {c:?}");
    // Not clamped: twice the end is not the end
    let (end, beyond) = (white_balance::apply(white, 1.0), white_balance::apply(white, 2.0));
    assert!(beyond.b < end.b * 0.5, "{end:?} {beyond:?}");
}

/// Above nearly all air and haze, ozone alone dims the light. Its optical depth is then the logarithm of the light over
/// the extra air mass. The expected depths were multiplied by hand: 300 Dobson units are 8.061e22 molecules per square
/// metre, and the cross sections at 680, 550 and 440 nm are 1.209e-25, 3.5e-25 and 1.582e-26 m² (Serdyuchenko et al. 2014,
/// from the table of Bruneton 2017).
#[test]
fn ozone_dims_the_light_on_a_cloud_as_measured() {
    let height = 200_000.0;
    let seen = Degrees(5.0);
    let light = clouds::sunlight(seen - Degrees(clouds::dip(height)), height).to_array();
    let extra = air_mass(seen) - 1.0;
    for (light, depth) in light.into_iter().zip([0.009_746, 0.028_21, 0.001_275]) {
        let got = -light.ln() / extra;
        assert!((got - depth).abs() < 1e-5, "{got} for {depth}");
    }
}

/// The brightest red, green and blue of the two bows by drop diameter (mm): the angle from the antisolar point (degrees), the
/// light, and for the secondary bow how far towards the dark side the light falls to half (degrees). Computed apart from this
/// crate with Mie theory, which has neither rays nor the approximation of Airy, from the wavelengths and refractive indices
/// of the table, for the same spread of 161 sizes, and blurred by the solar disc.
#[test]
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "small")]
fn rainbows_are_where_mie_theory_puts_them() {
    let primary = [
        (0.3, [(41.68, 0.2024), (41.27, 0.2142), (40.66, 0.2329)]),
        (0.5, [(41.87, 0.2315), (41.45, 0.2452), (40.81, 0.2630)]),
        (1.0, [(42.05, 0.2684), (41.61, 0.2797), (40.95, 0.2938)]),
        (2.0, [(42.16, 0.2882), (41.70, 0.2943), (41.02, 0.3014)]),
    ];
    let secondary = [
        [(51.50, 0.0287, 1.247), (52.31, 0.0292, 1.161), (53.45, 0.0309, 0.985)],
        [(51.26, 0.0339, 0.923), (52.02, 0.0342, 0.801), (53.18, 0.0359, 0.690)],
        [(50.94, 0.0399, 0.563), (51.75, 0.0417, 0.508), (52.94, 0.0428, 0.447)],
        [(50.75, 0.0472, 0.376), (51.58, 0.0478, 0.346), (52.77, 0.0486, 0.300)],
    ];
    let near = |got: f32, want: f32, part: f64| f64::from((got / want - 1.0).abs()) < part;
    for ((drop, first), second) in primary.into_iter().zip(secondary) {
        let rows = glow_table(drop);
        for c in 0..3 {
            let at = |i: usize| rows[i][c];
            // Row, angle and light of the peak of the parabola through the brightest row and its neighbours
            let peak = |angle: f32| {
                let from = ((angle - 3.0 - GLOW_FROM) / GLOW_STEP) as usize;
                let top = (from..from + 24).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap();
                let (left, mid, right) = (at(top - 1), at(top), at(top + 1));
                let off = 0.5 * (left - right) / (left - 2.0 * mid + right);
                let angle = GLOW_FROM + GLOW_STEP * (top as f32 + off);
                (top, angle, mid - 0.25 * (left - right) * off)
            };
            let (angle, light) = first[c];
            let (_, got, seen) = peak(angle);
            assert!(f64::from((got - angle).abs()) < limit("bow-primary"), "{drop} mm, {c}: {got}, not {angle}");
            assert!(near(seen, light, limit("bow-light")), "{drop} mm, {c}: {seen}, not {light}");

            let (angle, light, width) = second[c];
            let (top, got, seen) = peak(angle);
            assert!(f64::from((got - angle).abs()) < limit("bow-secondary"), "{drop} mm, {c}: {got}, not {angle}");
            assert!(near(seen, light, limit("bow-light")), "{drop} mm, {c}: {seen}, not {light}");
            let dark = (0..top).rev().find(|i| at(*i) < 0.5 * seen).unwrap();
            let half = dark as f32 + (0.5 * seen - at(dark)) / (at(dark + 1) - at(dark));
            let fall = got - GLOW_FROM - GLOW_STEP * half;
            assert!(near(fall, width, limit("bow-secondary-width")), "{drop} mm, {c}: {fall}, not {width}");
        }
    }
}

/// `tests/sky-light-reference.txt`: the luminance of the sky from the same model of the air, integrated without tables and
/// with finer steps by `sky-light-reference.py`. The test shows how much the tables and the steps change the sky.
#[test]
fn the_light_of_the_sky_is_close_to_its_formulas() {
    let (mut air, mut visibility, mut n) = (Atmosphere::new(Km(20.0)), 20.0, 0);
    for line in include_str!("sky-light-reference.txt").lines().filter(|line| !line.starts_with('#')) {
        let f: Vec<f32> = line.split(' ').map(|x| x.parse().unwrap()).collect();
        let [km, sun, elevation, azimuth, light] = f[..] else {
            panic!("{line}")
        };
        if km > visibility {
            (air, visibility) = (Atmosphere::new(Km(km)), km);
        }
        let Rgb { r, g, b } = air.radiance(Degrees(elevation), Degrees(azimuth), Degrees(sun));
        let got = kasane::f32::LinearRgb { r, g, b }.luminance().0;
        let off = f64::from((got / light - 1.0).abs());
        assert!(off <= limit("sky-light") / 100.0, "{line}: {got}, off by {off}");
        n += 1;
    }
    assert_eq!(n, 84);
}
