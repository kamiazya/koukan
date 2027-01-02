# Changes

Changes that a user of the crates has to act on, newest first. The crates have no releases, so an entry names commits. The
[releases](https://github.com/kamiazya/koukan/releases) have the notes for the Kotlin files.

## January 2027

- **The sky at dusk is darker and less blue.** The table of light that is scattered more than once was too coarse. In the
  samples compared, with a visibility of 20 and 100 km, the sky was up to 3.7 times as bright as its own formulas give with the
  sun at -4 degrees, and up to 1.7 times with the sun at the horizon. It is now within 5% of them down to -6 degrees. With a
  low sun by day the sky gets darker too: by up to about 20% with a visibility of 20 km and the sun at 5 degrees, and by more
  than half with 5 km. With a high sun some directions get brighter, by up to 8% with 20 km and 21% with 5 km.
  `Atmosphere::new` takes about twice as long. Record pictures of the sky again.
  [How far off the sky can be](docs/reference/accuracy.md).
- **Eddies behind rocks turn more slowly.** `water::vortex::strength_for` gave a vortex whose fastest water was 12% faster
  than its description says. Its result is now 0.893 times the old one, and with it the eddies of `water::flow` and
  `water::drift`. To keep the old eddies of `drift`, multiply `spin` by 1.12.
- **The secondary rainbow is wider and lies further out, and the primary is brighter.** `sky::rainbow::glow_table` blurs the
  rays with the Airy function in place of one Gaussian for both bows, and spreads the diameters of the drops by about 25%
  around `drop_mm`. For drops of 0.5 mm the green of the primary is 1.35 times as bright at its peak and the secondary 1.1
  times. The rows and their angles are the same. Record pictures with a rainbow again.

## December 2026

- **Rain below a cloud lasts longer.** `sky::virga::shaft` and `of` took the air to get warmer upwards instead of colder,
  and `drop_speed` was too slow for drops of 0.1 to 0.5 mm, by up to 56% (at 0.14 mm). Pictures of a distant curtain of
  rain change a little: for drops of 1 mm in air of 25 °C with a dew point of 10 °C, 0.197 of the depth is left at the
  ground (it was 0.135) and 0.552 at half the height (0.448).
- **Fog is denser when you look up.** `Fog::depth` summed the extinction over the horizontal distance. It now sums it along
  the ray, as its description said. The depth is 1.005 times as large at an elevation of 6°, 1.4 times at 45° and 5.8 times
  at 80°. Rays that go down get a larger depth in the same way. `from` and `to` are horizontal distances. Record pictures
  of the sky above fog again.
- **kasane is a newer commit**, `a97badb0eb1af13b699bbddc31cb86200024bf13`. If your program depends on kasane too, take this
  commit as well: with another one, kasane is built into the program twice. No value of koukan changes.
- **Low sunlight is redder.** `sky::clouds::sunlight` had more ozone in red (0.021) than the table that the clear sky uses.
  It now reads that table (0.0097). `last_light`, `sky::aerial::light`, `airlight` and `sky::rays` change with it. Red is
  1.2 times as strong on a cloud at 4 km with the sun at the horizon, and about 1.5 times just before the cloud enters the
  shadow of the Earth. Above 10 degrees of sun it is at most 1.06 times. Record pictures of a low sun again.
- **The crate `koukan-color` is gone.** Its code is now in [kasane](https://github.com/kamiazya/kasane), under
  `MIT OR Apache-2.0`, with the same formulas and values. The last commit that has it here is
  `06dd0a6d7d297d0f5b9b9db176ea22ce561536fb`.
  [How to move](https://github.com/kamiazya/kasane/blob/main/docs/how-to-guides/move-from-koukan-color.md).
