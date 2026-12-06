// A hand copy of koukan-art shaders/brush.wgsl (the original koukan-art sources, git blob
// bb3bef853ab110349114935d0cd362b42cf100f5), for the comparison on the GPU (tests/gpu.rs) and for
// naga (check.sh); src/brush.wesl replaces it. The function bodies are verbatim. Changed: the
// comments are translated from Japanese into English, and the WESL visibility keyword `public`
// before each `fn` is removed, so that the file is a plain WGSL module.
//
// The shape of one brush stroke (used both by the painting styles applied to the screen, before
// canvas.wgsl, and by the lines of the key block of the woodblock-print scenery). Stroke
// coordinates: t = distance along the stroke direction / half the length (-1 is the entry, 1 the
// exit), [speed] is the speed of the brush (0 slow to 1 fast), [wide] is the width of the brush
// and [half_len] half the length (both in the same unit). The thickness of the paint, the split
// bristle tips and the arc belong only to the flat brush of oil painting, so `cv_stroke_*` of
// canvas.wgsl
// (the original comment ends here)

// Where the lift-off starts (in t; the faster the brush, the earlier)
fn cv_stroke_lift(speed: f32) -> f32 {
    return mix(0.5, 0.05, speed);
}

// The factor of the brush width (at the entry 8% thicker, carrying paint, with only the corners
// rounded (a half circle looked like a round pill); the faster the brush, the earlier it lifts
// off, thinning to 0.25 to 0.7)
fn cv_stroke_width(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    return (1.0 + 0.08 * (1.0 - smoothstep(-1.0, -0.6, t))) * mix(1.0, mix(0.7, 0.25, speed), smoothstep(cv_stroke_lift(speed), 1.0, t))
        * mix(0.6, 1.0, sqrt(1.0 - pow(1.0 - clamp((t + 1.0) / max(0.5 * wide / max(half_len, 1e-3), 1e-3), 0.0, 1.0), 2.0)));
}
