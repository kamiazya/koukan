// The tone steps of a woodblock print, from koukan-art's painting-style shaders (shin_hanga.wgsl):
// print_steps(l, steps, soft). Generated from a Lean model by koukan-evident through the shared IR
// of evidentc; do not edit. Claims: print-manifest.json. WGSL only; no WESL-only syntax.

fn print_steps(l: f32, steps: f32, soft: f32) -> f32 {
    let s: f32 = (l) * (steps);
    let ts: f32 = trunc(s);
    let fl: f32 = select(ts, (ts) - (1.), (s) < (ts));
    let f: f32 = (s) - (fl);
    let lo: f32 = (0.5) - (soft);
    let hi: f32 = (0.5) + (soft);
    let q: f32 = ((f) - (lo)) / ((hi) - (lo));
    let u: f32 = select(select(q, 0., (q) < (0.)), 1., (1.) < (q));
    let k: f32 = ((u) * (u)) * ((3.) - ((2.) * (u)));
    return ((fl) + (k)) / (steps);
}
