//! Formulas of the sky and the water against laws, and against values that are widely published.
#![cfg(all(feature = "sky", feature = "water"))]

use koukan_nature::{
    sky::{aerial, almanac::civil, corona::bessel_j1, fog, moon_shape, stars, virga},
    water::vortex::{LAMB_PEAK, LAMB_PEAK_SHARE, lamb_oseen},
};
use koukan_util::units::{Celsius, Km, Meters, Share};
use std::f64::consts::{PI, TAU};

/// The midpoints of `n` equal parts of `from` to `to`, and the length of a part.
#[expect(clippy::cast_possible_truncation, reason = "the functions take f32")]
fn parts(from: f64, to: f64, n: u32) -> (impl Iterator<Item = f32>, f64) {
    let step = (to - from) / f64::from(n);
    ((0..n).map(move |i| (from + (f64::from(i) + 0.5) * step) as f32), step)
}

/// The vorticity is the curl of the flow, counter-clockwise seen from above, water neither gathers nor leaves, and the
/// flow around a wide circle adds up to the circulation.
#[test]
fn the_flow_of_a_vortex() {
    let (strength, core) = (0.3_f32, 0.05_f32);
    let at = |x: f32, z: f32| lamb_oseen(strength, core, (x, z)).0.map(f64::from);
    let e = 0.001_f32;
    for (x, z) in [(0.02, 0.01), (0.05, 0.0), (-0.03, 0.06), (0.1, -0.12)] {
        let slope = |i: usize, dx: f32, dz: f32| (at(x + dx, z + dz)[i] - at(x - dx, z - dz)[i]) / (2.0 * f64::from(e));
        let curl = slope(0, 0.0, e) - slope(1, e, 0.0);
        let vorticity = f64::from(lamb_oseen(strength, core, (x, z)).1);
        assert!((curl - vorticity).abs() < 0.03, "{x}, {z}: {curl}, not {vorticity}");
        let gathers = slope(0, e, 0.0) + slope(1, 0.0, e);
        assert!(gathers.abs() < 0.01, "{x}, {z}: {gathers}");
    }
    // At 1 m, from x towards −z
    assert!((at(1.0, 0.0)[1] * -TAU / f64::from(strength) - 1.0).abs() < 1e-6);
}

/// Water turns fastest where 1 + 2 r² = exp(r²), at 1.1209 core radii, with 0.6382 of the speed that all the circulation
/// in one point would give at the core radius.
#[test]
fn the_fastest_ring_of_a_vortex() {
    let speed = |r: f32| -lamb_oseen(std::f32::consts::TAU, 1.0, (r, 0.0)).0[1];
    let fastest = parts(0.5, 2.0, 1500)
        .0
        .max_by(|a, b| speed(*a).total_cmp(&speed(*b)))
        .unwrap();
    assert!((fastest - 1.1209).abs() < 0.01, "{fastest}");
    assert!((speed(1.1209) - 0.6382).abs() < 1e-4);
    assert!((LAMB_PEAK - 1.1209).abs() < 0.002 && (LAMB_PEAK_SHARE - 0.6382).abs() < 0.0005);
}

/// Haze redirects light without adding any: over all directions, the phase function averages to 1.
#[test]
fn the_phase_function_of_haze_averages_to_one() {
    let (cosines, step) = parts(-1.0, 1.0, 20_000);
    let mean = cosines.map(|c| f64::from(aerial::phase(c))).sum::<f64>() * step / 2.0;
    assert!((mean - 1.0).abs() < 1e-3, "{mean}");
}

/// Relative humidity from the saturation vapour pressures in steam tables: 611.2, 1228, 2339 and 4247 Pa at 0, 10, 20 and
/// 30 °C.
#[test]
fn humidity_of_steam_tables() {
    let table = [(0.0, 611.2), (10.0, 1228.0), (20.0, 2339.0), (30.0, 4247.0_f32)];
    for (air, most) in table {
        for (dew, now) in table.into_iter().filter(|(dew, _)| *dew <= air) {
            for humidity in [aerial::humidity, virga::relative_humidity] {
                let got = humidity(Celsius(air), Celsius(dew)).get();
                assert!((got - now / most).abs() < 0.001, "{air}, {dew}: {got}, not {}", now / most);
            }
        }
    }
}

/// The speeds of falling drops (m/s) that Gunn and Kinzer (1949) measured, by diameter (mm). Only from 0.5 mm: finer drops
/// come out slower than measured, by about 30% at 0.1 and 0.2 mm.
#[test]
fn drops_from_half_a_millimetre_fall_as_fast_as_measured() {
    for (d, speed) in [(0.5, 2.06), (1.0, 4.03), (2.0, 6.49), (3.0, 8.06), (4.0, 8.83), (5.0, 9.09)] {
        let got = virga::drop_speed(d);
        assert!((got / speed - 1.0).abs() < 0.025, "{d} mm: {got}, not {speed}");
    }
}

/// The first zeros and extremes of J₁. The first zero gives the first dark ring of a round opening, at 1.22 λ / d.
#[test]
fn zeros_and_extremes_of_the_bessel_function() {
    for zero in [3.831_706, 7.015_587, 10.173_468, 13.323_692] {
        assert!(bessel_j1(zero).abs() < 1e-6, "{zero}: {}", bessel_j1(zero));
    }
    for (x, value) in [(1.841_184, 0.581_865), (5.331_443, -0.346_126), (8.536_316, 0.273_300)] {
        assert!((bessel_j1(x) - value).abs() < 2e-6, "{x}: {}", bessel_j1(x));
    }
}

/// The moon is a sphere, lit where its surface faces the sun. The sun stands behind a new moon and moves to the right.
#[test]
fn the_moon_is_a_sphere_lit_by_the_sun() {
    for age in [0.0, 0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9_f32] {
        let (right, towards_us) = (TAU * f64::from(age)).sin_cos();
        let mut area = 0.0;
        let (rows, height) = parts(-1.0, 1.0, 400);
        for z in rows {
            let (from, to) = moon_shape::lit(age, z);
            let half = 1.0 - f64::from(z).powi(2);
            let (across, width) = parts(-half.sqrt(), half.sqrt(), 400);
            for x in across {
                let depth = (half - f64::from(x).powi(2)).max(0.0).sqrt();
                let faces_the_sun = f64::from(x) * right - depth * towards_us > 0.0;
                if (x - from).abs() > 1e-4 && (x - to).abs() > 1e-4 {
                    assert_eq!(faces_the_sun, from < x && x < to, "{age}: {x}, {z}");
                }
                if faces_the_sun {
                    area += width * height;
                }
            }
        }
        let fraction = f64::from(moon_shape::illumination(age));
        assert!((area / PI - fraction).abs() < 0.003, "{age}: {}, not {fraction}", area / PI);
    }
}

/// Every day from 1600 to 2400, counted one by one by the rules of the Gregorian calendar.
#[test]
fn the_calendar_counts_every_day() {
    let next = |(y, m, d): (i64, i64, i64)| {
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let last = match m {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if d < last {
            (y, m, d + 1)
        } else if m < 12 {
            (y, m + 1, 1)
        } else {
            (y + 1, 1, 1)
        }
    };
    // 370 years with 90 leap days before 1970
    let mut n = -(370 * 365 + 90);
    let mut date = (1600, 1, 1);
    while date.0 < 2400 {
        assert_eq!(civil(n), date, "day {n}");
        (n, date) = (n + 1, next(date));
    }
    assert_eq!(civil(0), (1970, 1, 1));
}

/// At the distance of the visibility, 5% of the contrast is left (Koschmieder), in haze and in dense fog.
#[test]
fn contrast_at_the_visibility() {
    for km in [1.0, 10.0, 60.0_f32] {
        let left = (-aerial::extinction(Km(km))[1] * km * 1000.0).exp();
        assert!((left - 0.05).abs() < 5e-4, "{km} km: {left}");
    }
    let left = (-fog::layer(Share::FULL).density * fog::SEEN_M.1.0).exp();
    assert!((left - 0.05).abs() < 5e-4, "fog: {left}");
}

/// The column of a fog layer is the sum of its density, which is even up to the taper and falls linearly to 0 at the top.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the function takes f32")]
fn the_column_of_fog_sums_its_density() {
    let layer = fog::layer(Share::new(0.6));
    let (top, density) = (f64::from(layer.top.0), f64::from(layer.density));
    for up in [0.3, 0.7, 0.9, 1.0, 1.5] {
        let (heights, step) = parts(0.0, up * top, 10_000);
        let sum: f64 = heights
            .map(|z| density * ((1.0 - f64::from(z) / top) / f64::from(fog::TAPER)).clamp(0.0, 1.0) * step)
            .sum();
        let column = f64::from(layer.column(Meters((up * top) as f32)));
        assert!((column / sum - 1.0).abs() < 1e-4, "{up}: {column}, not {sum}");
    }
}

/// Under a dark sky of 21.8 magnitudes per square arcsecond, the faintest star is of about magnitude 6.5. The sky of a
/// faintest star undoes the faintest star of a sky.
#[test]
fn the_faintest_star_and_its_sky() {
    let dark = stars::naked_eye_limit(21.8);
    assert!((dark - 6.5).abs() < 0.1, "{dark}");
    for sky in [16.0, 18.0, 20.0, 21.8] {
        let back = stars::sky_of_limit(stars::naked_eye_limit(sky));
        assert!((back - sky).abs() < 1e-3, "{sky}: {back}");
    }
}
