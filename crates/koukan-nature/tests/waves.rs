//! The speed of waves and the size of a wind sea, against laws and values worked out by hand.
#![cfg(feature = "water")]

use koukan_nature::water::{
    ripple::{group_speed, omega, phase_speed},
    wind_sea::fetch_limited,
};
use koukan_util::units::{Meters, MetersPerSecond, Seconds};
use std::f64::consts::TAU;

/// Wavelengths from 1 mm to 100 m, 1% apart.
fn wavelengths() -> impl Iterator<Item = f32> {
    std::iter::successors(Some(0.001_f32), |l| Some(l * 1.01)).take_while(|l| *l < 100.0)
}

/// The slowest crests move at (4 g σ / ρ)^(1/4) = 0.231188 m/s, at 2π √(σ / (ρ g)) = 17.1163 mm. There, the crests and the
/// groups have the same speed: groups are faster than the crests of shorter waves, and slower than those of longer ones.
#[test]
fn the_slowest_wave() {
    let slowest = wavelengths()
        .min_by(|a, b| phase_speed(*a).total_cmp(&phase_speed(*b)))
        .unwrap();
    assert!((slowest / 0.017_116_3 - 1.0).abs() < 0.011, "{slowest}");
    assert!((phase_speed(0.017_116_3) - 0.231_188).abs() < 1e-6);
    assert!((group_speed(0.017_116_3) - 0.231_188).abs() < 1e-5);
    for l in wavelengths() {
        let (crest, group) = (phase_speed(l), group_speed(l));
        assert!(crest > 0.231_187, "{l}: {crest}");
        assert_eq!(group > crest, l < 0.017_116_3, "{l}: {group} {crest}");
    }
}

/// The group speed is the slope of `omega` over the wavenumber. Of long waves it is half the speed of the crests, of very
/// short ones one and a half times.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the functions take f32")]
fn groups_move_at_the_slope_of_the_frequency() {
    for l in wavelengths() {
        let k = TAU / f64::from(l);
        let at = |k: f64| f64::from(omega((TAU / k) as f32));
        let slope = (at(k * 1.01) - at(k * 0.99)) / (0.02 * k);
        let off = f64::from(group_speed(l)) / slope - 1.0;
        assert!(off.abs() < 1e-4, "{l}: {off}"); // 2.6e-5 at most, from the 1% steps and the rounding of f32
    }
    for (l, want) in [(100.0, 0.5), (0.0002, 1.5)] {
        assert!((group_speed(l) / phase_speed(l) - want).abs() < 2e-4, "{l}");
    }
}

/// The peak wavelength g / (2 π f²) and the height for the formulas at the top of `wind_sea.rs`, worked out apart from the
/// code. At 10,000 km the sea is fully developed. The waves to draw carry all of the height, 4 times the root of their
/// variance, and move as waves of deep water: c² = g λ / 2π.
#[test]
fn a_wind_sea() {
    for (wind, fetch, peak, height) in [
        (8.0, 2e3, 3.709_35, 0.182_764),
        (10.0, 1e4, 12.488_7, 0.510_841),
        (10.0, 1e7, 82.774_2, 2.477_06),
    ] {
        let sea = fetch_limited(MetersPerSecond(wind), Meters(fetch));
        let near = |a: f32, b: f32| assert!((a / b - 1.0).abs() < 1e-5, "{wind} m/s over {fetch} m: {a} {b}");
        near(sea.peak.0, peak);
        near(sea.height.0, height);
        let variance: f32 = sea.waves.iter().map(|w| (w.slope / w.number()).powi(2) / 2.0).sum();
        near(4.0 * variance.sqrt(), height);
        for w in &sea.waves {
            near(w.speed.0.powi(2), 9.81 * w.length.0 / std::f32::consts::TAU);
        }
    }
}

/// The phase grows by 2π in the time that a wave takes to move by its length. A day later it is still the phase that the
/// time and the angular frequency give, here in `f64`.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the phase is returned as f32")]
fn the_phase_of_a_wave() {
    let sea = fetch_limited(MetersPerSecond(8.0), Meters(2e3));
    for wave in &sea.waves {
        let omega = TAU * f64::from(wave.speed.0) / f64::from(wave.length.0);
        for seconds in [0.0_f32, 0.3, 7.5, 86_400.0] {
            let want = (omega * f64::from(seconds) + f64::from(wave.phase)).rem_euclid(TAU);
            let off = (f64::from(wave.phase_at(Seconds(seconds))) - want).rem_euclid(TAU);
            let off = off.min(TAU - off) as f32;
            assert!(off < 1e-5 + 1e-6 * seconds, "{wave:?} {seconds}: {off}");
        }
    }
}
