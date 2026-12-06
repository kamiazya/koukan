// The width shape of one brush stroke of koukan-art's painting-style shaders (brush.wgsl):
// cv_stroke_lift and cv_stroke_width. Generated from a Lean model by koukan-evident through the
// shared IR of evidentc; do not edit. Claims: brush-manifest.json. WGSL only; no WESL-only
// syntax.

fn cv_stroke_lift(speed: f32) -> f32 {
    return ((0.5) * ((1.) - (speed))) + ((0.05) * (speed));
}

fn cv_stroke_width(t: f32, speed: f32, wide: f32, half_len: f32) -> f32 {
    let e06: f32 = 0.6;
    let q1: f32 = ((t) + (1.)) / ((1.) - (e06));
    let u1: f32 = select(select(q1, 0., (q1) < (0.)), 1., (1.) < (q1));
    let s1: f32 = ((u1) * (u1)) * ((3.) - ((2.) * (u1)));
    let fa: f32 = (1.) + ((0.08) * ((1.) - (s1)));
    let lift: f32 = ((0.5) * ((1.) - (speed))) + ((0.05) * (speed));
    let inner: f32 = ((0.7) * ((1.) - (speed))) + ((0.25) * (speed));
    let q2: f32 = ((t) - (lift)) / ((1.) - (lift));
    let u2: f32 = select(select(q2, 0., (q2) < (0.)), 1., (1.) < (q2));
    let s2: f32 = ((u2) * (u2)) * ((3.) - ((2.) * (u2)));
    let fb: f32 = ((1.) * ((1.) - (s2))) + ((inner) * (s2));
    let hl: f32 = select(half_len, 0.001, (half_len) < (0.001));
    let q: f32 = ((0.5) * (wide)) / (hl);
    let den: f32 = select(q, 0.001, (q) < (0.001));
    let q3: f32 = ((t) + (1.)) / (den);
    let u3: f32 = select(select(q3, 0., (q3) < (0.)), 1., (1.) < (q3));
    let w: f32 = (1.) - (u3);
    let r: f32 = sqrt((1.) - ((w) * (w)));
    let fc: f32 = ((0.6) * ((1.) - (r))) + ((1.) * (r));
    return ((fa) * (fb)) * (fc);
}
