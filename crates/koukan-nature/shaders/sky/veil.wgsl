// Thin cloud layers: altostratus and cirrostratus (WESL module `koukan_sky::veil`).
import package::noise::{dome_noise};

// A single sheet that covers a wide part of the sky. The cloud amount is the fraction of the sky
// covered (as in the WMO cloud amount and in cloud_area_fraction of MET Norway), so the sheet
// covers that fraction (a threshold on noise with the distribution VEIL_FBM_*; measured cover at
// the amounts 0.2, 0.4, 0.6 and 0.8: 0.24, 0.42, 0.58 and 0.77), and its edge is blurred over a few
// km. The density depends on the type of cloud: through altostratus the sun looks as if seen
// through ground glass, and cirrostratus is thin enough for halos and for shadows cast by the sun.
// The sheet thickens from its edge inward. AS_UNIT, CS_UNIT: length of one unit of the pattern
// (km). These clouds spread over hundreds of km, and the visible sky (200 to 300 km to the horizon
// for layers at 4 to 9 km) holds a few sheets.
public const AS_UNIT: f32 = 40.0;
public const CS_UNIT: f32 = 60.0;
// Opacity of the sheets (the sun shows through even an overcast sky), and the blur of the edge (in
// values of the noise).
public const AS_ALPHA: f32 = 0.85;
public const CS_ALPHA: f32 = 0.45;
public const VEIL_SOFT: f32 = 0.08;
// Measured mean and standard deviation of the noise (the first 2 octaves of dome_fbm; the edge is
// blurred, so finer octaves are not needed).
public const VEIL_FBM_MEAN: f32 = 0.373;
public const VEIL_FBM_SD: f32 = 0.125;
// Opacity of a sheet that covers the fraction [amount] of the sky. [p] is the position on the cloud
// surface (km), [unit] the length of one unit of the pattern (km), [seed] an offset of the pattern,
// [alpha] the opacity in the middle of the sheet, and [thin] the fraction of it near the edge. The
// opacity comes from the same noise: the sheet thickens from its edge inward.
public fn veil_cover(p: vec2<f32>, amount: f32, unit: f32, seed: vec2<f32>, alpha: f32, thin: f32) -> f32 {
    let share = clamp(amount, 0.001, 0.985);
    let edge_at = VEIL_FBM_MEAN + VEIL_FBM_SD * log((1.0 - share) / share) / 1.702;
    let q = p / unit + seed;
    let n = 0.5 * dome_noise(q) + 0.25 * dome_noise(mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * q * 2.03 + vec2(1.7, 9.2));
    return smoothstep(edge_at - VEIL_SOFT, edge_at + VEIL_SOFT, n) * alpha * mix(thin, 1.0, smoothstep(edge_at, edge_at + 0.25, n));
}
// Opacity of altostratus (0 to 1).
public fn altostratus_veil(p: vec2<f32>, amount: f32) -> f32 {
    return veil_cover(p, amount, AS_UNIT, vec2(3.1, 7.7), AS_ALPHA, 0.8);
}
// Opacity of cirrostratus (0 to 1).
public fn cirrostratus_veil(p: vec2<f32>, amount: f32) -> f32 {
    return veil_cover(p, amount, CS_UNIT, vec2(13.0, 5.0), CS_ALPHA, 0.75);
}
