//! Values of the formulas of each field at a few inputs, compared with `values.txt`.
//!
//! The file was recorded from this code, so the test shows that a value changed, not that the value is right. After an
//! intended change, record again and say in the pull request which lines changed and why:
//!
//! ```text
//! cargo test -p koukan-nature --all-features --test values -- --ignored --nocapture | grep '^= ' > crates/koukan-nature/tests/values.txt
//! ```
//!
//! Numbers may differ by [`RELATIVE`] (or [`ABSOLUTE`] near zero, but at most a thousandth of the recorded value unless that
//! is 0), because `sin`, `exp` and the like differ in the last bits between platforms.
#![cfg(all(
    feature = "sky",
    feature = "water",
    feature = "season",
    feature = "plant",
    feature = "motion"
))]

use std::fmt::Debug;

use koukan_nature::motion::diel::{self, Light, Rhythm};
use koukan_nature::motion::parts::Region;
use koukan_nature::motion::school::{School, Schooling};
use koukan_nature::motion::turning::{self, Turning};
use koukan_nature::motion::{clock, swim};
use koukan_nature::plant::{Branching, Leafing, Part, Plant, Stage, Tuft};
use koukan_nature::season::{foliage, spring};
use koukan_nature::sky::atmosphere::Atmosphere;
use koukan_nature::sky::normals::TSUKUBA;
use koukan_nature::sky::snowpack::{self, Air, Snowpack};
use koukan_nature::sky::{
    Rgb, Weather, aerial, almanac, cloud_shadow, clouds, corona, day_moon, fog, illuminant, moon_shape, night_sky,
    rainbow, rays, shimmer, stars, twilight, virga, wet_ground, white_balance,
};
use koukan_nature::water::current::Current;
use koukan_nature::water::grid::GridWater;
use koukan_nature::water::optics::Water;
use koukan_nature::water::ripple::{self, Ripples};
use koukan_nature::water::wind_ripples::{self, Fetch};
use koukan_nature::water::{drift, pearl, vortex, wind_sea};
use koukan_nature::wind::{Gusts, aloft, profile};
use koukan_util::units::{Bearing, Celsius, Degrees, Km, Meters, MetersPerSecond, Seconds, Share};

const RELATIVE: f64 = 2e-5;
const ABSOLUTE: f64 = 1e-6;

struct Table(Vec<String>);

impl Table {
    /// One line: the name, then the values in their `Debug` form.
    fn row(&mut self, name: &str, value: impl Debug) {
        self.0.push(format!("= {name} {value:?}"));
    }
}

fn share(x: f32) -> Share {
    Share::new(x)
}

fn season(t: &mut Table) {
    for day in [250, 290, 310, 330, 350] {
        t.row("foliage", [50.0, 400.0, 875.0].map(|h| foliage::stage(day, Meters(h))));
        t.row("foliage bands", foliage::bands(day));
    }
    t.row(
        "foliage day",
        [0.2, 0.5, 0.8, 1.0].map(|s| foliage::day_in(&TSUKUBA, s, Meters(300.0))),
    );
    for day in [40, 80, 100, 130, 160, 200] {
        t.row("warmth", [20.0, 400.0, 875.0].map(|h| spring::warmth(day, Meters(h))));
        t.row(
            "leafing",
            [
                spring::leafing(day, Meters(300.0)),
                spring::swelling(day, Meters(300.0)),
            ],
        );
    }
    for p in [
        spring::BUD,
        spring::LEAFED,
        spring::DEEP_GREEN,
        spring::CHERRY,
        spring::HYDRANGEA,
        spring::FIREFLY,
    ] {
        t.row("spring day", [20.0, 300.0, 700.0].map(|h| p.day_at(Meters(h))));
    }
    t.row("normal", [1, 60, 120, 200, 300, 365].map(|d| TSUKUBA.daily_mean(d)));
}

fn air(t: &mut Table) {
    for haze in [0.0, 0.3, 0.9] {
        let km = aerial::visibility_km(share(haze), Some(share(0.8)));
        t.row("visibility", (km, aerial::extinction(km), aerial::aerosol_share(km)));
        t.row("through", aerial::through(Meters(7000.0), km, aerial::Style::PHYSICAL));
    }
    t.row("humidity", aerial::humidity(Celsius(20.0), Celsius(12.0)));
    t.row("virga humidity", virga::relative_humidity(Celsius(20.0), Celsius(12.0)));
    t.row("rain", [0.1, 0.5, 1.0].map(|r| aerial::rain_millimetres(share(r))));
    t.row("phase", [-1.0, 0.0, 0.5, 1.0].map(aerial::phase));
    for el in [-8.0, -2.0, 1.0, 10.0, 60.0] {
        let sun = Degrees(el);
        t.row(
            "airlight",
            (
                aerial::airlight(sun),
                aerial::light(sun, 500.0, Rgb::new(0.2, 0.3, 0.5)),
            ),
        );
        t.row("night", (night_sky::twilight(sun), night_sky::ground(sun)));
        t.row("antitwilight", twilight::antitwilight(sun));
        t.row("tint", illuminant::tint(sun));
        t.row(
            "rays",
            (
                rays::Slab::of(Km(20.0), Meters(1200.0), sun, share(0.4)),
                rays::fill(sun),
            ),
        );
        t.row("cloud sunlight", clouds::HEIGHTS.map(|h| clouds::sunlight(sun, h)));
        t.row("day moon", day_moon::contrast(sun, Degrees(40.0), 0.25, 2.5));
    }
    t.row(
        "white balance",
        (
            white_balance::apply(Rgb::new(0.4, 0.5, 0.6), -0.4),
            white_balance::temperature_of(Rgb::new(0.4, 0.5, 0.6)),
        ),
    );
    let mut weather = Weather {
        sun_elevation: Degrees(50.0),
        cloud: share(0.2),
        haze: share(0.1),
        rain: false,
        drizzle: false,
        rainfall: share(0.0),
        snowing: false,
        layers_reported: true,
        air_temp: Some(Celsius(28.0)),
        wind: MetersPerSecond(3.0),
    };
    for ground in [shimmer::Ground::PADDY, shimmer::Ground::DRY] {
        t.row("heat flux", shimmer::heat_flux(&weather, ground));
        let sight = shimmer::Sight { eye: 1.6, far: 2000.0 };
        t.row("shimmer", shimmer::shimmer(&weather, ground, sight, Celsius(15.0)));
    }
    t.row(
        "cn2",
        [1.0, 10.0].map(|z| shimmer::cn2(z, 200.0, MetersPerSecond(3.0), Celsius(25.0), 0.05)),
    );
    weather.rain = true;
    weather.rainfall = share(0.4);
    t.row("precipitation", aerial::precipitation_per_km(&weather));
    let layer = fog::layer(share(0.6));
    t.row(
        "fog",
        (
            layer,
            layer.column(Meters(30.0)),
            layer.depth(0.1, Meters(10.0), Meters(800.0)),
        ),
    );
}

fn sky(t: &mut Table) {
    let atmosphere = Atmosphere::new(Km(30.0));
    for sun in [-6.0, 2.0, 45.0] {
        for (el, az) in [(2.0, 0.0), (20.0, 90.0), (80.0, 180.0)] {
            t.row("radiance", atmosphere.radiance(Degrees(el), Degrees(az), Degrees(sun)));
        }
    }
    t.row("night glow", atmosphere.night_glow(Degrees(30.0)));
    t.row("cumulus base", clouds::cumulus_base(Celsius(30.0), Celsius(20.0)));
    for (air, dew) in [(32.0, 24.0), (15.0, 3.0)] {
        let c = clouds::convection(0.4, Degrees(60.0), Some(Celsius(air)), Some(Celsius(dew)));
        t.row("convection", (c, c.tower_shape()));
    }
    t.row(
        "cloud side",
        (clouds::tower_side(200), clouds::tower_toward(200), clouds::dip(8000.0)),
    );
    t.row("cloud reach", clouds::reach(4000.0, Degrees(10.0), Degrees(30.0)));
    t.row(
        "cloud shade",
        [0.0, 0.3, 0.7].map(|d| cloud_shadow::shade(share(0.5), d)),
    );
    t.row("cloud pace", cloud_shadow::pace(MetersPerSecond(5.0)));
    t.row(
        "sun factor",
        cloud_shadow::sun_factor(share(0.5), share(0.7), share(0.8)),
    );
    t.row("corona", [0.5, 2.0, 5.0].map(|u| corona::color(u, 0.1)));
    t.row("droplets", [1, 100, 250].map(corona::droplets));
    t.row("rainbow drop", [0.5, 5.0, 30.0].map(rainbow::drop_size));
    let glow = rainbow::glow_table(0.5);
    t.row(
        "rainbow",
        [0, glow.len() / 4, glow.len() / 2, glow.len() - 1].map(|i| glow[i]),
    );
    t.row(
        "milky way",
        [(4.6, -0.5), (1.5, 0.3), (3.3, 0.5)].map(|(ra, dec)| stars::milky_way(ra, dec)),
    );
    t.row("star limit", [18.0, 20.0, 21.5].map(stars::naked_eye_limit));
    t.row("star dimmed", [3.0, 20.0, 90.0].map(|e| stars::dimmed(Degrees(e))));
    t.row("moon", [0.0, 0.17, 0.5, 0.75].map(moon_shape::illumination));
    t.row("virga speed", [0.2, 1.0, 4.0].map(virga::drop_speed));
    t.row("virga", virga::shaft(1.0, Some(Celsius(25.0)), Some(Celsius(10.0))));
    t.row("calendar", [0, 11_016, 20_813].map(almanac::civil));
    t.row(
        "wet ground",
        [0.2, 1.0, 5.0].map(|mm| (wet_ground::fill(mm), wet_ground::dry_hours(wet_ground::fill(mm)))),
    );
    let mut snow = Snowpack::default();
    for hour in 0..48 {
        let falling = hour < 24;
        let (temp, snowfall, sun) = if falling { (-2.0, 0.6, -10.0) } else { (4.0, 0.0, 30.0) };
        let air = Air {
            temp: Celsius(temp),
            snowfall: share(snowfall),
            rain: share(0.0),
            sun: Degrees(sun),
            cloud: share(0.3),
        };
        snow.step(1.0, &air);
        if hour % 12 == 11 {
            t.row("snow", snow);
        }
    }
    t.row("dew", (1..=12).map(snowpack::usual_dew).collect::<Vec<_>>());
}

fn wind(t: &mut Table) {
    t.row("ruffle", [0.5, 3.0, 9.0].map(|u| profile::ruffle(MetersPerSecond(u))));
    for h in [0.5, 2.0, 10.0, 40.0] {
        let mean = profile::mean_at(MetersPerSecond(5.0), Meters(h), 0.3);
        t.row(
            "wind",
            (
                mean,
                profile::intensity(Meters(h)),
                Gusts::new(7).at(mean, Meters(h), Seconds(12.5), Meters(3.0)),
            ),
        );
    }
    t.row(
        "aloft",
        [500.0, 4000.0, 9000.0].map(|h| aloft::aloft(Bearing::new(Degrees(200.0)), MetersPerSecond(4.0), h, 30)),
    );
}

fn water(t: &mut Table) {
    for wavelength in [0.005, 0.017, 0.1, 2.0] {
        t.row(
            "ripple",
            (
                ripple::omega(wavelength),
                ripple::phase_speed(wavelength),
                ripple::group_speed(wavelength),
            ),
        );
    }
    let ripples = Ripples::new(0.5);
    t.row("ring", (ripples.grow(1.0), ripples.start(1.0), Ripples::life(1.0)));
    for u in [2.0, 6.0, 12.0] {
        let u = MetersPerSecond(u);
        t.row(
            "sea",
            (
                wind_sea::fetch_limited(u, Meters(2000.0)),
                wind_sea::capillary_variance(u, u, Meters(2000.0)),
            ),
        );
        t.row(
            "wind ripples",
            wind_ripples::slope(
                u,
                Fetch {
                    distance: Meters(20.0),
                    height: Meters(0.5),
                    shelter: 0.3,
                },
            ),
        );
    }
    let water = Water::new(5.0, 0.4);
    t.row(
        "optics",
        (
            water.seen(1.5),
            water.reflectance(),
            water.scatter(),
            water.unscattered(1.5),
        ),
    );
    t.row("vortex", vortex::lamb_oseen(0.3, 0.05, (0.04, 0.02)));
    let current = Current::new(3.0, ([-2.0, 0.5], 0.8), 0.02, 0.6, 1.0);
    t.row(
        "current",
        [(0.0, 0.0), (1.5, -1.0), (-1.8, 0.6)].map(|(x, z)| current.at(x, z)),
    );
    t.row("bubble", [0.3, 1.0, 5.0].map(drift::rise_speed));
    t.row("pearl", pearl::still_rise(1.0, 0.7, 9));
    let mut grid = GridWater::physical(1.0, ripples, 48);
    grid.poke(0.2, -0.1, 0.01);
    for _ in 0..20 {
        grid.advance(Seconds(grid.step()));
    }
    t.row(
        "grid",
        (
            grid.step(),
            grid.kernel(),
            grid.energy(),
            grid.height_at(0.3, 0.0),
            grid.height_at(-0.2, 0.1),
        ),
    );
}

/// The number of strands of each part, the box, and the middle strand.
fn shape(plant: &Plant) -> impl Debug + use<> {
    let count = |part: Part| plant.strands.iter().filter(|s| s.part == part).count();
    (
        [count(Part::Stem), count(Part::Leaf), count(Part::Bloom)],
        plant.bounds(),
        plant.strands[plant.strands.len() / 2].clone(),
    )
}

fn life(t: &mut Table) {
    let tuft = Tuft {
        culms: (8, 14),
        clump: Meters(0.1),
        height: (Meters(1.2), Meters(1.8)),
        lean: 18.0,
        leaves: 5,
        leaf: (Meters(0.6), Meters(0.015)),
        droop: 0.6,
        bloom: (Meters(0.25), 12),
        spread: 30.0,
    };
    let stage = Stage::builder()
        .shoot(0.9)
        .heading(0.8)
        .open(0.5)
        .green(0.7)
        .old(0.2)
        .build();
    t.row("tuft", shape(&tuft.grow(stage, 3)));
    let tree = Branching {
        trunk: (Meters(1.0), Meters(1.4)),
        girth: Meters(0.08),
        orders: 3,
        children: (2, 3),
        angle: 40.0,
        ratio: 0.7,
        droop: 0.2,
        rise: 0.3,
        zigzag: 8.0,
        node: (Meters(0.04), (3, 5)),
        leaf: (Meters(0.1), Meters(0.08)),
        blossom: (Meters(0.03), 3),
        lobes: 5,
        level: 0.5,
        light_need: share(0.5),
    };
    let leafing = Leafing {
        leaves: 0.8,
        blooms: 0.4,
        turn: 0.3,
        shed: 0.2,
        unfold: 0.9,
    };
    t.row("tree", shape(&tree.grow(leafing, 5)));
    for turning in Turning::ALL {
        t.row(
            "turning",
            (
                turning.radius(),
                turning.gain(),
                turning.ease(),
                turning::max_rate(0.4, 0.2, turning),
            ),
        );
    }
    for rhythm in [Rhythm::Diurnal, Rhythm::Nocturnal, Rhythm::Crepuscular, Rhythm::Always] {
        t.row(
            "activity",
            [(1.0, 0.0), (0.4, 0.7), (0.0, 0.0)].map(|(day, dusk)| diel::activity(rhythm, Light { day, dusk })),
        );
    }
    t.row("wrap", [-4.0, 0.5, 7.0].map(swim::wrap));
    let mut x = 0.0;
    clock::ease(&mut x, 1.0, 2.0, Seconds(0.1));
    t.row(
        "ease",
        (
            x,
            clock::per_frame(0.1, Seconds(0.05)),
            clock::beat(0.2, 0.4, 0.2, 1.2, Seconds(0.1)),
        ),
    );
    let region = Region {
        center: [0.0, 1.0, 0.0],
        half: [3.0, 0.8, 2.0],
    };
    let mut school = School::new(
        11,
        12,
        region,
        &Schooling {
            length: 0.2,
            cruise: 1.5,
        },
    );
    for _ in 0..60 {
        school.update(Seconds(1.0 / 30.0));
    }
    t.row(
        "school",
        [0, 5, 11].map(|i| (school.fish()[i].pos, school.fish()[i].heading())),
    );
}

fn table() -> Vec<String> {
    let mut t = Table(Vec::new());
    season(&mut t);
    air(&mut t);
    sky(&mut t);
    wind(&mut t);
    water(&mut t);
    life(&mut t);
    t.0
}

/// Splits a line into its numbers and the text around them.
fn split(line: &str) -> (String, Vec<f64>) {
    let (mut text, mut numbers) = (String::new(), Vec::new());
    for word in line.split_inclusive([' ', ',', '(', ')', '[', ']', '{', '}']) {
        let (body, end) = word.split_at(word.trim_end_matches([' ', ',', '(', ')', '[', ']', '{', '}']).len());
        if let Ok(x) = body.parse::<f64>() {
            numbers.push(x);
            text.push('#');
        } else {
            text.push_str(body);
        }
        text.push_str(end);
    }
    (text, numbers)
}

#[test]
fn the_recorded_values_hold() {
    let now = table();
    let recorded: Vec<&str> = include_str!("values.txt").lines().collect();
    assert_eq!(now.len(), recorded.len(), "number of lines");
    let mut changed = Vec::new();
    for (got, want) in now.iter().zip(recorded) {
        let ((text, a), (text_recorded, b)) = (split(got), split(want));
        let near = |(a, b): (&f64, &f64)| {
            let small = if *b == 0.0 { ABSOLUTE } else { ABSOLUTE.min(b.abs() / 1000.0) };
            (a - b).abs() <= small.max(RELATIVE * a.abs().max(b.abs()))
        };
        if text != text_recorded || a.len() != b.len() || !a.iter().zip(&b).all(near) {
            changed.push(format!("recorded {want}\n     now {got}"));
        }
    }
    assert!(
        changed.is_empty(),
        "{} lines changed:\n{}",
        changed.len(),
        changed.join("\n")
    );
}

/// Prints the lines of `values.txt` (see the top of this file).
#[test]
#[ignore = "prints the values to record"]
fn print_the_values() {
    for line in table() {
        println!("{line}");
    }
}
