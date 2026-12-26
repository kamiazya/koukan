// Cirrus clouds (WESL module `koukan_sky::cirrus`).
import package::altocumulus::{AC_FBM_MEAN, AC_FBM_SD};
import package::noise::{dome_noise, dome_fbm};

// Streaks of ice crystals drawn out by the wind aloft (WMO International Cloud Atlas: white,
// delicate filaments, often hooked). A noise pattern stretched along one direction (that of the
// wind shear) is bent slowly, and the streaks gather in long patches that widen with the cloud
// amount. Patches cover amount ÷ CI_FILL of the sky, and above an amount of 0.6 the streaks also
// thicken. Measured cover at the amounts 0.2, 0.4, 0.6 and 0.8: 0.24, 0.39, 0.53 and 0.81. CI_UNIT:
// length of one unit of the pattern (km on the cloud surface). CI_FILL: fraction of a patch that
// streaks cover.
public const CI_UNIT: f32 = 5.0;
public const CI_FILL: f32 = 0.78;
public struct Cirrus {
    // Height above the edge of a streak (0 at the edge, positive inside; about 0.28 near the core).
    fiber: f32,
    // Density of the patch of streaks (0 to 1).
    group: f32,
    // How far streaks are wider than a pixel and can be resolved (at 0, use the mean density of the
    // patch).
    resolved: f32,
};
// [p] is the position on the cloud surface (km, after moving it with the wind), [amount] the cloud
// amount, [foot] the width covered by one pixel (km), and [along] a unit vector that sets the
// streak direction. The pattern is rotated by the angle of [along], so the streaks run along
// (along.x, -along.y).
public fn cirrus(p: vec2<f32>, amount: f32, foot: f32, along: vec2<f32>) -> Cirrus {
    var c: Cirrus;
    c.fiber = -1.0;
    // There are 4.5 streaks per unit of the pattern across the streaks; use the mean where they
    // cannot be resolved.
    c.resolved = 1.0 - smoothstep(0.3, 0.8, foot / CI_UNIT * 4.5);
    let u = p / CI_UNIT;
    let r = vec2(along.x * u.x - along.y * u.y, along.y * u.x + along.x * u.y);
    // Bend the streaks in broad waves, like hair (hooked cirrus).
    let bend = vec2(dome_noise(r * 0.7), dome_noise(r * 0.7 + vec2(7.3, 2.1))) - 0.5;
    let w = r + bend * vec2(0.6, 1.8);
    // Threshold at which the fraction of the area in patches is amount ÷ CI_FILL (the noise has the
    // same distribution as for altocumulus, AC_FBM_*).
    let share = clamp(amount / CI_FILL, 0.001, 0.985);
    let edge_at = AC_FBM_MEAN + AC_FBM_SD * log((1.0 - share) / share) / 1.702 - 0.1;
    c.group = smoothstep(edge_at, edge_at + 0.2, dome_fbm(vec2(w.x * 0.45, w.y * 1.2) + vec2(11.0, 2.0)));
    // No streaks outside the patches.
    if c.group < 0.002 {
        return c;
    }
    // The octaves of the streak pattern are not rotated, as rotation would break up the stretched
    // streaks.
    var q = vec2(w.x * 0.8, w.y * 4.5);
    var sum = 0.0;
    var amp = 0.5;
    for (var k = 0; k < 4; k++) {
        sum += amp * dome_noise(q);
        q = q * 2.07 + vec2(3.7, 1.9);
        amp *= 0.5;
    }
    c.fiber = sum / 0.9375 - (0.36 - 0.12 * smoothstep(0.6, 1.0, amount));
    return c;
}
