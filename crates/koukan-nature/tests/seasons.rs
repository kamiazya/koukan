//! Warmth and cold summed over the year (`season`), wet ground and light behind clouds (`sky`), against what their
//! documentation says.
#![cfg(feature = "season")]

use koukan_nature::{
    season::{
        foliage,
        spring::{self, BUD, CHERRY, DEEP_GREEN, FIREFLY, HYDRANGEA, LEAFED, Phase},
    },
    sky::{
        Weather, clouds, night_sky,
        normals::TSUKUBA,
        snowpack::usual_swing,
        veil::{self, SUNLIT_IN_RAIN},
        wet_ground::{self, GroundWater, LastRain},
    },
};
use koukan_util::units::{Degrees, EpochMillis, Meters, MetersPerSecond, Seconds, Share};

/// Day of year of a day in August to December (not a leap year).
fn day(month: usize, day: i32) -> i32 {
    [212, 243, 273, 304, 334][month - 8] + day
}

/// Every day counts by how much it is above the base, from February 1 to August 31.
#[test]
fn warmth_is_summed_day_by_day() {
    let with = |d: i32, anomaly: &dyn Fn(i32) -> f32| spring::warmth_with(&TSUKUBA, d, Meters(0.0), anomaly);
    // So warm that every day is above the base: one degree more adds one for each day
    for (d, days) in [(1, 0.0), (31, 0.0), (32, 1.0), (100, 69.0), (243, 212.0), (300, 212.0), (365, 212.0)] {
        let more = with(d, &|_| 21.0) - with(d, &|_| 20.0);
        assert!((more - days).abs() < 0.01, "{d}: {more}");
        assert!(with(d, &|_| -40.0).abs() < 1e-9);
    }
    // One warm day in April, one before February and one in September
    let base = with(300, &|_| 0.0);
    let one = |warm: i32| with(300, &|d| if d == warm { 7.0 } else { 0.0 }) - base;
    assert!((one(110) - 7.0).abs() < 0.01);
    assert!(one(31).abs() < 1e-6 && one(244).abs() < 1e-6);
    // The sum of one day alone
    let mean = TSUKUBA.daily_mean(32).0;
    assert!((with(32, &|_| 6.0) - (mean + 6.0 - spring::BASE)).abs() < 1e-5);

    // 100 m higher is 0.65 °C colder
    for d in [60, 120, 200] {
        let high = spring::warmth_with(&TSUKUBA, d, Meters(400.0), |_| 2.6);
        assert!((high - with(d, &|_| 0.0)).abs() < 0.01);
        assert!((spring::warmth_at(&TSUKUBA, d, Meters(400.0)) - spring::warmth(d, Meters(400.0))).abs() < 1e-9);
    }
}

/// Events fall on their dates in the lowland, and later higher up: about 40 days for 1000 m. Beech is delayed less.
#[test]
fn spring_climbs_the_mountain() {
    for event in [BUD, LEAFED, DEEP_GREEN, CHERRY, HYDRANGEA, FIREFLY] {
        assert_eq!(event.day_at(foliage::LOWLAND_M), event.lowland_day);
        assert!(event.day_at(Meters(500.0)) > event.lowland_day);
    }
    let late = BUD.day_at(Meters(1025.0)) - BUD.lowland_day;
    assert!((36..=44).contains(&late), "{late}");
    // At the summit of 875 m on May 18, and with the factor for beech in late April
    let summit = Meters(875.0);
    assert_eq!(BUD.day_at(summit), 138);
    let beech = BUD.day_at(spring::beech_elevation(&TSUKUBA, summit));
    assert!((111..=120).contains(&beech), "{beech}");
    assert!((spring::beech_elevation(&TSUKUBA, TSUKUBA.station_m) - TSUKUBA.station_m).0.abs() < 1e-6);
    let mut high = TSUKUBA;
    high.station_m = Meters(200.0);
    assert!((spring::beech_elevation(&high, Meters(300.0)).0 - 228.0).abs() < 1e-3);
}

/// Bare twigs until the buds open, then young leaves that open and turn deep green, in proportion to the warmth.
#[test]
fn leaves_open_and_deepen() {
    let m = Meters(300.0);
    let (bud, leafed, deep) = (BUD.day_at(m), LEAFED.day_at(m), DEEP_GREEN.day_at(m));
    for d in 1..=243 {
        assert_eq!(BUD.reached(d, m), d >= bud, "{d}");
        let bare = foliage::stage(d, m);
        assert!((bare - if d < bud { foliage::BARE } else { 0.0 }).abs() < 1e-9, "{d}");
        let warmth = spring::warmth(d, m);
        let part = |from: Phase, to: Phase| (warmth - from.sum()) / (to.sum() - from.sum());
        let want = match d {
            _ if d < bud => 0.0,
            _ if d < leafed => part(BUD, LEAFED),
            _ if d < deep => 1.0 + part(LEAFED, DEEP_GREEN),
            _ => 2.0,
        };
        assert!((spring::leafing(d, m) - want).abs() < 1e-5, "{d}: {want}");
    }
    // Where it stays too cold, September 1
    assert_eq!(BUD.day_at(Meters(5000.0)), day(9, 1));
}

/// Each day from September 1 counts by how much its lowest temperature is below 8 °C. The day swings less higher up.
#[test]
fn cold_is_summed_day_by_day() {
    // 60 °C·day color the leaves fully. In September the lowest is 4 °C below the mean
    let with = |d: i32, m: f32, anomaly: f32| foliage::cold_with(&TSUKUBA, d, Meters(m), |_| anomaly);
    for (days, from) in [(1, -20.0), (3, -20.0), (3, -21.0)] {
        let d = day(9, days);
        let want: f32 = (day(9, 1)..=d)
            .map(|d| 8.0 - (TSUKUBA.daily_mean(d).0 + from - 4.0))
            .sum::<f32>()
            / 60.0;
        assert!((with(d, 0.0, from) - want).abs() < 1e-5, "{days}: {want}");
    }
    assert!(with(day(8, 31), 0.0, -30.0).abs() < 1e-9);
    assert!((with(day(12, 31), 0.0, -30.0) - foliage::BARE).abs() < 1e-9);
    assert!((usual_swing(9) - 4.0).abs() < 1e-9);
    // At 875 m the mean is 5.6875 °C lower and the swing 2 °C smaller, above that no smaller
    for d in [day(10, 10), day(11, 1)] {
        assert!((with(d, 875.0, 0.0) - with(d, 0.0, 2.0 - 5.6875)).abs() < 1e-3);
        assert!((with(d, 437.5, 0.0) - with(d, 0.0, 1.0 - 2.843_75)).abs() < 1e-3);
        assert!((with(d, 1000.0, 0.0) - with(d, 0.0, 2.0 - 6.5)).abs() < 1e-3);
        assert!((foliage::cold_at(&TSUKUBA, d, Meters(300.0)) - with(d, 300.0, 0.0)).abs() < 1e-9);
    }
    // The dates of the calibration
    let reaches = |stage: f32, m: f32| foliage::day_in(&TSUKUBA, stage, Meters(m));
    assert_eq!(reaches(0.8, 50.0), day(11, 21));
    assert_eq!(reaches(0.5, 875.0), day(10, 29));
    assert_eq!(reaches(1.0, 875.0), day(11, 5));
    assert_eq!(reaches(99.0, 50.0), day(12, 31));
}

/// The tables for the lowland hold the same as the functions, and days outside the year count as its ends.
#[test]
fn the_lowland_tables() {
    for d in 1..=366 {
        let bits = |v: f32| v.to_bits();
        assert_eq!(bits(foliage::lowland(d)), bits(foliage::stage(d, foliage::LOWLAND_M)), "{d}");
        assert_eq!(bits(spring::lowland(d)), bits(spring::warmth(d, foliage::LOWLAND_M)), "{d}");
    }
    for (out, end) in [(0, 1), (-9, 1), (367, 366), (999, 366)] {
        assert!((foliage::lowland(out) - foliage::lowland(end)).abs() < 1e-9);
        assert!((spring::lowland(out) - spring::lowland(end)).abs() < 1e-9);
    }
}

/// Ground gets wet within seconds and dries within about a minute, and neither goes past the target.
#[test]
fn the_ground_follows_the_rain() {
    let water = |damp: f32, puddles: f32| GroundWater {
        damp: Share::new(damp),
        puddles: Share::new(puddles),
    };
    let near = |a: GroundWater, b: GroundWater| {
        (a.damp.get() - b.damp.get()).abs() < 1e-5 && (a.puddles.get() - b.puddles.get()).abs() < 1e-5
    };
    let (dry, wet) = (water(0.0, 0.0), water(1.0, 0.6));
    assert!(near(GroundWater::eased(None, wet, Seconds(0.0)), wet));
    assert!(near(GroundWater::eased(Some(dry), wet, Seconds(1.0)), water(0.2, 0.2)));
    assert!(near(GroundWater::eased(Some(dry), wet, Seconds(4.0)), water(0.8, 0.6)));
    assert!(near(GroundWater::eased(Some(wet), dry, Seconds(6.0)), water(0.9, 0.5)));
    assert!(near(GroundWater::eased(Some(wet), dry, Seconds(60.0)), dry));
    assert!(near(GroundWater::eased(Some(wet), dry, Seconds(-5.0)), wet));
    assert!(near(GroundWater::eased(Some(water(0.5, 0.5)), water(1.0, 0.0), Seconds(1.2)), water(0.74, 0.48)));
}

/// After rain the surface dries in an hour and a half, a shallow puddle in about three hours and a full one in six.
#[test]
fn puddles_outlast_the_wet_surface() {
    let start = EpochMillis(1_778_371_200_000);
    for (mm, fill, hours) in [(0.0, 0.3, 3.2), (1.0, 0.3, 3.2), (2.0, 0.5, 4.0), (4.0, 1.0, 6.0), (30.0, 1.0, 6.0)] {
        let raining = wet_ground::at(start, Some(mm), None);
        assert!((raining.damp.get() - 1.0).abs() < 1e-6 && (raining.puddles.get() - fill).abs() < 1e-6);
        for minutes in [0_u16, 30, 60, 90, 150, 192, 240, 300, 360, 2000] {
            let now = EpochMillis(start.0 + i64::from(minutes) * 60_000);
            let water = wet_ground::at(now, None, Some(LastRain { at_millis: start, mm }));
            let h = f32::from(minutes) / 60.0;
            assert!((water.damp.get() - (1.0 - h / 1.5).max(0.0)).abs() < 1e-5, "{mm} {minutes}");
            assert!((water.puddles.get() - fill * (1.0 - h / hours).max(0.0)).abs() < 1e-5, "{mm} {minutes}");
        }
    }
    assert_eq!(wet_ground::at(start, None, None), GroundWater::default());
}

/// The last light on a cloud is redder than any light before it. After it, the light fades into the shadow of the Earth.
#[test]
fn the_last_light_is_the_reddest() {
    for height in [0.0, 500.0, 2000.0, 6000.0, 11000.0] {
        let last = clouds::last_light(height);
        let edge = -clouds::dip(height);
        for up in [0.3, 1.0, 3.0, 10.0, 40.0] {
            let before = clouds::sunlight(Degrees(edge + up), height);
            assert!(last.r / last.b > before.r / before.b, "{height} {up}");
            assert!(last.r / last.g > before.r / before.g, "{height} {up}");
        }
        // The disc of the sun is 0.53° wide, so the last light comes when its lower edge touches the horizon. The light then
        // fades until the upper edge is gone
        let touching = clouds::sunlight(Degrees(edge + 0.265), height);
        assert!((last.r / touching.r - 1.0).abs() < 0.02 && (last.b / touching.b - 1.0).abs() < 0.04, "{height}");
        let mut brightest = last.r;
        for up in [0.1, 0.0, -0.1, -0.2] {
            let light = clouds::sunlight(Degrees(edge + up), height).r;
            assert!(light < brightest, "{height} {up}");
            brightest = light;
        }
        assert!(clouds::sunlight(Degrees(edge - 0.27), height).r.abs() < 1e-9);
        assert!(last.r > 0.0);
    }
}

#[test]
fn the_night_sky_at_a_given_brightness() {
    for sun in [-30.0, -15.0, -9.0, -4.0] {
        let hue = night_sky::ground(Degrees(sun));
        for luma in [0.001, 0.4] {
            let got = night_sky::ground_at(Degrees(sun), luma);
            assert!((got.luma() / luma - 1.0).abs() < 1e-5);
            assert!((got.r / got.b / (hue.r / hue.b) - 1.0).abs() < 1e-5);
            assert!((got.g / got.b / (hue.g / hue.b) - 1.0).abs() < 1e-5);
        }
    }
}

/// Direct light passes where the cloud has gaps: not through fog, a full layer of cloud, or the thick cloud of rain and
/// snow. Above the fog, only the cloud counts, and a cover that is not given for each layer is taken for the fog.
#[test]
fn light_through_fog_and_cloud() {
    let weather = |cloud: f32, haze: f32, falling: u8, layers_reported: bool| Weather {
        sun_elevation: Degrees(30.0),
        cloud: Share::new(cloud),
        haze: Share::new(haze),
        rain: falling == 1,
        drizzle: false,
        rainfall: Share::new(0.0),
        snowing: falling == 2,
        layers_reported,
        air_temp: None,
        wind: MetersPerSecond(1.0),
    };
    let is = |got: Share, want: f32| (got.get() - want).abs() < 1e-4;
    for layers in [true, false] {
        for falling in 0..3 {
            // Clear, thin cloud, and a full layer
            assert!(is(veil::direct(&weather(0.0, 0.0, falling, layers)), 1.0));
            assert!(is(veil::direct(&weather(0.6, 0.3, falling, layers)), 0.7));
            assert!(is(veil::direct(&weather(1.0, 0.0, falling, layers)), 0.0));
            assert!(is(veil::direct(&weather(0.0, 1.0, falling, layers)), 0.0));
            assert!(is(veil::above_fog(&weather(0.0, 1.0, falling, layers)), 1.0));
            // Fog, or little of it, under a full layer
            assert!(is(veil::above_fog(&weather(1.0, 0.3, falling, layers)), 0.0));
            let above = veil::above_fog(&weather(1.0, 0.9, falling, layers));
            assert!(is(above, if layers { 0.0 } else { 1.0 }));
            // Cloud that has gaps in dry weather hides the sun when it rains or snows
            let broken = f32::from(u8::from(falling == 0));
            for cloud in [SUNLIT_IN_RAIN, 0.9] {
                assert!(is(veil::direct(&weather(cloud, 0.0, falling, layers)), broken));
                assert!(is(veil::above_fog(&weather(cloud, 0.0, falling, layers)), broken));
            }
        }
        // Halfway to hidden by the cloud of rain and snow
        for falling in [1, 2] {
            assert!(is(veil::direct(&weather(0.7, 0.0, falling, layers)), 0.5));
            assert!(is(veil::above_fog(&weather(0.7, 0.0, falling, layers)), 0.5));
        }
        // Halfway into the layer without gaps
        assert!(is(veil::direct(&weather(0.975, 0.0, 0, layers)), 0.5));
        assert!(is(veil::above_fog(&weather(0.975, 0.0, 0, layers)), 0.5));
    }
}
