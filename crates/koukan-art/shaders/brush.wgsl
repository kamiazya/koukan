// A brush stroke: where it lifts off (cv_stroke_lift) and its width factor along the stroke
// (cv_stroke_width). The same formulas in Rust: koukan_art::brush.
//
// Written by hand in the original koukan-art sources; kept as the GPU code of
// koukan_art since koukan's Lean models were removed. Plain WGSL; no imports.
// Changed: pow(w, 2.0) is w * w.

fn cv_stroke_lift(speed: f32) -> f32 {
    return mix(0.5, 0.05, speed);
}

// The factor of the brush width (at the entry 8% thicker, carrying paint, with only the corners
// rounded (a half circle looked like a round pill); the faster the brush, the earlier it lifts
// off, thinning to 0.25 to 0.7)
fn cv_stroke_width(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    let w = 1.0 - clamp((t + 1.0) / max(0.5 * wide / max(half_len, 1e-3), 1e-3), 0.0, 1.0);
    return (1.0 + 0.08 * (1.0 - smoothstep(-1.0, -0.6, t))) * mix(1.0, mix(0.7, 0.25, speed), smoothstep(cv_stroke_lift(speed), 1.0, t))
        * mix(0.6, 1.0, sqrt(1.0 - w * w));
}
