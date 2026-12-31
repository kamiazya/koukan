# koukan-nature

The physics of nature for drawing outdoor scenes. Choose fields by feature (nothing is on by default). No `unsafe` code.
Random numbers come from `rng` in `koukan-util`.

## Fields

| Feature | Contents |
|---|---|
| `sky` | positions of the sun and moon, calendar, thickness of the air, brightness at the ground, color of the clear sky (scattering), clouds, fog, rainbows, coronas and iridescent clouds, antitwilight, color of twilight, night sky and stars, color temperature, snow depth and normal temperatures, formulas that take weather (heat shimmer, mirages, sunlight through clouds) |
| `water` | height field of a water surface (superposed waves), ripples, vortices, wind waves and wavelets, attenuation of light in water (includes `wind`) |
| `wind` | wind speed by height (log law), turbulence intensity and spectrum (Eurocode), a field of gusts determined by a seed |
| `season` | autumn coloring of deciduous trees (accumulated cold), accumulated spring warmth (budburst, flowers, emergence of fireflies) (includes `sky`) |
| `plant` | plant shapes: stems, leaves and blooms grown from a growth form and a growth stage |
| `motion` | a swimming body, minds and their parts (Reynolds steering), schools (boids), clocks, activity by day and night, turning along arcs |
| `watch` | checks the turning rule at every step and panics if it is broken (for tests and development tools; includes `motion`) |
| `wesl` | provides the shader parts of the chosen fields as WESL packages (`koukan_sky`, `koukan_water`) |
| `gpu` | steps the water height field with wgpu compute, and draws the light at the bottom from its slopes (adds wgpu) |

```toml
[dependencies]
koukan-nature = { git = "https://github.com/kamiazya/koukan", rev = "<commit>", features = ["sky"] }
koukan-util = { git = "https://github.com/kamiazya/koukan", rev = "<commit>", features = ["units"] }
```

Replace `<commit>` with the full hash of a commit of `main`, the same one in both lines. The types for units (`Degrees`,
`Meters`, ...) are in `koukan-util`. It needs Rust 1.97.1 or later. The examples below for water and seasons need the features
`water` and `season`.

## Examples

### Sky: elevation of the sun

```rust
use koukan_nature::sky::{Place, sun};
use koukan_util::units::EpochMillis;

let tokyo = Place { latitude: 35.68, longitude: 139.77 };
let noon = EpochMillis(1_782_010_800_000); // 2026-06-21 12:00 JST
assert!(sun::elevation(tokyo, noon).0 > 70.0);
// Bearings are clockwise from north (near south at midday)
assert!((sun::bearing(tokyo, noon).degrees().0 - 180.0).abs() < 30.0);
```

[How exact this is, and how to check it or a sunrise yourself](../../docs/how-to-guides/check-the-sun.md).
[Other numbers of the sky](../../docs/reference/accuracy.md).

### Sky: color of the clear sky

Computes the sky color in each view direction from scattering in the air. The visibility (how hazy the air is) changes how
white the sky looks.

```rust
use koukan_nature::sky::{aerial, atmosphere::Atmosphere};
use koukan_util::units::{Degrees, Share};

// Haze of 0.2 (0 is clear air, 1 is dense haze)
let air = Atmosphere::new(aerial::visibility_km(Share::new(0.2), None));
let sunset = air.sky_view(Degrees(2.0), None);
// The horizon toward the sun is redder than the opposite side
let toward = sunset.at(Degrees(3.0), Degrees(0.0));
let away = sunset.at(Degrees(3.0), Degrees(180.0));
assert!(toward.r / toward.b > away.r / away.b);
```

### Water: speed of ripples

Both gravity and surface tension restore waves on water. The slowest crests move at about 23 cm/s, at a wavelength of about
1.7 cm.

```rust
use koukan_nature::water::ripple::phase_speed;

let slowest = phase_speed(0.017);
assert!((slowest - 0.23).abs() < 0.01);
```

### Seasons: autumn color starts at high elevations

```rust
use koukan_nature::season::foliage;
use koukan_util::units::Meters;

// On November 1 (day of year 305), leaves have colored more on the mountain than at its foot
assert!(foliage::stage(305, Meters(800.0)) > foliage::stage(305, Meters(50.0)));
```

## Data

- The star table (`src/sky/stars.bin`) was made from the Yale Bright Star Catalogue, 5th edition (public domain). It has
  about 8,400 stars brighter than magnitude 6.5.
- The normal temperatures behind the seasons and the snow, and the dates that the seasons are fitted to, are edited from
  data of the Japan Meteorological Agency (source: Japan Meteorological Agency website, <https://www.jma.go.jp/>).
  `THIRD_PARTY_NOTICES.md` at the root of the repository says what was changed.

## License

AGPL-3.0-only. `THIRD_PARTY_NOTICES.md` at the root of the repository lists the parts that come from others.
