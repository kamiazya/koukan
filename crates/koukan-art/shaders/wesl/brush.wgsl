// The shape of one stroke (a brush of any medium). The
// coordinate of a stroke: t = the distance along the stroke / half its length (−1 is the entry, 1 the exit); [speed]
// is the speed of the brush (0 slow to 1 fast), [wide] its width and [half_len] half its length (in the same unit).
// The thickness of the paint, the split tips and the bend belong only to the flat oil brush: `cv_stroke_*` in
// marks.wgsl

// Where the stroke starts to lift off (t; earlier for a faster brush)
public fn cv_stroke_lift(speed: f32) -> f32 {
    return mix(0.5, 0.05, speed);
}

// The factor of the brush width (at the entry 8% thicker, carrying paint, with only the corners rounded (a half
// circle looked like a round pill); the faster the brush, the earlier it lifts off, thinning to 0.25 to 0.7)
public fn cv_stroke_width(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    let w = 1.0 - clamp((t + 1.0) / max(0.5 * wide / max(half_len, 1e-3), 1e-3), 0.0, 1.0);
    return (1.0 + 0.08 * (1.0 - smoothstep(-1.0, -0.6, t))) * mix(1.0, mix(0.7, 0.25, speed), smoothstep(cv_stroke_lift(speed), 1.0, t))
        * mix(0.6, 1.0, sqrt(1.0 - w * w));
}
