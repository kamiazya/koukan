// Color of the moonlit sky (WESL module `koukan_sky::moon_sky`).
import kasane::color::{luma as moon_sky_luma};
import package::clear::{dome_clear};

// Moonlight is scattered by the air as sunlight is (Rayleigh scattering). The brightness
// distribution is therefore that of a clear day sky with the sun placed at the moon [moon] (zenith
// brightness 1), scaled by the zenith brightness [strength]. The color is that of a day sky times
// the color of moonlight, which is redder than sunlight (the ratio of 4100 K to 5800 K). A
// direction [dir] below the horizon gives the sky at the horizon. [turbidity] is as for the day
// sky.
public const MOONLIGHT_TINT: vec3<f32> = vec3(1.14, 0.98, 0.78);

public fn moon_sky(dir: vec3<f32>, moon: vec3<f32>, turbidity: f32, strength: f32) -> vec3<f32> {
    if strength <= 0.0 {
        return vec3(0.0);
    }
    let up = normalize(vec3(moon.x, max(moon.y, 0.03), moon.z));
    let d = normalize(vec3(dir.x, max(dir.y, 0.0), dir.z) + vec3(0.0, 1e-3, 0.0));
    // Compress the bright region around the moon: the circumsolar term of the Perez formula would
    // otherwise brighten the whole sky when the moon is high. Only the brightness comes from the
    // day sky formula, because its color turns white near the light source. The glow around the
    // moon is not included.
    let lum = max(moon_sky_luma(dome_clear(d, up, turbidity)), 1e-4);
    return MOON_SKY_HUE * (MOON_SKY_KNEE * tanh(lum / MOON_SKY_KNEE)) * strength;
}
// Color of the moonlit sky, scaled to luminance 1: the day sky (0.3, 0.55, 0.95) × MOONLIGHT_TINT.
public const MOON_SKY_HUE: vec3<f32> = vec3(0.6684, 1.0533, 1.4481);
public const MOON_SKY_KNEE: f32 = 1.4;
