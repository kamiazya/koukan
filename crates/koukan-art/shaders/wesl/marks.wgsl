import package::brush::{cv_stroke_lift};
import package::color::{value_noise};

// The marks of painting (the mark systems of Willats): the shape of a stroke and the movement of its paint,
// independent of the style. Pigments and layers are in pigment.wgsl

// ---- One stroke of a flat brush (shared by all styles) ---- The coordinates of a stroke: u is the distance along
// the stroke (px), v across it (px), t = u / half the length (−1 is the entry, 1 the exit). [speed] is the speed of
// the brush (0 slow to 1 fast). The thickness of the paint is written in the opacity of the painting as 1 + thickness
// (px of a picture 1200 px high); the caller lights it (light.wgsl)

// A fast stroke bends a little: turns the distance [v] across a straight stroke into the distance along the arc
// ([bend] is the strength of the bend, −0.45 to 0.45 × the speed)
public fn cv_stroke_bend(v: f32, t: f32, bend: f32, wide: f32) -> f32 {
    return v - bend * t * t * 0.5 * wide;
}

// (The width along a stroke, `cv_stroke_lift` and `cv_stroke_width`, is in brush.wgsl)

// The bristle tips at the exit of a fast stroke (0 to 1): each streak ends at its own place, about half of the
// streaks break off on the way, and the paint runs dry along the streaks
public fn cv_stroke_split(t: f32, v: f32, wide: f32, speed: f32, h2: f32, h3: f32) -> f32 {
    let bristle = value_noise(vec2(v / max(wide, 1.0) * 14.0, h2 * 7.0));
    let tip_end = 1.0 - 0.7 * speed * bristle;
    let tail = smoothstep(cv_stroke_lift(speed), 1.0, t) * speed;
    return (1.0 - smoothstep(tip_end - 0.05, tip_end, t))
        * (1.0 - tail * step(value_noise(vec2(v / max(wide, 1.0) * 9.0, h3 * 5.0)), 0.5))
        * mix(1.0, smoothstep(0.25, 0.55, bristle), tail);
}

// The thickness of the paint of a flat stroke (a factor): at the start the loaded paint touches and forms a small
// heap, and it thins as the brush runs out (sooner for a fast brush). The paint pushed aside forms ridges at both
// edges; a brush that stops slowly heaps paint where it stops, one that lifts fast fades out. Where paint is short
// the ridges vanish and the grooves of the bristles remain. The start, the end and the edges rise smoothly from 0 (a
// sudden drop drew a line of light and dark around every stroke, like the edge of cut paper). [a] is the position
// towards the edge (0 the middle to 1 the edge)
public fn cv_stroke_paint(a: f32, t: f32, speed: f32, v: f32, u: f32, wide: f32, h2: f32, h3: f32) -> f32 {
    let along = clamp((t + 1.0) * 0.5, 0.0, 1.0);
    let amount = mix(1.0, mix(0.55, 0.2, speed), pow(along, mix(1.2, 0.7, speed)));
    // (w * w, not pow(w, 2.0): WGSL does not define pow for a negative w)
    let start = (along - 0.1) / 0.07;
    let end = (along - 0.9) / 0.05;
    let start_heap = 0.7 * exp(-(start * start));
    let end_heap = 0.6 * (1.0 - speed) * exp(-(end * end));
    let ends = smoothstep(0.0, 0.1, along) * (1.0 - smoothstep(0.9, 1.0, along));
    let ridge = amount * 0.45 * smoothstep(0.35, 0.72, a) * (1.0 - smoothstep(0.72, 1.0, a));
    let body = amount * (1.0 - smoothstep(0.55, 1.0, a));
    let groove_f = 22.0 / max(wide, 1.0);
    let groove = (0.04 + 0.14 * (1.0 - amount)) * sin(v * groove_f + h2 * 6.0)
        * (0.5 + 0.5 * value_noise(vec2(u / max(wide, 1.0) * 2.0, h3 * 9.0))) * (1.0 - a);
    return (body + ridge + groove) * ends + (start_heap + end_heap) * (1.0 - a * a);
}

// The outline of a flat stroke (0 to 1): a rectangle with rounded corners (the radius is [round_k] × the width), its
// edge wavering along the stroke by ±[ragged] × the width. [soft] is the softness of the edge (px), above 0 and not
// subnormal (WGSL leaves smoothstep indeterminate for an empty edge). The layer of each medium decides how much the
// edge wavers
public fn cv_stroke_outline(u: f32, v: f32, half_w: f32, end_len: f32, soft: f32, round_k: f32, ragged: f32, h: f32) -> f32 {
    let hw = max(half_w, 1e-3) * (1.0 + ragged * (2.0 * value_noise(vec2(u / (max(half_w, 1e-3) * 1.4), h * 41.0)) - 1.0));
    let r = min(hw * round_k, max(end_len, 0.0));
    let q = vec2(abs(u) - (end_len - r), abs(v) - (hw - r));
    let sd = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    return 1.0 - smoothstep(-soft, 0.0, sd);
}
