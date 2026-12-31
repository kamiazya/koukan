"""Writes tests/almanac-reference.txt, the reference values of tests/almanac.rs: `pip install ephem==4.2.1 && python3 almanac-reference.py > almanac-reference.txt`"""
import math
import random

import ephem

START, END = ephem.Date("2026/1/1"), ephem.Date("2031/1/1")


def seconds(date):
    return round((ephem.julian_date(date) - 2440587.5) * 86400)


print(f"# PyEphem {ephem.__version__}, written by almanac-reference.py. Seconds since 1970; angles in degrees, bearings clockwise from north.")
print("# new|full TIME")
for kind, following in (("new", ephem.next_new_moon), ("full", ephem.next_full_moon)):
    date = following(START)
    while date < END:
        print(kind, seconds(date))
        date = following(date)

print("# sun|moon|star TIME LATITUDE LONGITUDE ELEVATION BEARING (star: RIGHT_ASCENSION DECLINATION, J2000), without refraction")
random.seed(1)
for i in range(96):
    place = ephem.Observer()
    place.pressure = 0
    latitude, longitude = round(random.uniform(-65, 65), 2), round(random.uniform(-180, 180), 2)
    place.lat, place.lon = str(latitude), str(longitude)
    time = seconds(START) + int(random.random() * (END - START) * 86400)
    place.date = ephem.Date(time / 86400 + 2440587.5 - 2415020)
    ascension, declination = random.uniform(0, 360), math.degrees(math.asin(random.uniform(-1, 1)))
    star = ephem.FixedBody()
    star._ra, star._dec, star._epoch = math.radians(ascension), math.radians(declination), ephem.J2000
    star.compute(place)
    body = (ephem.Sun(place), ephem.Moon(place), star)[i % 3]
    line = f"{('sun', 'moon', 'star')[i % 3]} {time} {latitude} {longitude} {math.degrees(body.alt):.4f} {math.degrees(body.az):.4f}"
    print(line + (f" {ascension:.4f} {declination:.4f}" if i % 3 == 2 else ""))

print("# rise|set TIME LATITUDE LONGITUDE, where the centre of the sun passes -0.833 degrees, without refraction")
random.seed(2)
for i in range(64):
    place = ephem.Observer()
    place.pressure, place.horizon = 0, "-0.833"
    # Half at the latitudes with the largest errors
    latitude = round(random.uniform(-60, 60), 2) if i % 4 < 2 else (-65, -60, 60, 65)[i // 4 % 4]
    longitude = round(random.uniform(-180, 180), 2)
    place.lat, place.lon = str(latitude), str(longitude)
    place.date = START + random.random() * (END - START - 2)
    following = (place.next_rising, place.next_setting)[i % 2]
    print(("rise", "set")[i % 2], seconds(following(ephem.Sun(), use_center=True)), latitude, longitude)
