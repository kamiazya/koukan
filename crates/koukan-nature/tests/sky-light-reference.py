"""Writes tests/sky-light-reference.txt, the reference values of `the_light_of_the_sky_is_close_to_its_formulas` in
tests/sky.rs: `pip install numpy==2.5.3 && python3 sky-light-reference.py > sky-light-reference.txt` (about 15 minutes on
4 cores).

It integrates the model of the air of src/sky/atmosphere.rs directly: no table, and finer steps that get shorter towards
the lowest point of each path. The numbers of the model (the scattering, the heights, the phase functions, the light
scattered many times as a geometric series) are the same, so the difference is the error of the method, not of the model.
The spectra of the sun, of ozone and of the eye are read from that file: a wrong value there does not show.
"""
import re
from multiprocessing import Pool
from pathlib import Path

import numpy as np

SOURCE = (Path(__file__).parent / "../src/sky/atmosphere.rs").read_text()


def spectrum(name):
    """A table of 48 values of the source (360 nm, every 10 nm), read at the centres of the 10 bands."""
    text = re.search(r"const " + name + r": \[f32; 48\] = \[(.*?)\];", SOURCE, re.S).group(1)
    values = [float(x.replace("_", "")) for x in text.split(",") if x.strip()]
    return np.interp(NM, 360 + 10.0 * np.arange(48), values)


NM = 415 + 30.0 * np.arange(10)
SOLAR, OZONE, CIE_X, CIE_Y, CIE_Z = map(spectrum, ("SOLAR", "OZONE_CROSS", "CIE_X", "CIE_Y", "CIE_Z"))
GROUND, TOP = 6360.0, 6460.0  # km
TO_RGB = np.array([[3.2406, -1.5372, -0.4986], [-0.9689, 1.8758, 0.0415], [0.0557, -0.2040, 1.0570]])
GAUSS = np.polynomial.legendre.leggauss


def luminance(light):
    def rgb(x):
        return TO_RGB @ np.array([(SOLAR * x * c).sum() for c in (CIE_X, CIE_Y, CIE_Z)])

    return float(np.maximum(rgb(light) / rgb(np.ones(10)), 0) @ [0.2126, 0.7152, 0.0722])


class Air:
    """Coefficients (1/km) of air, haze, ozone and the stratosphere."""

    def __init__(self, visibility):
        self.rayleigh = 1.24062e-3 / (NM / 1000) ** 4
        self.haze = max(3.0 / visibility - 1.24062e-3 / 0.55**4, 0) * (NM / 550) ** -1.3
        ozone = OZONE * 300 * 2.687e20 / 15000 * 1000
        self.high = 0.01 / (4 * np.sqrt(2 * np.pi)) * (NM / 550) ** -1.5
        self.extinct = np.array([self.rayleigh, self.haze, ozone, self.high])
        self.scatter = np.array([self.rayleigh, 0.9 * self.haze, 0 * ozone, self.high])


def densities(h):
    h = np.maximum(h, 0)
    ozone = np.maximum(1 - abs(h - 25) / 15, 0)
    return np.stack([np.exp(-h / 8), np.exp(-h / 1.2), ozone, np.exp(-0.5 * ((h - 20) / 4) ** 2)], -1)


def to_top(r, mu):
    return np.maximum(-r * mu + np.sqrt(np.maximum(r * r * (mu * mu - 1) + TOP**2, 0)), 0)


def to_ground(r, mu):
    return np.maximum(-r * mu - np.sqrt(np.maximum(r * r * (mu * mu - 1) + GROUND**2, 0)), 0)


def along(r, mu, mu_s, nu, t):
    """Radius and cosine of the sun after a path t."""
    ri = np.maximum(np.sqrt(t * t + 2 * r * mu * t + r * r), GROUND)
    return ri, np.clip((r * mu_s + t * nu) / ri, -1, 1)


def sunlight(air, r, mu_s, points=GAUSS(40)):
    """Sunlight that reaches the radii r, with the disk of the sun crossing the horizon."""
    x, w = (points[0] + 1) / 2, points[1] / 2
    horizon = -np.sqrt(np.maximum(1 - (GROUND / r) ** 2, 0))
    over = np.clip((np.degrees((mu_s - horizon) / (GROUND / r)) + 0.27) / 0.54, 0, 1)
    lit = over * over * (3 - 2 * over)
    out = np.zeros(r.shape + (10,))
    seen = lit > 0
    r, mu = r[seen], np.maximum(mu_s[seen], horizon[seen])
    lowest = np.where(mu < 0, -r * mu, 0)
    column = 0
    for end in (to_top(r, mu), 0 * r):
        path = end - lowest
        t = lowest[:, None] + path[:, None] * x**3
        h = np.sqrt(t * t + 2 * (r * mu)[:, None] * t + (r * r)[:, None]) - GROUND
        column = column + np.einsum("ikp,k->ip", densities(h), w * 3 * x**2) * abs(path)[:, None]
    out[seen] = np.exp(-column @ air.extinct) * lit[seen][:, None]
    return out


def multiple(air, r, mu_s, heights=16, around=12, steps=90):
    """Light that was scattered twice or more, at one radius (Hillaire 2020, section 5.5)."""
    horizon = -np.sqrt(max(1 - (GROUND / r) ** 2, 0))
    x, w = GAUSS(heights)
    x, w = (x + 1) / 2, w / 2
    mu = np.r_[horizon + (1 - horizon) * x**2, horizon - (1 + horizon) * x**2]
    part = np.r_[(1 - horizon) * x * w, (1 + horizon) * x * w]
    phi = np.pi * (np.arange(around) + 0.5) / around
    mu, phi = (a.ravel() for a in np.meshgrid(mu, phi, indexing="ij"))
    part = np.repeat(part / around, around)
    down = np.repeat(np.arange(2 * heights) >= heights, around)
    nu = np.sqrt(1 - mu * mu) * np.cos(phi) * np.sqrt(1 - mu_s * mu_s) + mu * mu_s
    length = np.where(down, to_ground(r, mu), to_top(r, mu))
    # The steps get shorter towards the lowest point, at the share `low` of the path, from both sides.
    low = np.where(down, 1, np.where(mu < 0, -r * mu / length, 0))
    before = np.cbrt(low) / (np.cbrt(low) + np.cbrt(1 - low))
    low, before, q = low[:, None], before[:, None], np.linspace(0, 1, steps + 1)
    first = low * (1 - (1 - q / np.where(before > 0, before, 1)) ** 3)
    second = low + (1 - low) * (np.maximum(q - before, 0) / np.where(before < 1, 1 - before, 1)) ** 3
    edges = np.where(q < before, first, second) * length[:, None]
    edges[:, -1] = length
    dt, t = np.diff(edges, axis=1)[..., None], (edges[:, 1:] + edges[:, :-1]) / 2
    ri, sun = along(r, mu[:, None], mu_s, nu[:, None], t)
    density = densities(ri - GROUND)
    extinct, scatter = density @ air.extinct, density @ air.scatter
    depth = np.cumsum(extinct * dt, 1)
    weight = np.exp(-(depth - extinct * dt)) * -np.expm1(-extinct * dt) / np.maximum(extinct, 1e-12) * scatter
    light = (weight * sunlight(air, ri.ravel(), sun.ravel()).reshape(weight.shape)).sum(1) / (4 * np.pi)
    share = weight.sum(1)
    foot, sun = along(r, mu[down], mu_s, nu[down], length[down])
    ground = sunlight(air, foot, sun) * (np.maximum(sun, 0) * 0.2 / np.pi)[:, None]
    light[down] += np.exp(-depth[down, -1]) * ground
    return (part @ light) / np.maximum(1 - part @ share, 1e-3)


def sky(job, steps=200):
    visibility, sun, elevation, azimuth = job
    air, r = Air(visibility), GROUND + 0.01
    el, az, es = np.radians([elevation, azimuth, sun])
    mu, mu_s = np.sin(el), np.sin(es)
    nu = np.cos(el) * np.cos(es) * np.cos(az) + mu * mu_s
    edges = to_top(r, mu) * (np.arange(steps + 1) / steps) ** 3
    dt = np.diff(edges)[:, None]
    ri, sun_i = along(r, mu, mu_s, nu, (edges[1:] + edges[:-1]) / 2)
    density = densities(ri - GROUND)
    extinct = density @ air.extinct
    depth = np.cumsum(extinct * dt, 0)
    weight = np.exp(-(depth - extinct * dt)) * -np.expm1(-extinct * dt) / np.maximum(extinct, 1e-12)
    g = 0.6
    mie = 3 / (8 * np.pi) * (1 - g * g) / (2 + g * g) * (1 + nu * nu) / (1 + g * g - 2 * g * nu) ** 1.5
    clear = density[:, :1] * air.rayleigh
    haze = density[:, 1:2] * 0.9 * air.haze + density[:, 3:] * air.high
    once = (clear * 3 / (16 * np.pi) * (1 + nu * nu) + haze * mie) * sunlight(air, ri, sun_i)
    many = (clear + haze) * np.array([multiple(air, a, b) for a, b in zip(ri, sun_i)])
    return job, luminance((weight * (once + many)).sum(0))


if __name__ == "__main__":
    print("# Written by sky-light-reference.py. VISIBILITY_KM SUN_ELEVATION ELEVATION AZIMUTH_FROM_SUN LUMINANCE")
    jobs = [(v, s, e, a) for v in (20, 100) for s in (30, 10, 2, 0, -2, -4, -6) for e in (0.5, 5, 30) for a in (0, 180)]
    with Pool() as pool:
        for job, light in pool.imap(sky, jobs):
            print(*job, f"{light:.5e}", flush=True)
