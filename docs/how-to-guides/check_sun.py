#!/usr/bin/env python3
"""Compares a calculation of the place of the sun with values of another program, PyEphem.

    python3 check_sun.py

To check your own, put it in place of `sun` below, or call it from there. Needs Python 3.9 or later and nothing else.
check-the-sun.md, next to this file, says what the values are and how far to trust them.
"""

import sys
from math import asin, atan2, cos, degrees, radians, sin, sqrt, tan
from pathlib import Path


def sun(seconds, latitude, longitude):
    """Elevation and bearing of the sun (degrees; the bearing clockwise from north), `seconds` after 1970 began in UTC."""
    n = seconds / 86400 + 2440587.5 - 2451545  # days since noon on 1 January 2000
    anomaly = radians(357.528 + 0.9856003 * n)
    along = radians(280.460 + 0.9856474 * n + 1.915 * sin(anomaly) + 0.020 * sin(2 * anomaly))
    tilt = radians(23.439 - 0.0000004 * n)
    ascension = atan2(cos(tilt) * sin(along), cos(along))
    declination = asin(sin(tilt) * sin(along))
    turn = radians((18.697374558 + 24.06570982441908 * n) % 24 * 15 + longitude) - ascension
    north = radians(latitude)
    elevation = asin(sin(north) * sin(declination) + cos(north) * cos(declination) * cos(turn))
    from_south = atan2(sin(turn), cos(turn) * sin(north) - tan(declination) * cos(north))
    return degrees(elevation), degrees(from_south) + 180


LIMIT = 0.02
LINES = 32
VALUES = Path(__file__).resolve().parents[2] / "crates" / "koukan-nature" / "tests" / "almanac-reference.txt"


def apart(one, other):
    """The angle in the sky between two places, each an elevation and a bearing (degrees)."""
    (h1, a1), (h2, a2) = [(radians(h), radians(a)) for h, a in (one, other)]
    return degrees(2 * asin(sqrt(sin((h1 - h2) / 2) ** 2 + cos(h1) * cos(h2) * sin((a1 - a2) / 2) ** 2)))


def main():
    lines = [line.split() for line in VALUES.read_text(encoding="utf-8").splitlines()]
    lines = [[float(value) for value in line[1:]] for line in lines if line[0] == "sun"]
    if len(lines) != LINES:
        sys.exit(f"{VALUES.name} has {len(lines)} lines of the sun, not {LINES}")
    differences = [
        (apart(sun(seconds, latitude, longitude), (elevation, bearing)), int(seconds))
        for seconds, latitude, longitude, elevation, bearing in lines
    ]
    # `not <`, so that a NaN is noticed too
    wrong = [seconds for difference, seconds in differences if not difference < LIMIT]
    print(f"{LINES} places of the sun, largest difference {max(differences)[0]:.4f} degrees, wrong: {wrong or 'none'}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
