// Adaptation of the eye to a bright sky (WESL module `koukan_sky::adapt`).
import kasane::color::{luma as adapt_luma};

// Adaptation of the eye as the sky darkens. The brightness L of sunlight on clouds is raised to
// L^(1−x), with x = DOME_SUN_ADAPT, and its hue is kept. With the physical value, clouds lit by the
// setting sun would look gray and darker than the sky. DOME_DUSK_DIRECT is the factor on direct
// sunlight once it is dusk.
public const DOME_SUN_ADAPT: f32 = 0.6;
public const DOME_DUSK_DIRECT: f32 = 2.55;

// Raises only the brightness of the sunlight [c] on clouds, by adaptation. 0 stays 0, and colors of
// luminance 1 or more are unchanged.
public fn adapted(c: vec3<f32>) -> vec3<f32> {
    let l = adapt_luma(c);
    return c * pow(clamp(l, 1e-4, 1.0), -DOME_SUN_ADAPT);
}
