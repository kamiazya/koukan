// Shells of cloud layers: surfaces of constant height above a round Earth (WESL module
// `koukan_sky::shell`).

// A cloud layer is a shell at a fixed height above the ground that follows the curve of the Earth.
// The pattern is read where the view direction meets the shell; one unit of the pattern is the
// height ÷ DOME_PLANE. Clouds near the horizon are therefore far away (about 130 km for low
// clouds), finely detailed and dimmed by the air. Lengths are in km.
public const EARTH_KM: f32 = 6371.0;
public const DOME_PLANE: f32 = 1.8;
public const DOME_MID_HEIGHT: f32 = 4.0;
public const DOME_HIGH_HEIGHT: f32 = 9.0;
// Default angle covered by one pixel (rad). Octaves of the pattern finer than the width a pixel
// covers on the shell are replaced by their mean, so that clouds near the horizon do not flicker.
public const DOME_PIXEL: f32 = 0.001;
// Distance over which clouds fade into the air (km; aerial perspective). Clouds near the horizon
// blend into the sky color.
public const DOME_CLOUD_SEEN: f32 = 90.0;
// Variance of one octave of value noise (dome_noise), measured from 100,000 samples.
public const DOME_NOISE_VAR: f32 = 0.0514;

// Where the view direction [dir] meets the shell at the height [h] (km): position in the pattern
// (before moving it with the wind), width of the pattern covered by one pixel, and distance (km).
// [dir] is a unit vector with y up.
public struct Shell {
    at: vec2<f32>,
    foot: f32,
    reach: f32,
};
public fn cloud_shell(dir: vec3<f32>, h: f32) -> Shell {
    return cloud_shell_px(dir, h, DOME_PIXEL);
}
// `cloud_shell` with a given angle per pixel [pixel] (rad).
public fn cloud_shell_px(dir: vec3<f32>, h: f32, pixel: f32) -> Shell {
    // Triangle from the center of the Earth: t² + 2 R up t − h (2R + h) = 0. Near the zenith the
    // subtraction would lose digits, so the root is written as a quotient. Directions below the
    // horizon give the far side of the shell, through the Earth.
    let b = EARTH_KM * dir.y;
    let c = h * (2.0 * EARTH_KM + h);
    let root = sqrt(b * b + c);
    let t = select(root - b, c / (root + b), b > 0.0);
    // Sine of the angle at which the ray meets the shell (the more grazing, the farther one pixel
    // stretches into the distance).
    let slant = max((b + t) / (EARTH_KM + h), 0.01);
    let unit = DOME_PLANE / h;
    return Shell(dir.xz * (t * unit), t * pixel / slant * unit, t);
}
