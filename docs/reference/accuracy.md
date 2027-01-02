# How far off the numbers of the sky can be

You use a number from `koukan_nature::sky` and want to know how close it is, to what, and for which inputs. This page lists
the comparisons there are. A result that is not here has none on this page, which does not mean that it is exact.
[How koukan is tested](../contributing/testing.md) covers the other parts.

## How to read the table

**"At most" is the largest difference from what the row compares with**, not from nature: that program, formula or
measurement has errors of its own, which are not known here.

The evidence says how much "at most" can carry:

| Evidence | Meaning |
|---|---|
| Every value | A test tries all inputs of the range. It holds for them, on a computer that calculates as IEEE 754 says |
| Samples | A test tries some inputs of the range. Another input can be further off |
| Once | It was measured once. No test repeats all of it |

None of these numbers is proved. Do not add "samples" or "once" to an error budget as if they were bounds.

All results include the rounding of the computer. What else is in the difference is in the column "Includes":

- **Model**: the formula leaves something out, or takes something as simpler than it is.
- **Method**: the calculation is not carried out exactly, for example in steps.

## The table

| Id | Result | For | At most | Compared with | Includes | Evidence |
|---|---|---|---|---|---|---|
| `sun` | Place of the sun | 2026 to 2030 | 0.02 degrees | PyEphem, another program | Model | Samples: `almanac.rs` `the_sun_is_where_it_should_be` |
| `sunrise` | `almanac::day`, sunrise and sunset | 2026 to 2030, up to 60 degrees north and south | 6 seconds | PyEphem, for an elevation of -0.833 degrees | Model, method (every 5 minutes) | Samples: `almanac.rs` `sunrise_and_sunset_are_within_seconds` |
| `sunrise-high` | The same | 2026 to 2030, from 60 to 65 degrees | 12 seconds | The same | The same | Samples: `almanac.rs` `sunrise_and_sunset_are_within_seconds` |
| `moon` | Place of the moon | 2026 to 2030 | 3.5 degrees | PyEphem | Model | Samples: `almanac.rs` `the_moon_is_within_3_and_a_half_degrees` |
| `moon-phase` | New and full moon, from `moon::age` | 2026 to 2030, all 124 | 45 minutes | PyEphem | Model | Every value: `almanac.rs` `new_and_full_moon_are_within_45_minutes` |
| `stars` | Turn of the stars, `sidereal` | 2026 to 2030, for the places of the year 2000 | 0.33 degrees | PyEphem | Model | Samples: `almanac.rs` `the_stars_are_within_a_third_of_a_degree` |
| `rayleigh` | `rayleigh_nm` | 360 to 830 nm | 7.9534 × 2⁻²⁴ of the value | Its own formula, in `f64` | Only rounding | Every value: `sky.rs` `every_visible_wavelength_is_within_the_measured_error` |
| `sky-light` | Luminance of `Atmosphere::radiance` | Visibility 20 and 100 km, sun at 30 to -6 degrees, 6 directions | 5 % | The same model of the air, integrated without tables and with finer steps | Method (tables and steps) | Samples: `sky.rs` `the_light_of_the_sky_is_close_to_its_formulas` |
| `bow-primary` | Angle at which the primary rainbow is brightest, `glow_table` | Drops of 0.3, 0.5, 1 and 2 mm | 0.15 degrees | Mie theory, calculated apart from koukan, for the same spread of sizes | Model, method | Samples: `sky.rs` `rainbows_are_where_mie_theory_puts_them` |
| `bow-secondary` | The same for the secondary rainbow | The same | 0.15 degrees | The same | Model, method | Samples: `sky.rs` `rainbows_are_where_mie_theory_puts_them` |
| `bow-light` | Light of the brightest part of either rainbow | The same | 0.1 of it | The same | Model, method | Samples: `sky.rs` `rainbows_are_where_mie_theory_puts_them` |
| `bow-secondary-width` | Angle on the dark side of the secondary rainbow over which its light falls to half | The same | 0.15 of it | The same | Model, method | Samples: `sky.rs` `rainbows_are_where_mie_theory_puts_them` |
| `bessel` | `corona::bessel_j1` | 0 to 1000 | 0.0000013 | J₁ in `f64` | Method (a polynomial) | Once, with every `f32` of the range, on x86-64 Linux |
| `humidity` | `virga::relative_humidity`, `aerial::humidity` | 0 to 30 °C, every 10 °C | 0.001 of 1 | Steam tables | Model | Samples: `laws.rs` `humidity_of_steam_tables` |
| `fall` | `virga::drop_speed` | Drops of 0.5 to 5 mm | 2.5 % | Measurements of Gunn and Kinzer (1949), [see below](#rain) | Model | Samples: `laws.rs` `drops_from_half_a_millimetre_fall_as_fast_as_measured` |
| `fall-fine` | The same | Drops of 0.01 to 0.5 mm, every 0.01 mm | 6 % of the weight | The drag of a sphere (Schiller and Naumann) at this speed | Model | Samples: `laws.rs` `fine_drops_fall_at_the_speed_where_drag_carries_them` |
| `rain-left` | `virga::shaft`, the shares that are left | 4 cases, with drops of 0.5 to 2 mm in air of 10 to 30 °C | 0.005 of 1 | The same model of evaporation, with the same `drop_speed`, but finer steps and another formula for the vapour pressure | Method (steps of the fall), and the choice of that formula. Not the error of `drop_speed` | Samples: `laws.rs` `rain_evaporates_in_air_that_cools_upwards` |
| `fog` | `Fog::depth` | Fog of strength 0.6, -30 to 89 degrees, across 0 to 30 m and 10 to 800 m | 0.1 %, or 0.00001 where the depth is below 0.01 | The sum of the same density along the ray | Only rounding | Samples: `laws.rs` `the_depth_of_fog_sums_along_the_ray` |

A program can read the rows: the number that "at most" begins with is the limit that the named test uses, because the test
takes it from here (`crates/koukan-nature/tests/limits/mod.rs`).

## What the numbers leave out

The numbers of the table do not include these differences. Where there is no number, it is **not known**, and it can be
larger than that of the table.

### Sun, moon and stars

- Air lifts the sun near the horizon by an amount that changes with the weather. A sunrise that you see can be minutes off.
  [What you can rely on](../how-to-guides/check-the-sun.md#3-what-you-can-rely-on) has the details, also near the poles.
- Years before 2026 and after 2030 were not compared.

### Light of the sky

- How far the model is from a real sky was not measured. It takes light that was scattered twice or more as equal in all
  directions, and the ground as grey.
- With the sun lower than -6 degrees the sky is further off, and a little too violet: about 6 % at -8 degrees, 12 % at -10 and
  24 % at -12, before the glow of the night is added. In thicker haze it is further off too: about 6 % with a visibility of 10 km,
  and 12 % with 5 km and the sun between 10 degrees and the horizon. Each was measured once, in some directions.
- The limit is for the luminance. A single channel can be further off, and the test does not see a wrong colour of the same
  luminance.

### Rain

- The speeds of Gunn and Kinzer in the test were not checked against the table in their paper.
- Drops above 5 mm were not compared with measurements.
- `drop_speed` is for air at the ground. Higher up the air is thinner and drops fall faster.
- `shaft` takes one distribution of drop sizes, and adds up 32 sizes. With many more, the shares would differ by up to
  about 0.06, which was measured once. The test does not show it, since it uses the same 32.
- How well the model of evaporation fits real rain was not compared.

### Rainbows

- Drops are taken to be spheres. Large drops are flattened.
- The diameters are spread by about 25% around the one that you give, the median by number. That is a choice; it was not
  compared with real rain, whose sizes are spread more widely.
- Light reflected from the outside of the drops is left out. It is part of what Mie theory gives.
- The width of the primary rainbow has no limit. The rows are 0.25 degrees apart, which is about as much as the width with
  large drops.
- With drops below 0.3 mm the secondary rainbow is further off. For drops of 0.1 mm its red lies about 0.5 degrees too far
  out, which was measured once. Drops above 2 mm were not compared.

### Fog

- The layer is flat and the same everywhere, and the eye is far below its top. How well that fits real fog was not compared.
