//! The sun, the moon and the turn of the stars against another program: `tests/almanac-reference.txt`, from `PyEphem`.
#![cfg(feature = "sky")]

use koukan_nature::sky::{Place, almanac, moon, sidereal, sun};
use koukan_util::units::{EpochMillis, Millis};

mod limits;
use limits::limit;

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

// Each limit is that of `docs/reference/accuracy.md`. The first value in a comment is the largest error found
// here; the second is the one found over 20,000 random places and times. For sunrise and sunset both are from here.

#[test]
fn new_and_full_moon_are_within_45_minutes() {
    const MONTH: f64 = 29.530_588_853 * 24.0 * 60.0;
    for (kind, phase) in [("new", 0.0), ("full", 0.5)] {
        let lines = lines(kind);
        assert_eq!(lines.len(), 62);
        for f in lines {
            let late = (moon::age(at(f[0])) - phase + 0.5).rem_euclid(1.0) - 0.5;
            assert!((late * MONTH).abs() < limit("moon-phase"), "{kind} {f:?}: {} minutes", late * MONTH);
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
    assert!(error < limit("sun"), "{error}"); // 0.0092, 0.012
}

#[test]
fn the_moon_is_within_3_and_a_half_degrees() {
    let error = largest("moon", |place, at, _| {
        (
            moon::elevation(place, at).0,
            moon::azimuth(place, at).0.to_degrees() + 180.0,
        )
    });
    assert!(error < limit("moon"), "{error}"); // 2.7, 3.1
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
    assert!(error < limit("stars"), "{error}"); // 0.25, 0.25
}

/// Within 6 seconds up to 60 degrees north and south, and within 12 seconds up to 65.
#[test]
fn sunrise_and_sunset_are_within_seconds() {
    let (mut low, mut high) = (0.0_f32, 0.0_f32);
    for kind in ["rise", "set"] {
        let lines = lines(kind);
        assert_eq!(lines.len(), 32);
        for f in lines {
            let place = Place {
                latitude: f[1],
                longitude: f[2],
            };
            // The day begins 12 hours earlier
            let day = almanac::day(place, at(f[0] - 43_200.0));
            let got = if kind == "rise" { day.rise } else { day.set };
            let late = (got.unwrap() - 720.0).abs() * 60.0;
            let worst = if place.latitude.abs() <= 60.0 {
                &mut low
            } else {
                &mut high
            };
            *worst = worst.max(late);
        }
    }
    // 4.3, 4.6
    assert!(f64::from(low) < limit("sunrise"), "{low} seconds");
    assert!(f64::from(high) < limit("sunrise-high"), "{high} seconds");
}

/// Each day of 2026 at places up to the poles, against the sun of each minute. A day on which the sun does not cross the
/// horizon has no sunrise and no sunset. On any other day `day` gives them within a minute of the middle of the minute in
/// which the sun crosses.
#[test]
fn a_day_has_a_sunrise_only_if_the_sun_rises() {
    let midnight = EpochMillis(1_767_225_600_000); // 2026-01-01 00:00 UTC
    let (mut up_all_day, mut down_all_day, mut worst) = (0, 0, 0.0_f32);
    for latitude in [-89.9, -78.0, -66.6, -30.0, 0.0, 51.5, 66.0, 67.4, 69.65, 78.2, 89.9] {
        let place = Place {
            latitude,
            longitude: 0.0,
        };
        for date in 0..365_i64 {
            let start = midnight + date * Millis::DAY;
            let day = almanac::day(place, start);
            let up: Vec<bool> = (0..=1440)
                .map(|minute: i64| almanac::is_sun_up(place, start + minute * Millis::MINUTE))
                .collect();
            // The first minute after each crossing
            let turns: Vec<u16> = (1..=1440)
                .filter(|&m| up[usize::from(m)] != up[usize::from(m) - 1])
                .collect();
            if turns.is_empty() {
                assert_eq!((day.rise, day.set), (None, None), "day {date}");
                if up[0] {
                    up_all_day += 1;
                } else {
                    down_all_day += 1;
                }
                continue;
            }
            // Two crossings within 5 minutes could be missed. No day here has them
            assert!(turns.windows(2).all(|w| w[1] - w[0] > 5), "day {date}");
            let rise = turns.iter().find(|&&m| up[usize::from(m)]);
            let set = turns.iter().find(|&&m| !up[usize::from(m)]);
            for (got, want) in [(day.rise, rise), (day.set, set)] {
                assert_eq!(got.is_some(), want.is_some(), "day {date}");
                if let (Some(got), Some(&want)) = (got, want) {
                    worst = worst.max((got - (f32::from(want) - 0.5)).abs());
                }
            }
        }
    }
    assert!(worst < 1.0, "{worst} minutes"); // 0.65
    assert!(up_all_day > 700 && down_all_day > 600, "{up_all_day}, {down_all_day}");
}

/// A list of days has each day once, 24 hours apart.
#[test]
fn a_list_of_days_has_each_day() {
    let place = Place {
        latitude: 51.48,
        longitude: 0.0,
    };
    let first = EpochMillis(1_773_964_800_000); // 2026-03-20 00:00 UTC
    let want: Vec<_> = (0..3).map(|i| almanac::day(place, first + i * Millis::DAY)).collect();
    assert_eq!(almanac::days(place, first, 3), want);
    // The days get longer in March, so a day that is repeated or left out would show
    assert!(want[0].set < want[1].set && want[1].set < want[2].set);
}
