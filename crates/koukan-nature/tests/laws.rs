//! Formulas of the sky, the water and the wind against laws, and against values that are widely published.
#![cfg(all(feature = "sky", feature = "water", feature = "wind"))]

use koukan_nature::{
    sky::{aerial, almanac::civil, corona::bessel_j1, fog, mirage, moon_shape, rainbow, shimmer, stars, virga},
    water::current::{Current, SURFACE},
    water::vortex::{LAMB_PEAK, LAMB_PEAK_SHARE, lamb_oseen, strength_for},
    wind::Gusts,
};
use koukan_util::units::{Celsius, ClockTime, Degrees, Km, Meters, MetersPerSecond, Seconds, Share};
use std::f64::consts::{PI, TAU};

mod limits;
use limits::limit;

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

/// The water of a vortex turns at most `spin` times as fast as the flow that made it, whatever the size of the core.
#[test]
fn a_vortex_turns_at_the_speed_asked_for() {
    for (core, spin, flow) in [(0.05_f32, 0.43, 0.3_f32), (0.4, 1.0, 1.2), (2.0, 0.2, 0.05)] {
        let strength = strength_for(core, spin, flow);
        let speed = |r: f32| -lamb_oseen(strength, core, (r * core, 0.0)).0[1];
        let fastest = parts(0.5, 2.0, 1500).0.map(speed).fold(0.0, f32::max);
        assert!((fastest / (spin * flow) - 1.0).abs() < 1e-3, "core {core}: {fastest}, not {}", spin * flow);
    }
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
                assert!(f64::from((got - now / most).abs()) < limit("humidity"), "{air}, {dew}: {got}, not {}", now / most);
            }
        }
    }
}

/// The speeds of falling drops (m/s) that Gunn and Kinzer (1949) measured, by diameter (mm), from 0.5 mm.
#[test]
fn drops_from_half_a_millimetre_fall_as_fast_as_measured() {
    for (d, speed) in [(0.5, 2.06), (1.0, 4.03), (2.0, 6.49), (3.0, 8.06), (4.0, 8.83), (5.0, 9.09)] {
        let got = virga::drop_speed(d);
        assert!(f64::from((got / speed - 1.0).abs()) < limit("fall") / 100.0, "{d} mm: {got}, not {speed}");
    }
}

/// Without a size there is no speed. The finest drops follow Stokes: the speed grows with the square of the diameter.
#[test]
fn the_finest_drops_follow_stokes() {
    for none in [0.0, -1.0, f32::NAN] {
        assert!(virga::drop_speed(none).abs() < f32::MIN_POSITIVE, "{none} mm");
    }
    let ratio = virga::drop_speed(0.018) / virga::drop_speed(0.009);
    assert!((ratio - 4.0).abs() < 1e-3, "{ratio}");
}

/// The drops of a rainbow give the curtain of rain. Without a rainbow the intensity does: 10 mm/h at full strength, and
/// the least that counts as rain, 0.05 mm/h, at none.
#[test]
fn the_curtain_of_rain_takes_the_drops_of_the_rainbow_or_of_the_rain() {
    let (air, dew) = (Some(Celsius(25.0)), Some(Celsius(10.0)));
    assert_eq!(virga::of(1.5, Share::FULL, air, dew), virga::shaft(1.5, air, dew));
    for (rain, mm) in [(Share::FULL, 10.0), (Share::NONE, 0.05)] {
        for no_rainbow in [0.0, -1.0] {
            let want = virga::shaft(rainbow::drop_size(mm), air, dew);
            assert_eq!(virga::of(no_rainbow, rain, air, dew), want, "{mm} mm/h");
        }
    }
}

/// Fine drops stay round, so they fall at the speed at which the drag of a sphere (Schiller and Naumann) carries their
/// weight. Larger drops are faster.
#[test]
fn fine_drops_fall_at_the_speed_where_drag_carries_them() {
    let mut last = 0.0;
    for i in 1..=100_u8 {
        let d = f32::from(i) * 0.01;
        let got = virga::drop_speed(d);
        assert!(got > last, "{d} mm: {got} after {last}");
        last = got;
        let (size, speed) = (f64::from(d) * 1e-3, f64::from(got));
        let reynolds = speed * size / 1.5e-5;
        let drag = 3.0 * PI * 1.8e-5 * size * speed * (1.0 + 0.15 * reynolds.powf(0.687));
        let weight = PI / 6.0 * size.powi(3) * (1000.0 - 1.2) * 9.81;
        if d <= 0.5 {
            assert!((drag / weight - 1.0).abs() < limit("fall-fine") / 100.0, "{d} mm: {}", drag / weight);
        }
    }
}

/// Rain evaporates below a cloud as Rogers and Yau (1989) describe, in air that cools by 9.8 K per km upwards. Here with
/// the vapour pressure of Buck (1996) and finer steps, but with the 32 drop sizes that the function has.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the function takes f32")]
fn rain_evaporates_in_air_that_cools_upwards() {
    let saturated = |c: f64| 611.21 * ((18.678 - c / 234.5) * c / (257.14 + c)).exp();
    for (median, air, dew) in [
        (1.0_f32, 25.0, 10.0),
        (0.5, 10.0, 0.0),
        (1.0, 30.0, 15.0),
        (2.0, 25.0, 10.0),
    ] {
        let shaft = virga::shaft(median, Some(Celsius(air)), Some(Celsius(dew)));
        let (base, air) = (f64::from(shaft.base), f64::from(air));
        let dry = 1.0 - saturated(f64::from(dew)) / saturated(air);
        let (mut start, mut ground, mut half) = (0.0, 0.0, 0.0);
        for size in parts(0.1, 8.0 * f64::from(median), 32).0 {
            let drops = (-3.67 / f64::from(median) * f64::from(size)).exp();
            start += drops * f64::from(size).powi(2);
            let mut area = f64::from(size).powi(2);
            let (falls, step) = parts(0.0, base, 1000);
            for (i, below) in falls.enumerate() {
                let t = air + 273.15 - 0.0098 * (base - f64::from(below));
                let d = area.sqrt();
                let speed = f64::from(virga::drop_speed(d as f32));
                let heat = (2.5e6 / (461.5 * t) - 1.0) * 2.5e6 * 1000.0 / (0.024 * t);
                let vapour = 1000.0 * 461.5 * t / (2.21e-5 * (t / 273.15).powf(1.94) * saturated(t - 273.15));
                let x = 0.857 * (speed * d * 1e-3 / 1.5e-5).sqrt();
                let wind = if x < 1.4 { 1.0 + 0.108 * x * x } else { 0.78 + 0.308 * x };
                // Radius² in m² is a quarter of the diameter² in mm² × 1e-6
                area -= 4e6 * 2.0 * wind * dry * f64::from(below) / base / ((heat + vapour) * speed) * step;
                if area <= 0.0 {
                    break;
                }
                if i == 499 {
                    half += drops * area;
                }
                if i == 999 {
                    ground += drops * area;
                }
            }
        }
        for (got, want) in shaft.left.into_iter().zip([ground / start, half / start]) {
            assert!(
                (f64::from(got) - want).abs() < limit("rain-left"),
                "{median} mm, {air}, {dew}: {got}, not {want}"
            );
        }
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

/// The moon is a sphere, lit where its surface faces the sun. Seen from the northern hemisphere, the sun stands behind a new
/// moon and moves to the right.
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

/// Fog forms on a clear, calm night that has cooled enough, in its season and without rain, from midnight until the sun
/// warms the ground. One condition that is not met prevents it, and one half met halves it.
#[test]
fn what_radiation_fog_needs() {
    let good = fog::Night::builder()
        .foggy(false)
        .cooled(Celsius(13.0))
        .in_season(true)
        .rain(false)
        .clock(ClockTime::hm(3, 0))
        .sun_elevation(Degrees(-30.0))
        .wind(MetersPerSecond(1.0))
        .cloud(Share::NONE)
        .build();
    let strength = |change: &dyn Fn(&mut fog::Night)| {
        let mut night = good;
        change(&mut night);
        fog::radiation(&night).get()
    };
    assert!((strength(&|_| ()) - 1.0).abs() < 1e-6);
    let prevents: [&dyn Fn(&mut fog::Night); 8] = [
        &|n| n.cooled = None,
        &|n| n.cooled = Some(Celsius(8.0)),
        &|n| n.in_season = false,
        &|n| n.rain = true,
        &|n| n.clock = ClockTime::hm(21, 0),
        &|n| n.sun_elevation = Degrees(14.0),
        &|n| n.wind = MetersPerSecond(4.0),
        &|n| n.cloud = Share::new(0.6),
    ];
    for (i, change) in prevents.iter().enumerate() {
        assert!(strength(change) < 1e-6, "condition {i}");
        // Whatever the rest, reported fog is fog
        let reported = strength(&|n| {
            change(n);
            n.foggy = true;
        });
        assert!((reported - 1.0).abs() < 1e-6, "condition {i}");
    }
    let halves: [&dyn Fn(&mut fog::Night); 4] = [
        &|n| n.cooled = Some(Celsius(10.5)),
        &|n| n.sun_elevation = Degrees(9.0),
        &|n| n.wind = MetersPerSecond(3.0),
        &|n| n.cloud = Share::new(0.45),
    ];
    for (i, change) in halves.iter().enumerate() {
        assert!((strength(change) - 0.5).abs() < 1e-5, "condition {i}");
    }
}

/// Fog of full strength is 140 m thick, and no fog hides nothing, however far one looks.
#[test]
fn the_ends_of_the_strength_of_fog() {
    assert!((fog::layer(Share::FULL).top.0 - 140.0).abs() < 1e-3);
    let none = fog::layer(Share::NONE);
    for slope in [0.0, 1.0] {
        assert!(none.depth(slope, Meters(0.0), Meters(f32::INFINITY)).abs() < f32::MIN_POSITIVE);
    }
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

/// The depth of fog is the sum of its density along the ray, between two horizontal distances.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the function takes f32")]
fn the_depth_of_fog_sums_along_the_ray() {
    let layer = fog::layer(Share::new(0.6));
    let (top, density) = (f64::from(layer.top.0), f64::from(layer.density));
    for elevation in [-30.0, 0.0, 6.0, 15.0, 45.0, 80.0, 89.0_f64] {
        let (up, across) = elevation.to_radians().sin_cos();
        for (from, to) in [(0.0, 30.0), (10.0, 800.0)] {
            let (along, step) = parts(from / across, to / across, 100_000);
            let sum: f64 = along
                .map(|s| (1.0 - f64::from(s) * up / top) / f64::from(fog::TAPER))
                .map(|share| density * share.clamp(0.0, 1.0) * step)
                .sum();
            let depth = f64::from(layer.depth((up / across) as f32, Meters(from as f32), Meters(to as f32)));
            assert!(
                (depth - sum).abs() < limit("fog") / 100.0 * sum.max(0.01),
                "{elevation}°, {from} m: {depth}, not {sum}"
            );
        }
    }
    // Straight up through the whole layer: its column
    for slope in [1e7, f32::MAX, f32::INFINITY] {
        for to in [300.0, f32::INFINITY] {
            let zenith = layer.depth(slope, Meters(0.0), Meters(to));
            assert!((zenith / layer.column(layer.top) - 1.0).abs() < 1e-5, "{slope}, {to} m: {zenith}");
            assert!(layer.depth(slope, Meters(100.0), Meters(to)).abs() < 1e-6);
        }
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

/// No water crosses the shore of a pond, and what comes in at the inlet leaves a circle around it.
#[test]
fn the_current_of_a_pond_stays_inside() {
    let (inlet, flow, depth) = ([1.0, 0.4], 0.002, 0.5);
    let pond = Current::new(2.0, (inlet, 2.5), flow, depth, 1.0).without_jet();
    let around = |centre: [f32; 2], radius: f32| {
        let (angles, step) = parts(0.0, TAU, 720);
        angles
            .map(move |a| {
                let (sin, cos) = a.sin_cos();
                let [x, z] = pond.at(centre[0] + radius * cos, centre[1] + radius * sin);
                (a, f64::from(x * cos + z * sin), f64::from(radius) * step)
            })
            .collect::<Vec<_>>()
    };
    let fastest = f64::from(pond.at(0.0, 0.0)[0].hypot(pond.at(0.0, 0.0)[1]));
    for (a, outward, _) in around([0.0, 0.0], 2.0) {
        // Near the outlet, the water leaves
        if (a - 2.5).abs() > 0.2 {
            assert!(outward.abs() < 0.005 * fastest, "{a}: {outward}, {fastest} in the middle");
        }
    }
    let leaves: f64 = around(inlet, 0.5).iter().map(|(_, outward, arc)| outward * arc).sum();
    let enters = f64::from(flow / depth * SURFACE);
    assert!((leaves / enters - 1.0).abs() < 1e-3, "{leaves}, not {enters}");
}

/// Over a long time, gusts have, as their description says, the mean 0 and the standard deviation 1, and the two directions
/// do not follow each other.
#[test]
fn gusts_have_the_stated_spread() {
    for (seed, mean, height) in [(1, 3.0, 2.0), (7, 10.0, 10.0), (42, 0.8, 30.0)] {
        let n = 40_000;
        let at = |t: f32, part| {
            f64::from(Gusts::new(seed).unit(MetersPerSecond(mean), Meters(height), Seconds(t), part))
        };
        let (mut sum, mut square, mut product) = (0.0, 0.0, 0.0);
        for t in parts(0.0, 74_000.0, n).0 {
            let (along, across) = (at(t, 0), at(t, 1));
            sum += along;
            square += along * along;
            product += along * across;
        }
        let n = f64::from(n);
        assert!((sum / n).abs() < 0.02, "{seed}: mean {}", sum / n);
        assert!((square / n - 1.0).abs() < 0.03, "{seed}: variance {}", square / n);
        assert!((product / n).abs() < 0.03, "{seed}: covariance {}", product / n);
    }
}

/// In a calm, only convection stirs the air (free convection): the fluctuations do not depend on the friction of the wind,
/// fall with the height to the power −4/3 and grow with the heat to the power 4/3.
#[test]
fn heat_shimmer_of_free_convection() {
    let at = |z, flux, roughness| f64::from(shimmer::cn2(z, flux, MetersPerSecond(0.0), Celsius(25.0), roughness));
    let base = at(20.0, 200.0, 0.05);
    // A rougher ground has a stronger friction velocity for the same wind
    for (value, times) in [
        (at(20.0, 200.0, 0.1), 1.0),
        (at(160.0, 200.0, 0.05), 1.0 / 16.0),
        (at(20.0, 400.0, 0.05), 2.0_f64.powf(4.0 / 3.0)),
    ] {
        assert!((value / base / times - 1.0).abs() < 0.002, "{}, not {times}", value / base);
    }
}

/// A ray towards warm ground turns back before it reaches it if it is flatter than a critical angle. In air in level layers
/// this angle follows from the refractive index at the eye and at the ground alone (Snell's law), with the curvature of
/// the Earth added. The warmth of the ground is chosen so that the critical angle is 2% above or below that of the ray.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the layer takes f32")]
fn rays_turn_back_above_warm_ground() {
    let (eye, far, ground, celsius) = (1.5, 3000.0, 0.15, 25.0);
    let (heat_roughness, displacement, air) = (0.002, 0.1, 298.15);
    let index = |kelvin: f64, z: f64| 78e-6 * 1013.0 * (1.0 - 0.0342 * z / air) / kelvin;
    // The profile is logarithmic, from the ground at the roughness length to the air at 2 m
    let kelvin = |contrast: f64, z: f64| {
        air + contrast * (1.0 - ((z - displacement) / heat_roughness).ln() / (2.0 / heat_roughness).ln())
    };
    let critical = |contrast: f64| {
        let difference = index(kelvin(contrast, eye), eye) - index(kelvin(contrast, ground), ground);
        (2.0 * (difference + (eye - ground) / 6.371e6)).sqrt().to_degrees()
    };
    // In standard air, the ground nearer than the wall is seen below the foot of the wall
    let bend = 1.0 / 6.371e6 - 78e-6 * 1013.0 / (air * air) * (0.0342 - 0.0065);
    let foot = ((ground - eye) / far - bend * far / 2.0).atan().to_degrees();
    for (i, apparent) in mirage::APPARENT.into_iter().enumerate() {
        let angle = -f64::from(apparent);
        if !(0.08..0.22).contains(&angle) {
            continue;
        }
        for (times, turns_back) in [(1.02, true), (0.98, false)] {
            let (mut low, mut high) = (0.0, 100.0);
            for _ in 0..50 {
                let middle = f64::midpoint(low, high);
                (low, high) = if critical(middle) < angle * times { (middle, high) } else { (low, middle) };
            }
            let layer = mirage::Layer::builder()
                .contrast(low as f32)
                .heat_roughness(heat_roughness as f32)
                .canopy(ground as f32)
                .celsius(Celsius(celsius))
                .build();
            let seen = mirage::mirage(&layer, shimmer::Sight { eye: eye as f32, far: far as f32 });
            assert_eq!(f64::from(seen.source(i)) > foot, turns_back, "{apparent}°, {low} K");
        }
    }
}
