//! What the documentation of functions of the sky promises, for functions that nothing else in the tests calls.
#![cfg(feature = "sky")]

use koukan_nature::sky::{
    Place, Rgb, Srgb, aerial, clouds, corona,
    diary::{self, Diary, Entry},
    moon_color,
    report::SkyWeather,
    sidereal, situation, sky_light,
    snowpack::Snowpack,
    stars, sun, white_balance,
};
use koukan_util::units::{Celsius, Degrees, EpochMillis, Km, MetersPerSecond, Millis, Share};

const TOKYO: Place = Place { latitude: 35.68, longitude: 139.77 };
/// 2026-05-10 00:00 UTC.
const START: EpochMillis = EpochMillis(1_778_371_200_000);
const DAY: Millis = Millis(86_400_000);

fn close(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

#[test]
fn recolor_turns_one_colour_into_the_other() {
    let (from, to) = (Srgb::new(0.2, 0.5, 0.9), Srgb::new(0.7, 0.4, 0.1));
    let got = from.to_linear().times(Rgb::recolor(from, to));
    let want = to.to_linear();
    assert!(close(got.r, want.r, 1e-6) && close(got.g, want.g, 1e-6) && close(got.b, want.b, 1e-6));
}

#[test]
fn the_balance_can_be_undone() {
    let c = Rgb::new(0.3, 0.5, 0.2);
    for t in [-1.0, -0.4, 0.0, 0.7, 1.0] {
        let got = white_balance::apply(white_balance::undo(c, t), t);
        assert!(close(got.r, c.r, 1e-5) && close(got.g, c.g, 1e-5) && close(got.b, c.b, 1e-5), "{t}: {got:?}");
    }
}

/// Before the sun crosses the meridian it rises, and after that it sinks.
#[test]
fn the_sun_rises_in_the_morning() {
    let minute = Millis(60_000);
    let mut mornings = 0;
    for i in 0..1000 {
        let at = START + i * Millis(3_333_333);
        let rise = sun::elevation(TOKYO, at + minute).0 - sun::elevation(TOKYO, at).0;
        if rise.abs() > 0.01 {
            assert_eq!(sun::is_morning(TOKYO, at), rise > 0.0, "{at:?}");
            mornings += i32::from(rise > 0.0);
        }
    }
    assert!((400..600).contains(&mornings), "{mornings}");
}

#[test]
fn the_light_of_sun_moon_and_stars_adds_up() {
    let (day, full, up) = (Degrees(20.0), 0.5, Degrees(40.0));
    let want = sky_light::sun(day) + sky_light::moon(full, up) + sky_light::STARLIGHT;
    assert!(close(sky_light::lux(day, full, up) / want, 1.0, 1e-6));
    let dark = sky_light::lux(Degrees(-90.0), 0.0, Degrees(-90.0));
    assert!(close(dark / sky_light::STARLIGHT, 1.0, 1e-3), "{dark}");
}

#[test]
fn a_low_moon_is_dimmer() {
    assert!(close(moon_color::dimming(Degrees(90.0)), 1.0, 1e-3));
    let mut before = 1.1;
    for e in [90.0, 60.0, 30.0, 10.0, 3.0, 0.0] {
        let now = moon_color::dimming(Degrees(e));
        assert!(now < before && now > 0.0, "{e}: {now}");
        before = now;
    }
}

/// The part of the extinction (green) that is due to aerosols shrinks by the share that is washed out.
#[test]
fn washed_air_keeps_the_rayleigh_part() {
    let rayleigh = aerial::RAYLEIGH_PER_KM[1] / 1000.0;
    for km in [5.0, 25.0, 100.0] {
        let aerosol = |km: Km| aerial::extinction(km)[1] - rayleigh;
        for washed in [0.0, 0.3, 1.0] {
            let got = aerosol(aerial::washed_km(Km(km), Share::new(washed)));
            assert!(close(got / aerosol(Km(km)), 1.0 - washed, 1e-3), "{km} {washed}: {got}");
        }
    }
}

/// The sum of the density of the haze, exp(−z / height), in thin layers.
#[test]
fn the_depth_of_haze_sums_its_density() {
    for height in [0.0_f32, 100.0, 1500.0, 9000.0] {
        let step = f64::from(height) / 10_000.0;
        let sum: f64 = (0..10_000)
            .map(|i| (-(f64::from(i) + 0.5) * step / f64::from(aerial::HAZE_HEIGHT)).exp() * step)
            .sum();
        let got = f64::from(aerial::haze_depth(height));
        assert!((got - sum).abs() <= 1e-4 * sum, "{height}: {got} {sum}");
    }
}

#[test]
fn haze_glows_only_in_sunlit_air() {
    let (km, ridge) = (Km(20.0), Degrees(5.0));
    let share = aerial::aerosol_share(km).get();
    for (sun, want) in [(4.4, 0.0), (5.0, share / 2.0), (5.6, share)] {
        let got = aerial::forward_strength(km, Degrees(sun), ridge).get();
        assert!(close(got, want, 1e-6), "{sun}: {got}");
    }
}

#[test]
fn the_kinds_of_cloud_keep_the_cover() {
    let kinds = |mid: f32, high: f32| {
        let decks = clouds::CloudDecks { low: 0.3, mid, high };
        clouds::kinds(decks)
    };
    for mid in [0.0, 0.2, 0.7, 1.0] {
        for high in [0.0, 0.2, 0.7, 1.0] {
            let k = kinds(mid, high);
            assert!(close(k.low.get(), 0.3, 1e-6));
            assert!(close(k.altocumulus.get() + k.altostratus.get(), mid, 1e-6), "{mid} {high}");
            assert!(close(k.cirrus.get() + k.cirrostratus.get(), high, 1e-6), "{mid} {high}");
        }
    }
    let (sparse, middle, both) = (kinds(0.3, 0.3), kinds(0.9, 0.0), kinds(0.7, 0.7));
    assert!(close(sparse.altostratus.get(), 0.0, 0.0) && close(sparse.cirrostratus.get(), 0.0, 0.0));
    assert!(close(middle.altocumulus.get(), 0.0, 1e-6));
    // The same middle cover, with and without high clouds: a front makes sheets
    assert!(both.altostratus.get() > kinds(0.7, 0.0).altostratus.get());
}

#[test]
fn snow_bands_need_cold_wind_and_broken_clouds() {
    let cold = clouds::BandWeather::builder()
        .low(Share::new(0.6))
        .air(Celsius(-5.0))
        .dew(Celsius(-10.0))
        .wind(MetersPerSecond(12.0))
        .snowing(false)
        .rain(false)
        .build();
    let but = |change: fn(&mut clouds::BandWeather)| {
        let mut w = cold;
        change(&mut w);
        w
    };
    let bands = clouds::snow_bands(cold);
    assert!(bands.amount > 0.5, "{bands:?}");
    assert!(bands.base < bands.top);
    for (why, w) in [
        ("rain", but(|w| w.rain = true)),
        ("no temperature", but(|w| w.air = None)),
        ("no dew point", but(|w| w.dew = None)),
        ("warm", but(|w| w.air = Some(Celsius(10.0)))),
        ("calm", but(|w| w.wind = MetersPerSecond(0.0))),
        ("full cover", but(|w| w.low = Share::FULL)),
        ("no low clouds", but(|w| w.low = Share::NONE)),
    ] {
        assert!(close(clouds::snow_bands(w).amount, 0.0, 0.0), "{why}");
    }
    let faint = clouds::snow_bands(but(|w| w.snowing = true));
    assert!(faint.amount > 0.0 && faint.amount < bands.amount);
    // Colder air makes taller clouds
    let top = |air: fn(&mut clouds::BandWeather)| clouds::snow_bands(but(air)).top;
    let tops = [
        top(|w| w.air = Some(Celsius(0.0))),
        top(|w| w.air = Some(Celsius(-4.0))),
        top(|w| w.air = Some(Celsius(-8.0))),
    ];
    // From 2 km in weak to 3.5 km in strong cold air, as the source says
    assert!(close(tops[0], 2000.0, 1.0) && close(tops[2], 3500.0, 1.0), "{tops:?}");
    assert!(tops[0] + 500.0 < tops[1] && tops[1] + 500.0 < tops[2], "{tops:?}");
    // The base is higher in drier air
    let dry = clouds::snow_bands(but(|w| w.dew = Some(Celsius(-12.0))));
    let slope = (dry.base - bands.base) / 2.0;
    assert!((120.0..=125.0).contains(&slope), "{slope} m for each degree: {bands:?} {dry:?}");
}

/// The table is cached: asking for another day must not give the table of the day before.
#[test]
fn the_corona_of_a_day() {
    for day in [10, 11, 10] {
        assert_eq!(corona::table_of_day(day), corona::table(corona::droplets(day).1), "{day}");
    }
}

/// Straight up, the declination is the latitude and the right ascension is the sidereal time. The pole is as high above
/// the north horizon as the latitude, the south horizon is on the meridian too, and the equator crosses the horizon in the west 90 degrees after the meridian.
#[test]
fn directions_in_the_scene_and_on_the_sky() {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let (latitude, time) = (35.68_f32, 4.0_f32);
    let turn = stars::equatorial_from_scene(latitude, time);
    let (ra, dec) = stars::to_equatorial(&turn, [0.0, 1.0, 0.0]);
    assert!(close(ra, time, 1e-5) && close(dec, latitude.to_radians(), 1e-5), "{ra} {dec}");
    let (sin, cos) = latitude.to_radians().sin_cos();
    let (_, dec) = stars::to_equatorial(&turn, [0.0, sin, cos]);
    assert!(close(dec, FRAC_PI_2, 1e-3), "{dec}");
    let (ra, dec) = stars::to_equatorial(&turn, [0.0, 0.0, -1.0]);
    assert!(close(ra, time, 1e-5) && close(dec, latitude.to_radians() - FRAC_PI_2, 1e-5), "{ra} {dec}");
    let (ra, dec) = stars::to_equatorial(&turn, [1.0, 0.0, 0.0]);
    assert!(close(ra, (time - FRAC_PI_2).rem_euclid(TAU), 1e-5) && close(dec, 0.0, 1e-5), "{ra} {dec}");
}

/// The sun seen in the scene at noon and in the evening has the same declination.
#[test]
#[expect(clippy::cast_possible_truncation, reason = "the functions take f32")]
fn the_sun_keeps_its_declination() {
    let declination = |at: EpochMillis| {
        let turn = stars::equatorial_from_scene(TOKYO.latitude as f32, sidereal(TOKYO, at) as f32);
        let (sin, cos) = sun::elevation(TOKYO, at).0.to_radians().sin_cos();
        let (west, south) = sun::azimuth(TOKYO, at).0.sin_cos();
        stars::to_equatorial(&turn, [(cos * west) as f32, sin as f32, (-cos * south) as f32]).1
    };
    let noon = declination(START + Millis(3 * 3_600_000));
    let evening = declination(START + Millis(9 * 3_600_000));
    // 17.6 degrees on 10 May. It grows by 0.26 degrees a day
    assert!(close(noon.to_degrees(), 17.6, 0.2), "{}", noon.to_degrees());
    assert!(close(evening, noon, 0.003), "{evening} {noon}");
}

#[test]
fn an_empty_diary_has_no_snow() {
    let none = diary::snowpack_at(&Diary::default(), START, None, Millis::ZERO);
    assert_eq!(none, Snowpack::default());
}

/// In winter, when snow stays. Snow older than the time to keep does not count.
#[test]
fn the_snowpack_starts_with_the_diary() {
    let january = EpochMillis(1_768_435_200_000); // 2026-01-15 00:00 UTC
    let snow = |days: i64| {
        Entry::builder()
            .at_millis(january - days * DAY)
            .weather(SkyWeather::Snow)
            .rain_mm(5.0)
            .air(Celsius(-3.0))
            .build()
    };
    let at = |d: &Diary| diary::snowpack_at(d, january, Some(TOKYO), Millis::ZERO);
    let since =
        |d: &Diary, from| diary::advance(d, Snowpack::default(), from, january, Some(TOKYO), Millis::ZERO);
    let recent = Diary::new(vec![snow(1)]);
    assert_ne!(at(&recent), Snowpack::default());
    assert_eq!(at(&recent), since(&recent, recent.start().unwrap()));
    let old = Diary::new(vec![snow(8), snow(1)]);
    assert_eq!(at(&old), since(&old, january - diary::KEEP_MILLIS));
    assert_ne!(at(&old), since(&old, old.start().unwrap()));
}

/// 1 for 36 hours from local midnight of the first day, and 0 from 72 hours.
#[test]
fn the_first_snow_of_the_season() {
    let offset = Millis(9 * 3_600_000);
    let first = 20_000_i64;
    let at = |hours: i64, days: &[i64]| {
        let now = EpochMillis(first * 86_400_000 + hours * 3_600_000) - offset;
        situation::at(&Diary::default(), now, offset, days).first_snow.get()
    };
    for days in [&[first][..], &[first + 1, first], &[first - situation::SNOW_SEASON_GAP, first]] {
        assert!(close(at(0, days), 1.0, 0.0) && close(at(36, days), 1.0, 0.0), "{days:?}");
        let half = at(54, days);
        assert!(half > 0.0 && half < 1.0, "{days:?}: {half}");
        assert!(close(at(71, days), 0.0, 0.01) && close(at(72, days), 0.0, 0.0), "{days:?}");
    }
    for (why, hours, days) in [
        ("no snow", 12, &[][..]),
        ("snow later", -1, &[first]),
        ("snow this season", 12, &[first - situation::SNOW_SEASON_GAP + 1, first]),
    ] {
        assert!(close(at(hours, days), 0.0, 0.0), "{why}");
    }
}
