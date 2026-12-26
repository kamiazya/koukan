// Coronas and iridescent clouds (WESL module `koukan_sky::corona`).

// Diffraction by the water droplets of thin clouds (see sky::corona). Everything is relative to the
// radiance of the disc of the light source.
// - Light diffracted once: table color(u) × τ e^−τ × (π d / λ)² × Ω / 8π. Diffraction is half of
//   the extinction, and e^−τ is there because repeated scattering smooths out the rings
// - White light scattered many times: (1 − e^−τ) × Ω / 4π
//
// The eye begins to lose color below 1 cd/m² and sees only light and dark at 0.01 cd/m² (mesopic
// vision). The full moon's disc is 2500 cd/m² and the sun's 1.6 billion cd/m². Droplets are smaller
// toward the edge of a cloud, where they evaporate (0.6 of the size at the edge). CORONA_SOLID:
// solid angle Ω of the disc (sr). CORONA_LAMBDA: wavelength λ (µm).
public const CORONA_SOLID: f32 = 6.6e-5;
public const CORONA_LAMBDA: f32 = 0.55;
public const CORONA_EDGE: f32 = 0.6;
public const CORONA_MOON_CD: f32 = 2500.0;
public const CORONA_SUN_CD: f32 = 1.6e9;
// Largest fraction by which to move the color of a cloud toward the diffraction color. Real
// iridescence is pale, because droplets differ in size and light is scattered more than once.
public const CORONA_TINT: f32 = 0.6;

// The table coordinate u for droplets of diameter [d] µm at the angle [theta] (rad) from the light
// source.
public fn corona_u(theta: f32, d: f32) -> f32 {
    return theta * d / CORONA_LAMBDA;
}

// Diffracted light where the table color is [table_c] (relative to the source disc as 1), for the
// source strength [k] and the optical thickness [tau].
public fn corona_ratio_of(table_c: vec3<f32>, k: f32, d: f32, tau: f32) -> vec3<f32> {
    let size = 3.14159265 * d / CORONA_LAMBDA;
    return table_c * (k * tau * exp(-tau) * size * size * CORONA_SOLID / 25.132741);
}

// White light scattered many times (relative to the source disc as 1).
public fn corona_white(k: f32, tau: f32) -> f32 {
    return k * (1.0 - exp(-tau)) * CORONA_SOLID / 12.566371;
}

// How much color is visible in light of brightness [lum] (relative to the source disc as 1), for a
// source whose disc has a luminance of [cd] cd/m² (0 at the lower end of mesopic vision, 1 at the
// upper end).
public fn corona_seen(lum: f32, cd: f32) -> f32 {
    return smoothstep(-2.0, 0.0, log(max(lum * cd, 1e-12)) / 2.302585);
}
