//! The sun, the moon and the turn of the stars against another program: `tests/almanac-reference.txt`, from `PyEphem`.
#![cfg(feature = "sky")]

use koukan_nature::sky::{Place, moon, sidereal, sun};
use koukan_util::units::EpochMillis;

/// The lines that start with `kind`, as numbers.
fn lines(kind: &str) -> Vec<Vec<f64>> {
    let all = include_str!("almanac-reference.txt")
        .lines()
        .map(|line| line.split(' ').collect::<Vec<_>>());
    all.filter(|f| f[0] == kind)
        .map(|f| f[1..].iter().map(|v| v.parse().unwrap()).collect())
        .collect()
}

#[expect(clippy::cast_possible_truncation, reason = "whole seconds")]
fn at(seconds: f64) -> EpochMillis {
    EpochMillis(seconds as i64 * 1000)
}

/// Angle in the sky between two points, each given as elevation and bearing (degrees).
fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    let ((h1, a1), (h2, a2)) = (
        (a.0.to_radians(), a.1.to_radians()),
        (b.0.to_radians(), b.1.to_radians()),
    );
    let half = |x: f64| (x / 2.0).sin().powi(2);
    2.0 * (half(h1 - h2) + h1.cos() * h2.cos() * half(a1 - a2))
        .sqrt()
        .asin()
        .to_degrees()
}

/// The largest error of `position` over the lines of `kind`.
fn largest(kind: &str, position: impl Fn(Place, EpochMillis, &[f64]) -> (f64, f64)) -> f64 {
    let lines = lines(kind);
    assert_eq!(lines.len(), 32);
    let errors = lines.iter().map(|f| {
        let place = Place {
            latitude: f[1],
            longitude: f[2],
        };
        apart(position(place, at(f[0]), &f[5..]), (f[3], f[4]))
    });
    errors.fold(0.0, f64::max)
}

// Each limit below is the one that the documentation promises. The first value in a comment is the largest error found
// here; the second is the one found over 20,000 random places and times.

#[test]
fn new_and_full_moon_are_within_45_minutes() {
    const MONTH: f64 = 29.530_588_853 * 24.0 * 60.0;
    for (kind, phase) in [("new", 0.0), ("full", 0.5)] {
        let lines = lines(kind);
        assert_eq!(lines.len(), 62);
        for f in lines {
            let late = (moon::age(at(f[0])) - phase + 0.5).rem_euclid(1.0) - 0.5;
            assert!((late * MONTH).abs() < 45.0, "{kind} {f:?}: {} minutes", late * MONTH);
        }
    }
}

#[test]
fn the_sun_is_where_it_should_be() {
    let error = largest("sun", |place, at, _| {
        (
            sun::elevation(place, at).0,
            sun::azimuth(place, at).0.to_degrees() + 180.0,
        )
    });
    assert!(error < 0.02, "{error}"); // 0.0092, 0.012
}

#[test]
fn the_moon_is_within_3_and_a_half_degrees() {
    let error = largest("moon", |place, at, _| {
        (
            moon::elevation(place, at).0,
            moon::azimuth(place, at).0.to_degrees() + 180.0,
        )
    });
    assert!(error < 3.5, "{error}"); // 2.7, 3.1
}

/// `sidereal` places a star of the J2000 catalogues.
#[test]
fn the_stars_are_within_a_third_of_a_degree() {
    let error = largest("star", |place, at, star| {
        let (latitude, declination) = (place.latitude.to_radians(), star[1].to_radians());
        let turn = sidereal(place, at) - star[0].to_radians();
        // East, north and up
        let east = -declination.cos() * turn.sin();
        let north = declination.sin() * latitude.cos() - declination.cos() * latitude.sin() * turn.cos();
        let up = declination.sin() * latitude.sin() + declination.cos() * latitude.cos() * turn.cos();
        (up.asin().to_degrees(), east.atan2(north).to_degrees())
    });
    assert!(error < 0.33, "{error}"); // 0.25, 0.26
}
