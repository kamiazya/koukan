// Distant rain curtains and virga (WESL module `koukan_sky::rain`).
import package::noise::{dome_noise};

// A receding shower, as when a rainbow appears. It falls SHAFT_DIST away from the viewer, within
// about ±60° of the antisolar point, below the cloud base SHAFT_BASE. The distance and the base are
// chosen for appearance: rain from a truly lower base (Espy's formula) falls nearer, and the
// rainbow appears at the same height. The rain left after evaporation is read as a fraction worked
// out for the true base. Rain is stronger and weaker within the shower: dense shafts are about
// SHAFT_CELL wide and the streaks in them about SHAFT_STREAK wide. Between shafts it does not fall
// to 0, so a narrow view still has rain to show a rainbow. The opacity is 1 − e^−τ over a path
// SHAFT_WIDTH through the rain (τ = extinction × path). The extinction is σ = 0.25 R^0.63 per km
// (Atlas 1953; `sky::aerial::precipitation_per_km`). With the raindrop diameter D0 = 0.89 R^0.21
// (Marshall–Palmer; `sky::rainbow::drop_size`) it becomes σ = 0.25 (D0 / 0.89)^3, as 0.63 ÷ 0.21 =
// 3. Lengths are in km. RAIN_OLD is not read in this module.
public const RAIN_OLD: bool = false;
public const SHAFT_DIST: f32 = 6.5;
public const SHAFT_WIDTH: f32 = 3.0;
public const SHAFT_CELL: f32 = 1.0;
public const SHAFT_BASE: f32 = 1.2;
public const SHAFT_STREAK: f32 = 0.15;
public const RAIN_SIGMA_K: f32 = 0.25;
public const RAIN_SIGMA_POW: f32 = 0.63;
public const RAIN_DROP_K: f32 = 0.89;
public const RAIN_DROP_POW: f32 = 0.21;

// Optical thickness of rain with drops of diameter [drop] (mm) over the path SHAFT_WIDTH.
public fn shaft_depth(drop: f32) -> f32 {
    let sigma = RAIN_SIGMA_K * pow(max(drop, 0.05) / RAIN_DROP_K, RAIN_SIGMA_POW / RAIN_DROP_POW);
    return sigma * SHAFT_WIDTH;
}

// Virga (see sky::virga): rain that falls from a cloud base and evaporates in dry air. Returns the
// fraction of the rain's optical thickness left at [up], the height as a fraction from the ground
// (0) to the cloud base (1). [virga] holds the fractions left at the ground (x) and at half the
// height of the base (y); it is 1 at the base. The caller works them out from the evaporation of
// drops falling from the true cloud base (Espy). In between, the values are joined by straight
// lines.
public fn virga_left(up: f32, virga: vec2<f32>) -> f32 {
    let t = clamp(up, 0.0, 1.0) * 2.0;
    return select(mix(virga.y, 1.0, t - 1.0), mix(virga.x, virga.y, t), t < 1.0);
}

// The shower at the azimuth [daz] (rad, positive to the right) from the antisolar point and the
// elevation [el] (rad), for drops of diameter [drop] (mm). x is the opacity of the visible rain
// curtain (0 to 1), used to blend toward the color of the rain. y is the relative amount of rain,
// for the brightness of a rainbow, with a broadly blurred edge. [seed] sets the pattern. If [land]
// is true the cloud base is ignored, for rain in front of land, which is below the base. [virga] is
// the rain left by evaporation (see virga_left).
public fn rain_shaft(daz: f32, el: f32, drop: f32, seed: f32, land: bool, virga: vec2<f32>) -> vec2<f32> {
    // Rain falls at a slant in the wind, so the azimuth shifts with height (without this, a narrow
    // view shows horizontal bands).
    let x = (daz + 0.25 * el) * SHAFT_DIST;
    let raw = max(dome_noise(vec2(x / SHAFT_CELL + seed * 7.0, 0.0)), dome_noise(vec2(x / (2.5 * SHAFT_CELL) + seed * 3.0, 3.0)) - 0.05);
    let cells = smoothstep(0.3, 0.7, raw);
    let streak = 0.8 + 0.2 * dome_noise(vec2(x / SHAFT_STREAK, 5.0 + seed));
    let away = smoothstep(0.3, 0.7, cos(daz));
    let base = atan(SHAFT_BASE * (0.85 + 0.3 * dome_noise(vec2(x / 6.0, 13.0 + seed))) / SHAFT_DIST);
    let under = select((1.0 - smoothstep(0.8 * base, base, el)) * smoothstep(-0.004, 0.004, el), 1.0, land);
    // Rain left at this height in the shafts (SHAFT_DIST away).
    let left = virga_left(tan(max(el, 0.0)) * SHAFT_DIST / SHAFT_BASE, virga);
    let opacity = 1.0 - exp(-shaft_depth(drop) * left);
    let seen = away * under;
    return vec2((0.3 + 0.7 * cells) * streak * opacity * seen, (0.45 + 0.55 * cells) * seen * left);
}
