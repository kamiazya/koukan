// A hand copy of koukan-art marks.wgsl, for the comparison on the GPU (tests/gpu.rs) and for naga
// (check.sh); src/marks.wesl replaces it. Four functions of the original, in the form approved
// for this project: cv_stroke_bend, cv_stroke_split, cv_stroke_paint and cv_stroke_outline, where
// the edge wobble of the outline is the argument `ragged` (no default value). The function bodies
// are verbatim.
//
// The original imports cv_stroke_lift (brush.wgsl, tests/brush_original.wgsl) and value_noise
// (color.wgsl, tests/color_original.wgsl); the tests and check.sh put those two files before this
// one.

fn cv_stroke_bend(v: f32, t: f32, bend: f32, wide: f32) -> f32 {
    return v - bend * t * t * 0.5 * wide;
}

fn cv_stroke_split(t: f32, v: f32, wide: f32, speed: f32, h2: f32, h3: f32) -> f32 {
    let bristle = value_noise(vec2(v / max(wide, 1.0) * 14.0, h2 * 7.0));
    let tip_end = 1.0 - 0.7 * speed * bristle;
    let tail = smoothstep(cv_stroke_lift(speed), 1.0, t) * speed;
    return (1.0 - smoothstep(tip_end - 0.05, tip_end, t))
        * (1.0 - tail * step(value_noise(vec2(v / max(wide, 1.0) * 9.0, h3 * 5.0)), 0.5))
        * mix(1.0, smoothstep(0.25, 0.55, bristle), tail);
}

fn cv_stroke_paint(a: f32, t: f32, speed: f32, v: f32, u: f32, wide: f32, h2: f32, h3: f32) -> f32 {
    let along = clamp((t + 1.0) * 0.5, 0.0, 1.0);
    let amount = mix(1.0, mix(0.55, 0.2, speed), pow(along, mix(1.2, 0.7, speed)));
    let start_heap = 0.7 * exp(-pow((along - 0.1) / 0.07, 2.0));
    let end_heap = 0.6 * (1.0 - speed) * exp(-pow((along - 0.9) / 0.05, 2.0));
    let ends = smoothstep(0.0, 0.1, along) * (1.0 - smoothstep(0.9, 1.0, along));
    let ridge = amount * 0.45 * smoothstep(0.35, 0.72, a) * (1.0 - smoothstep(0.72, 1.0, a));
    let body = amount * (1.0 - smoothstep(0.55, 1.0, a));
    let groove_f = 22.0 / max(wide, 1.0);
    let groove = (0.04 + 0.14 * (1.0 - amount)) * sin(v * groove_f + h2 * 6.0)
        * (0.5 + 0.5 * value_noise(vec2(u / max(wide, 1.0) * 2.0, h3 * 9.0))) * (1.0 - a);
    return (body + ridge + groove) * ends + (start_heap + end_heap) * (1.0 - a * a);
}

fn cv_stroke_outline(u: f32, v: f32, half_w: f32, end_len: f32, soft: f32, round_k: f32, ragged: f32, h: f32) -> f32 {
    let hw = max(half_w, 1e-3) * (1.0 + ragged * (2.0 * value_noise(vec2(u / (max(half_w, 1e-3) * 1.4), h * 41.0)) - 1.0));
    let r = min(hw * round_k, max(end_len, 0.0));
    let q = vec2(abs(u) - (end_len - r), abs(v) - (hw - r));
    let sd = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    return 1.0 - smoothstep(-soft, 0.0, sd);
}
