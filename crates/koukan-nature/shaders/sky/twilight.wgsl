// Antitwilight: the Earth's shadow and the Belt of Venus (WESL module `koukan_sky::twilight`).

// Source: Lynch et al., "Antitwilight I", 2017, table 2. Above the horizon opposite the sun lies
// the Earth's shadow (a blue band), and just above it the Belt of Venus (pink). The columns are the
// sun's elevation (degrees), the top of the shadow (degrees), the top of the belt (degrees) and the
// strength of the belt; TWILIGHT_SHADOW is the strength of the shadow. The boundary is 0.9° wide
// with the sun at the horizon, and widens by 2.37° for each degree the sun sinks. Away from the
// antisolar point the boundary gets lower (as the cosine, reaching the horizon at ±90°), and the
// effect weakens from 60° and is gone at 120°.
public const TWILIGHT_TABLE = array<vec4<f32>, 10>(
    vec4(-8.0, 60.0, 90.0, 0.0),
    vec4(-6.0, 42.0, 85.0, 0.15),
    vec4(-5.0, 35.0, 80.0, 0.5),
    vec4(-4.0, 25.0, 60.0, 0.9),
    vec4(-3.0, 13.0, 50.0, 1.0),
    vec4(-2.0, 8.0, 40.0, 1.0),
    vec4(-1.0, 2.0, 30.0, 0.9),
    vec4(0.0, 0.0, 25.0, 0.8),
    vec4(1.0, 0.0, 25.0, 0.6),
    vec4(3.0, 0.0, 25.0, 0.0),
);
public const TWILIGHT_SHADOW: array<f32, 10> = array<f32, 10>(0.0, 0.3, 0.8, 1.0, 1.0, 1.0, 0.6, 0.0, 0.0, 0.0);
public const TWILIGHT_WIDTH_AT_HORIZON: f32 = 0.9;
public const TWILIGHT_WIDTH_PER_DEGREE: f32 = 2.37;
public const TWILIGHT_WIDTH_MAX: f32 = 12.0;
public const TWILIGHT_ACROSS_FULL: f32 = 60.0;
public const TWILIGHT_ACROSS_GONE: f32 = 120.0;

// If the sun's elevation [el] lies within the table interval from [a] to [b] (shadow strengths
// [shadow]), returns the row interpolated there; otherwise returns [row].
public fn twilight_step(row: vec4<f32>, el: f32, a: vec4<f32>, b: vec4<f32>, shadow: vec2<f32>) -> vec4<f32> {
    let t = (el - a.x) / max(b.x - a.x, 1e-3);
    return select(row, mix(vec4(a.yzw, shadow.x), vec4(b.yzw, shadow.y), t), el >= a.x && el <= b.x);
}
// For the view direction [dir] (world) and the sun's direction [sun] (unit vector, true elevation):
// the share of the Earth's shadow over the sky in that direction (x) and the share of the Belt of
// Venus to add (y). Both are from 0 to 1.
public fn antitwilight(dir: vec3<f32>, sun: vec3<f32>) -> vec2<f32> {
    let sun_el = degrees(asin(clamp(sun.y, -1.0, 1.0)));
    if sun_el >= TWILIGHT_TABLE[9].x || sun_el <= TWILIGHT_TABLE[0].x {
        return vec2(0.0);
    }
    // The intervals are written out one by one, because indexing a constant array inside a loop is
    // very slow on some mobile GPUs.
    var row = vec4(TWILIGHT_TABLE[0].yzw, TWILIGHT_SHADOW[0]);
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[0], TWILIGHT_TABLE[1], vec2(TWILIGHT_SHADOW[0], TWILIGHT_SHADOW[1]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[1], TWILIGHT_TABLE[2], vec2(TWILIGHT_SHADOW[1], TWILIGHT_SHADOW[2]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[2], TWILIGHT_TABLE[3], vec2(TWILIGHT_SHADOW[2], TWILIGHT_SHADOW[3]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[3], TWILIGHT_TABLE[4], vec2(TWILIGHT_SHADOW[3], TWILIGHT_SHADOW[4]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[4], TWILIGHT_TABLE[5], vec2(TWILIGHT_SHADOW[4], TWILIGHT_SHADOW[5]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[5], TWILIGHT_TABLE[6], vec2(TWILIGHT_SHADOW[5], TWILIGHT_SHADOW[6]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[6], TWILIGHT_TABLE[7], vec2(TWILIGHT_SHADOW[6], TWILIGHT_SHADOW[7]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[7], TWILIGHT_TABLE[8], vec2(TWILIGHT_SHADOW[7], TWILIGHT_SHADOW[8]));
    row = twilight_step(row, sun_el, TWILIGHT_TABLE[8], TWILIGHT_TABLE[9], vec2(TWILIGHT_SHADOW[8], TWILIGHT_SHADOW[9]));
    let width = min(TWILIGHT_WIDTH_AT_HORIZON + TWILIGHT_WIDTH_PER_DEGREE * max(-sun_el, 0.0), TWILIGHT_WIDTH_MAX);
    // Difference in azimuth from the antisolar point.
    let flat = normalize(vec3(dir.x, 0.0, dir.z) + vec3(1e-5, 0.0, 0.0));
    let anti = normalize(vec3(-sun.x, 0.0, -sun.z) + vec3(1e-5, 0.0, 0.0));
    let cos_az = clamp(dot(flat, anti), -1.0, 1.0);
    let delta_az = degrees(acos(cos_az));
    let height = max(cos_az, 0.0);
    let strength = 1.0 - smoothstep(TWILIGHT_ACROSS_FULL, TWILIGHT_ACROSS_GONE, delta_az);
    let alt = degrees(asin(clamp(dir.y, -1.0, 1.0)));
    let boundary = row.x * height;
    let top = row.y * height;
    let half = width * 0.5;
    let above = smoothstep(boundary - half, boundary + half, alt);
    let shadow = row.w * strength * (1.0 - above);
    let fade = clamp(1.0 - (alt - boundary) / max(top - boundary, 1.0), 0.0, 1.0);
    let belt = row.z * strength * above * fade;
    return vec2(shadow, belt);
}
// Darkening and tint of the sky inside the Earth's shadow (blue from repeated scattering; in figure
// 3 of Lynch et al. the blue band is darker than the sky above and stays blue).
public const TWILIGHT_SHADOW_DIM: f32 = 0.78;
public const TWILIGHT_SHADOW_TINT: vec3<f32> = vec3(0.86, 0.93, 1.1);
// Color of the Belt of Venus (linear), and the factor on its strength (figure 3 of Lynch et al.:
// with the sun at −2° the belt is 1.3 to 1.5 times as bright as the sky above, and red dominates; a
// factor of 1 gave only +10%).
public const TWILIGHT_BELT: vec3<f32> = vec3(0.32, 0.17, 0.2);
public const TWILIGHT_BELT_GAIN: f32 = 3.0;

// Applies the antitwilight for the direction [dir] and the sun [sun] to the clear sky color [clear]
// (before exposure). [bright] is the brightness factor of the sky.
public fn antitwilight_sky(clear: vec3<f32>, dir: vec3<f32>, sun: vec3<f32>, bright: f32) -> vec3<f32> {
    let t = antitwilight(dir, sun);
    return clear * mix(vec3(1.0), TWILIGHT_SHADOW_TINT * TWILIGHT_SHADOW_DIM, t.x) + TWILIGHT_BELT * (TWILIGHT_BELT_GAIN * t.y * bright);
}
