// Absorption by the ozone layer, the blue of twilight (WESL module `koukan_sky::ozone`).

// When the sun is low, the light that reaches the high sky has crossed the ozone layer on a long
// path, and the Chappuis band (500 to 700 nm) absorbs orange and yellow. This is why the zenith
// stays deep blue around sunset; the Preetham model has no ozone, and its sky turns ocher at low
// sun. OZONE_ABSORB is per atm-cm (cross sections of 5.0, 3.3 and 0.3 × 10^−21 cm² at 600, 550 and
// 450 nm × the Loschmidt number) and OZONE_COLUMN is 0.3 atm-cm (300 DU). The path is the length
// along the sun's direction through a shell at a height of 22 km. The tint is 1 with the sun at
// 30°, and it is not applied near the horizon, where the color is that of nearby air.
public const OZONE_ABSORB: vec3<f32> = vec3(0.134, 0.089, 0.008);
public const OZONE_COLUMN: f32 = 0.3;
public const OZONE_SHELL: f32 = 0.99656;
public const OZONE_DAY_SIN: f32 = 0.5;

// Path of sunlight through the ozone shell relative to a vertical path, for the sine of the sun's
// elevation [sun_sin] (negative values count as 0).
public fn ozone_path(sun_sin: f32) -> f32 {
    let s = max(sun_sin, 0.0);
    return 1.0 / sqrt(max(1.0 - OZONE_SHELL * OZONE_SHELL * (1.0 - s * s), 1e-3));
}

// Factor on the sky color in the direction [dir] with the sun at [sun] (unit vectors with y up).
public fn ozone_tint(dir: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let extra = max(ozone_path(sun.y) - ozone_path(OZONE_DAY_SIN), 0.0);
    let tint = exp(-OZONE_ABSORB * OZONE_COLUMN * extra);
    return mix(vec3(1.0), tint, smoothstep(0.0, 0.4, dir.y));
}
