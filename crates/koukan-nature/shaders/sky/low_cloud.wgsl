// Edge and density of the low cloud layer (WESL module `koukan_sky::low_cloud`).

// Width, in values of the pattern, from the edge of the cloud (the threshold) to its thick core.
public const DOME_LOW_CORE: f32 = 0.3;
// Density of the thin cloud that fills the gaps of the pattern in unbroken rain cloud (cloud amount
// above 1).
public const OVERCAST_FLOOR: f32 = 0.85;

// Threshold of the pattern at which the edge of the low cloud starts (its middle is this + 0.06),
// chosen so that clouds cover the fraction [low_cover] of the area. The fBm of the pattern is taken
// as normally distributed with a mean of 0.5 and a standard deviation of LOW_FBM_SD, and its
// quantile is approximated by a logistic function (as in `altocumulus`).
public const LOW_FBM_SD: f32 = 0.131;
public fn low_edge(low_cover: f32) -> f32 {
    let share = clamp(low_cover, 0.001, 0.985);
    return 0.5 + LOW_FBM_SD * log((1.0 - share) / share) / 1.702 - 0.06;
}

// Density of low cloud for the pattern value [n] (x of dome_fbm_lod) and the variation [lost] by
// replacing octaves with their mean, for the low cloud amount [low_cover] and the cloud amount
// [cover]. The edge is blurred by the lost variation (the shares of cloud and gap within the
// pixel), so a distant layer becomes a pale surface at the mean cloud amount.
public fn low_dense(n: f32, lost: f32, low_cover: f32, cover: f32) -> f32 {
    // Values of the fBm lie mostly between 0.25 and 0.75, and the amount is converted to a
    // threshold in that range. When the amount exceeds 1 (unbroken rain cloud), thin cloud also
    // fills the gaps, which would otherwise show blue sky.
    let edge = low_edge(low_cover);
    let blur = 1.7 * lost;
    return max(smoothstep(edge - blur, edge + 0.12 + blur, n), OVERCAST_FLOOR * clamp((cover - 1.0) / 0.05, 0.0, 1.0))
        * step(0.001, low_cover);
}
