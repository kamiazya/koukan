// Lookup in the table of rainbow light (WESL module `koukan_sky::rainbow`).

// The CPU makes the table (sky::rainbow::glow_table) of sunlight scattered by raindrops (water
// spheres in geometrical optics with Fresnel reflection). It has BOW_ROWS rows, one every BOW_STEP°
// of angle from the antisolar point, starting at BOW_FROM°. Its values are relative to the
// brightness of a sunlit white surface, divided by the opacity of the rain. To draw a rainbow, add
// sunlit white × table × opacity of the rain curtain (x of rain_shaft). The primary and secondary
// bows, the brightness inside the primary and the dark band are all in the table. BOW_OLD is not
// read in this module.
public const BOW_OLD: bool = false;
public const BOW_FROM: f32 = 30.0;
public const BOW_STEP: f32 = 0.25;
public const BOW_ROWS: i32 = 113;

// The two table rows (x and y) to read for the angle [alpha] (degrees) from the antisolar point,
// and the fraction by which to mix them (z). z is negative outside the table.
public fn bow_row(alpha: f32) -> vec3<f32> {
    let u = (alpha - BOW_FROM) / BOW_STEP;
    if u < 0.0 || u > f32(BOW_ROWS - 1) {
        return vec3(0.0, 0.0, -1.0);
    }
    let i = min(floor(u), f32(BOW_ROWS - 2));
    return vec3(i, i + 1.0, u - i);
}
