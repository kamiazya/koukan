# Check the place of the sun, or a sunrise, yourself

You have an elevation from `sky::sun`, or a sunrise from `sky::almanac` (`almanac` in Kotlin), and want to know how it is
calculated, how exact it is, and how to find out without trusting this library. Or you calculate a sunset yourself, and look for
values to compare with.

## 1. What is calculated

**The place of the sun** comes from two short formulas. The one for its place among the stars, from the days since noon on
1 January 2000 (UTC), is that of the Astronomical Almanac, which is made for about 0.01 degrees from 1950 to 2050. The other is
for how far the Earth has turned (the mean sidereal time). [`check_sun.py`](check_sun.py) has all of it in ten lines, and the
[US Naval Observatory](https://aa.usno.navy.mil/faq/sun_approx) explains a version with nearly the same numbers.

- **Elevation**: degrees above the horizon, negative below it. It is where the centre of the sun would be without air.
- **Bearing**: degrees clockwise from north, so 90 is east.
- **Input**: milliseconds since 1970 began in UTC; latitude and longitude in degrees, north and east positive.

**Sunrise and sunset** are where the elevation passes **-0.833 degrees**: the upper edge of the sun is half its width, about
0.27 degrees, above the centre, and air near the horizon lifts it by about 0.57 degrees. The elevation is calculated every 5
minutes, and a straight line between two of them gives the time.

## 2. Values to compare with

In Greenwich (latitude 51.48, longitude 0) on 20 March 2026, in UTC:

| | koukan | PyEphem, another program |
|---|---|---|
| Sunrise | 06:02:54 | 06:02:54 |
| Sunset | 18:13:02 | 18:12:59 |

In Rust, with the feature `sky` of `koukan-nature`, and `units` of `koukan-util`:

```rust
use koukan_nature::sky::{Place, almanac};
use koukan_util::units::EpochMillis;

let greenwich = Place { latitude: 51.48, longitude: 0.0 };
// The start of the day in the local time of the place, which is UTC in Greenwich on 2026-03-20
let day = almanac::day(greenwich, EpochMillis(1_773_964_800_000));
// Minutes from that start
assert!((day.rise.unwrap() - (6.0 * 60.0 + 2.0 + 54.0 / 60.0)).abs() < 0.02);
assert!((day.set.unwrap() - (18.0 * 60.0 + 13.0 + 2.0 / 60.0)).abs() < 0.02);
```

If your own numbers differ, look for these first:

- **Exactly 0 instead of -0.833 degrees.** Here, sunrise is then 5 minutes later.
- **Longitude with west positive**, as in some older formulas.
- **Local time where UTC is needed**, or a time zone without its daylight saving time.
- **Days counted from midnight.** The formula counts from noon.

## 3. What you can rely on

| | How exact | How this is known |
|---|---|---|
| Place of the sun, 2026 to 2030 | Within 0.02 degrees | **Tested** against another program, [PyEphem](https://rhodesmill.org/pyephem/), at 32 places and times, which are in this repository. The largest difference is about 0.009 degrees. Over 20,000 others it was 0.012 |
| Sunrise and sunset for -0.833 degrees, 2026 to 2030 | Within 6 seconds from 60 degrees south to 60 north, within 12 seconds up to 65 | **Tested** against PyEphem at 64 sunrises and sunsets, which are in this repository; the largest difference is 4.6 seconds. **Measured** once: every day at 60 and 65 degrees north and south, where the largest differences were 5.2 and 10.3 seconds, and 18,000 random places and days. You can repeat [the first part](#sunrise-and-sunset) |

There is no proof, since it would not help: the formula leaves out small terms, so what is of interest is the distance from the
real sun, and only a comparison shows that.

What this does **not** say:

- **When you see the sun rise.** Air does not always lift it by 0.57 degrees. With the weather, the time can be minutes off, and
  hills, buildings and your own height change it further. Do not use it where someone's safety depends on it.
- Anything about years far from 2026 to 2030, which were not compared.
- **Near the poles**, the sun moves almost along the horizon, and a small error of the elevation is a large one of the time. If
  the sun is up or down for less than 5 minutes, the day can have no sunrise or sunset at all.
  Dividing the error by the speed of the sun at sunrise is not enough there, because the speed changes. On 12 June 2029, at
  latitude 66 and longitude 0, an error of, for example, 0.0125 degrees gives 211 seconds in this way, but the sun takes 292 to
  rise the last 0.0125 degrees to -0.833. Look instead for the times at which the elevation is surely below and surely above
  -0.833 degrees. If the lowest or the highest elevation of the day is itself within the error of -0.833 degrees, you cannot
  tell whether the sun rises or sets.

## 4. Check another implementation

### The place of the sun

[`check_sun.py`](check_sun.py) compares the formula, written in Python, with values of PyEphem that are stored in this repository:

```sh
git clone https://github.com/kamiazya/koukan
cd koukan
python3 docs/how-to-guides/check_sun.py
```

It prints `32 places of the sun, largest difference 0.0091 degrees, wrong: none`. It needs Python 3.9 or later and nothing
else, and ends with an error if a place is 0.02 degrees off or more. Put your own calculation in place of its function `sun`,
or read [`almanac-reference.txt`](../../crates/koukan-nature/tests/almanac-reference.txt) from your language. It has fields
separated by spaces, and `#` starts a comment. The lines of the sun are:

```text
sun <seconds since 1970, UTC> <latitude> <longitude> <elevation> <bearing>
```

The same file has 32 sunrises and 32 sunsets, with the time to the second:

```text
rise|set <seconds since 1970, UTC> <latitude> <longitude>
```

These values do not come from koukan, so they can show that a formula is wrong. An error of less than about 0.02 degrees
can go unnoticed. [`almanac-reference.py`](../../crates/koukan-nature/tests/almanac-reference.py) wrote the file, and its first
line says how to write it again.

### Sunrise and sunset

[`check_sunrise.py`](check_sunrise.py) calculates the times as koukan does, but in Python and for days that begin at midnight
in UTC, and asks PyEphem for its own. It needs PyEphem, in an environment of its own:

```sh
python3 -m venv ephem
ephem/bin/pip install ephem==4.2.1
ephem/bin/python docs/how-to-guides/check_sunrise.py
```

It takes a minute or two for all days from 2026 to 2030 at 12 longitudes, and prints:

```text
latitude -65: 43824 times, largest difference 10.25 seconds, not in PyEphem: 0
latitude -60: 43824 times, largest difference 5.22 seconds, not in PyEphem: 0
latitude 60: 43824 times, largest difference 4.94 seconds, not in PyEphem: 0
latitude 65: 43824 times, largest difference 8.83 seconds, not in PyEphem: 0
```

Give it other latitudes to look at those, such as `check_sunrise.py 45`. It ends with an error at 6 seconds or more, or 12 beyond
60 degrees, and if more than 12 times are missing. Beyond 65 degrees missing times are not noticed, and no limit is promised, so an error is
no surprise: at 70 degrees north the largest difference was 232 seconds, and 6 of 28,930 times had none in PyEphem. To check your
own times, put them in place of its function `crossings`.

## 5. Run the tests

With the Rust that [Cargo.toml](../../Cargo.toml) names as `rust-version`, or a later one:

```sh
cargo test --release -p koukan-nature --features sky --test almanac
```
