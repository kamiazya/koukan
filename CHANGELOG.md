# Changes

Changes that a user of the crates has to act on, newest first. The crates have no releases, so an entry names commits. The
[releases](https://github.com/kamiazya/koukan/releases) have the notes for the Kotlin files.

## December 2026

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
