#!/usr/bin/env python3
"""Compares sunrise and sunset, calculated the way koukan does, with another program, PyEphem.

    pip install ephem==4.2.1
    python3 check_sunrise.py            # latitudes -65, -60, 60 and 65: a minute or two
    python3 check_sunrise.py 45

For each latitude, every day from 2026 to 2030 at every 30 degrees of longitude. To check your own calculation, put it in
place of `crossings`. Needs check_sun.py next to it. check-the-sun.md says what the times are.
"""

import sys

import ephem

from check_sun import sun

LONGITUDES = range(-180, 180, 30)
START, DAYS = 1767225600, 1826  # 2026-01-01 in UTC, and the days to the end of 2030
HORIZON = -0.833


def crossings(start, latitude, longitude):
    """Whether the sun goes up, and when (seconds since 1970), for each time it passes the horizon within a day of `start`."""
    found = []
    before = sun(start, latitude, longitude)[0] - HORIZON
    for time in range(start, start + 86400, 300):
        after = sun(time + 300, latitude, longitude)[0] - HORIZON
        if (before < 0) != (after < 0):
            found.append((after >= 0, time + 300 * before / (before - after)))
        before = after
    return found


def in_ephem(observer, up, time):
    """The sunrise or sunset of PyEphem that comes after two hours before `time`, or None if it finds none."""
    observer.date = (time - 7200) / 86400 + 2440587.5 - 2415020
    following = observer.next_rising if up else observer.next_setting
    try:
        return (ephem.julian_date(following(ephem.Sun(), use_center=True)) - 2440587.5) * 86400
    except ephem.CircumpolarError:
        return None


def main():
    failed = False
    for latitude in map(float, sys.argv[1:] or ["-65", "-60", "60", "65"]):
        limit = 6 if abs(latitude) <= 60 else 12
        differences, alone = [], 0
        for longitude in LONGITUDES:
            observer = ephem.Observer()
            observer.lat, observer.lon = str(latitude), str(longitude)
            observer.pressure, observer.horizon = 0, str(HORIZON)
            for day in range(DAYS):
                for up, time in crossings(START + day * 86400, latitude, longitude):
                    other = in_ephem(observer, up, time)
                    if other is None or abs(other - time) > 7200:
                        alone += 1
                    else:
                        differences.append(abs(other - time))
        largest = max(differences, default=0)
        # Up to 65 degrees the sun rises and sets once a day. The first or the last one of a longitude can fall outside the days
        expected = 2 * DAYS * len(LONGITUDES)
        missed = abs(latitude) <= 65 and abs(len(differences) + alone - expected) > len(LONGITUDES)
        # `not <`, so that a NaN is noticed too
        failed |= alone > 0 or missed or not largest < limit
        print(f"latitude {latitude:g}: {len(differences)} times, largest difference {largest:.2f} seconds, not in PyEphem: {alone}"
              + (f", but {expected} were expected" if missed else ""))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
