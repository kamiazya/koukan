//! Four stroke marks of koukan-art's painting-style shaders (`marks.wgsl`): `cv_stroke_bend`,
//! `cv_stroke_split`, `cv_stroke_outline`, and the parts `cv_stroke_paint_*` of `cv_stroke_paint`
//! that the IR can express (the caller supplies `pow` and `sin`; see marks-manifest.json).
//! Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not edit.
//! Claims: marks-manifest.json.

#[must_use]
pub fn cv_stroke_bend(v: f32, t: f32, bend: f32, wide: f32) -> f32 {
    (v) - (((((bend) * (t)) * (t)) * (0.5)) * (wide))
}

#[must_use]
pub fn cv_stroke_split(t: f32, v: f32, wide: f32, speed: f32, h2: f32, h3: f32) -> f32 {
    let mw: f32 = if (wide) < (1.) { 1. } else { wide };
    let sv: f32 = (v) / (mw);
    let b_px: f32 = (sv) * (14.);
    let b_py: f32 = (h2) * (7.);
    let b_tx: f32 = b_px.trunc();
    let b_ix: f32 = if (b_px) < (b_tx) { (b_tx) - (1.) } else { b_tx };
    let b_ty: f32 = b_py.trunc();
    let b_iy: f32 = if (b_py) < (b_ty) { (b_ty) - (1.) } else { b_ty };
    let b_fx: f32 = (b_px) - (b_ix);
    let b_fy: f32 = (b_py) - (b_iy);
    let b_ux: f32 = ((b_fx) * (b_fx)) * ((3.) - ((2.) * (b_fx)));
    let b_uy: f32 = ((b_fy) * (b_fy)) * ((3.) - ((2.) * (b_fy)));
    let b_a_vx: f32 = (b_ix) * (0.1031);
    let b_a_tx: f32 = b_a_vx.trunc();
    let b_a_fx: f32 = if (b_a_vx) < (b_a_tx) { (b_a_tx) - (1.) } else { b_a_tx };
    let b_a_qx: f32 = (b_a_vx) - (b_a_fx);
    let b_a_vy: f32 = (b_iy) * (0.1030);
    let b_a_ty: f32 = b_a_vy.trunc();
    let b_a_fy: f32 = if (b_a_vy) < (b_a_ty) { (b_a_ty) - (1.) } else { b_a_ty };
    let b_a_qy: f32 = (b_a_vy) - (b_a_fy);
    let b_a_dq: f32 = ((b_a_qx) * ((b_a_qy) + (33.33))) + ((b_a_qy) * ((b_a_qx) + (33.33)));
    let b_a_ax: f32 = (b_a_qx) + (b_a_dq);
    let b_a_ay: f32 = (b_a_qy) + (b_a_dq);
    let b_a_w: f32 = ((b_a_ax) + (b_a_ay)) * (b_a_ax);
    let b_a_tw: f32 = b_a_w.trunc();
    let b_a_fw: f32 = if (b_a_w) < (b_a_tw) { (b_a_tw) - (1.) } else { b_a_tw };
    let b_a_h: f32 = (b_a_w) - (b_a_fw);
    let b_b_vx: f32 = ((b_ix) + (1.)) * (0.1031);
    let b_b_tx: f32 = b_b_vx.trunc();
    let b_b_fx: f32 = if (b_b_vx) < (b_b_tx) { (b_b_tx) - (1.) } else { b_b_tx };
    let b_b_qx: f32 = (b_b_vx) - (b_b_fx);
    let b_b_vy: f32 = ((b_iy) + (0.)) * (0.1030);
    let b_b_ty: f32 = b_b_vy.trunc();
    let b_b_fy: f32 = if (b_b_vy) < (b_b_ty) { (b_b_ty) - (1.) } else { b_b_ty };
    let b_b_qy: f32 = (b_b_vy) - (b_b_fy);
    let b_b_dq: f32 = ((b_b_qx) * ((b_b_qy) + (33.33))) + ((b_b_qy) * ((b_b_qx) + (33.33)));
    let b_b_ax: f32 = (b_b_qx) + (b_b_dq);
    let b_b_ay: f32 = (b_b_qy) + (b_b_dq);
    let b_b_w: f32 = ((b_b_ax) + (b_b_ay)) * (b_b_ax);
    let b_b_tw: f32 = b_b_w.trunc();
    let b_b_fw: f32 = if (b_b_w) < (b_b_tw) { (b_b_tw) - (1.) } else { b_b_tw };
    let b_b_h: f32 = (b_b_w) - (b_b_fw);
    let b_c_vx: f32 = ((b_ix) + (0.)) * (0.1031);
    let b_c_tx: f32 = b_c_vx.trunc();
    let b_c_fx: f32 = if (b_c_vx) < (b_c_tx) { (b_c_tx) - (1.) } else { b_c_tx };
    let b_c_qx: f32 = (b_c_vx) - (b_c_fx);
    let b_c_vy: f32 = ((b_iy) + (1.)) * (0.1030);
    let b_c_ty: f32 = b_c_vy.trunc();
    let b_c_fy: f32 = if (b_c_vy) < (b_c_ty) { (b_c_ty) - (1.) } else { b_c_ty };
    let b_c_qy: f32 = (b_c_vy) - (b_c_fy);
    let b_c_dq: f32 = ((b_c_qx) * ((b_c_qy) + (33.33))) + ((b_c_qy) * ((b_c_qx) + (33.33)));
    let b_c_ax: f32 = (b_c_qx) + (b_c_dq);
    let b_c_ay: f32 = (b_c_qy) + (b_c_dq);
    let b_c_w: f32 = ((b_c_ax) + (b_c_ay)) * (b_c_ax);
    let b_c_tw: f32 = b_c_w.trunc();
    let b_c_fw: f32 = if (b_c_w) < (b_c_tw) { (b_c_tw) - (1.) } else { b_c_tw };
    let b_c_h: f32 = (b_c_w) - (b_c_fw);
    let b_d_vx: f32 = ((b_ix) + (1.)) * (0.1031);
    let b_d_tx: f32 = b_d_vx.trunc();
    let b_d_fx: f32 = if (b_d_vx) < (b_d_tx) { (b_d_tx) - (1.) } else { b_d_tx };
    let b_d_qx: f32 = (b_d_vx) - (b_d_fx);
    let b_d_vy: f32 = ((b_iy) + (1.)) * (0.1030);
    let b_d_ty: f32 = b_d_vy.trunc();
    let b_d_fy: f32 = if (b_d_vy) < (b_d_ty) { (b_d_ty) - (1.) } else { b_d_ty };
    let b_d_qy: f32 = (b_d_vy) - (b_d_fy);
    let b_d_dq: f32 = ((b_d_qx) * ((b_d_qy) + (33.33))) + ((b_d_qy) * ((b_d_qx) + (33.33)));
    let b_d_ax: f32 = (b_d_qx) + (b_d_dq);
    let b_d_ay: f32 = (b_d_qy) + (b_d_dq);
    let b_d_w: f32 = ((b_d_ax) + (b_d_ay)) * (b_d_ax);
    let b_d_tw: f32 = b_d_w.trunc();
    let b_d_fw: f32 = if (b_d_w) < (b_d_tw) { (b_d_tw) - (1.) } else { b_d_tw };
    let b_d_h: f32 = (b_d_w) - (b_d_fw);
    let b_m1: f32 = ((b_a_h) * ((1.) - (b_ux))) + ((b_b_h) * (b_ux));
    let b_m2: f32 = ((b_c_h) * ((1.) - (b_ux))) + ((b_d_h) * (b_ux));
    let bristle: f32 = ((b_m1) * ((1.) - (b_uy))) + ((b_m2) * (b_uy));
    let tip: f32 = (1.) - (((0.7) * (speed)) * (bristle));
    let lift: f32 = ((0.5) * ((1.) - (speed))) + ((0.05) * (speed));
    let q1: f32 = ((t) - (lift)) / ((1.) - (lift));
    let u1: f32 = if (1.) < (q1) { 1. } else { if (q1) < (0.) { 0. } else { q1 } };
    let tail: f32 = (((u1) * (u1)) * ((3.) - ((2.) * (u1)))) * (speed);
    let g_px: f32 = (sv) * (9.);
    let g_py: f32 = (h3) * (5.);
    let g_tx: f32 = g_px.trunc();
    let g_ix: f32 = if (g_px) < (g_tx) { (g_tx) - (1.) } else { g_tx };
    let g_ty: f32 = g_py.trunc();
    let g_iy: f32 = if (g_py) < (g_ty) { (g_ty) - (1.) } else { g_ty };
    let g_fx: f32 = (g_px) - (g_ix);
    let g_fy: f32 = (g_py) - (g_iy);
    let g_ux: f32 = ((g_fx) * (g_fx)) * ((3.) - ((2.) * (g_fx)));
    let g_uy: f32 = ((g_fy) * (g_fy)) * ((3.) - ((2.) * (g_fy)));
    let g_a_vx: f32 = (g_ix) * (0.1031);
    let g_a_tx: f32 = g_a_vx.trunc();
    let g_a_fx: f32 = if (g_a_vx) < (g_a_tx) { (g_a_tx) - (1.) } else { g_a_tx };
    let g_a_qx: f32 = (g_a_vx) - (g_a_fx);
    let g_a_vy: f32 = (g_iy) * (0.1030);
    let g_a_ty: f32 = g_a_vy.trunc();
    let g_a_fy: f32 = if (g_a_vy) < (g_a_ty) { (g_a_ty) - (1.) } else { g_a_ty };
    let g_a_qy: f32 = (g_a_vy) - (g_a_fy);
    let g_a_dq: f32 = ((g_a_qx) * ((g_a_qy) + (33.33))) + ((g_a_qy) * ((g_a_qx) + (33.33)));
    let g_a_ax: f32 = (g_a_qx) + (g_a_dq);
    let g_a_ay: f32 = (g_a_qy) + (g_a_dq);
    let g_a_w: f32 = ((g_a_ax) + (g_a_ay)) * (g_a_ax);
    let g_a_tw: f32 = g_a_w.trunc();
    let g_a_fw: f32 = if (g_a_w) < (g_a_tw) { (g_a_tw) - (1.) } else { g_a_tw };
    let g_a_h: f32 = (g_a_w) - (g_a_fw);
    let g_b_vx: f32 = ((g_ix) + (1.)) * (0.1031);
    let g_b_tx: f32 = g_b_vx.trunc();
    let g_b_fx: f32 = if (g_b_vx) < (g_b_tx) { (g_b_tx) - (1.) } else { g_b_tx };
    let g_b_qx: f32 = (g_b_vx) - (g_b_fx);
    let g_b_vy: f32 = ((g_iy) + (0.)) * (0.1030);
    let g_b_ty: f32 = g_b_vy.trunc();
    let g_b_fy: f32 = if (g_b_vy) < (g_b_ty) { (g_b_ty) - (1.) } else { g_b_ty };
    let g_b_qy: f32 = (g_b_vy) - (g_b_fy);
    let g_b_dq: f32 = ((g_b_qx) * ((g_b_qy) + (33.33))) + ((g_b_qy) * ((g_b_qx) + (33.33)));
    let g_b_ax: f32 = (g_b_qx) + (g_b_dq);
    let g_b_ay: f32 = (g_b_qy) + (g_b_dq);
    let g_b_w: f32 = ((g_b_ax) + (g_b_ay)) * (g_b_ax);
    let g_b_tw: f32 = g_b_w.trunc();
    let g_b_fw: f32 = if (g_b_w) < (g_b_tw) { (g_b_tw) - (1.) } else { g_b_tw };
    let g_b_h: f32 = (g_b_w) - (g_b_fw);
    let g_c_vx: f32 = ((g_ix) + (0.)) * (0.1031);
    let g_c_tx: f32 = g_c_vx.trunc();
    let g_c_fx: f32 = if (g_c_vx) < (g_c_tx) { (g_c_tx) - (1.) } else { g_c_tx };
    let g_c_qx: f32 = (g_c_vx) - (g_c_fx);
    let g_c_vy: f32 = ((g_iy) + (1.)) * (0.1030);
    let g_c_ty: f32 = g_c_vy.trunc();
    let g_c_fy: f32 = if (g_c_vy) < (g_c_ty) { (g_c_ty) - (1.) } else { g_c_ty };
    let g_c_qy: f32 = (g_c_vy) - (g_c_fy);
    let g_c_dq: f32 = ((g_c_qx) * ((g_c_qy) + (33.33))) + ((g_c_qy) * ((g_c_qx) + (33.33)));
    let g_c_ax: f32 = (g_c_qx) + (g_c_dq);
    let g_c_ay: f32 = (g_c_qy) + (g_c_dq);
    let g_c_w: f32 = ((g_c_ax) + (g_c_ay)) * (g_c_ax);
    let g_c_tw: f32 = g_c_w.trunc();
    let g_c_fw: f32 = if (g_c_w) < (g_c_tw) { (g_c_tw) - (1.) } else { g_c_tw };
    let g_c_h: f32 = (g_c_w) - (g_c_fw);
    let g_d_vx: f32 = ((g_ix) + (1.)) * (0.1031);
    let g_d_tx: f32 = g_d_vx.trunc();
    let g_d_fx: f32 = if (g_d_vx) < (g_d_tx) { (g_d_tx) - (1.) } else { g_d_tx };
    let g_d_qx: f32 = (g_d_vx) - (g_d_fx);
    let g_d_vy: f32 = ((g_iy) + (1.)) * (0.1030);
    let g_d_ty: f32 = g_d_vy.trunc();
    let g_d_fy: f32 = if (g_d_vy) < (g_d_ty) { (g_d_ty) - (1.) } else { g_d_ty };
    let g_d_qy: f32 = (g_d_vy) - (g_d_fy);
    let g_d_dq: f32 = ((g_d_qx) * ((g_d_qy) + (33.33))) + ((g_d_qy) * ((g_d_qx) + (33.33)));
    let g_d_ax: f32 = (g_d_qx) + (g_d_dq);
    let g_d_ay: f32 = (g_d_qy) + (g_d_dq);
    let g_d_w: f32 = ((g_d_ax) + (g_d_ay)) * (g_d_ax);
    let g_d_tw: f32 = g_d_w.trunc();
    let g_d_fw: f32 = if (g_d_w) < (g_d_tw) { (g_d_tw) - (1.) } else { g_d_tw };
    let g_d_h: f32 = (g_d_w) - (g_d_fw);
    let g_m1: f32 = ((g_a_h) * ((1.) - (g_ux))) + ((g_b_h) * (g_ux));
    let g_m2: f32 = ((g_c_h) * ((1.) - (g_ux))) + ((g_d_h) * (g_ux));
    let grain: f32 = ((g_m1) * ((1.) - (g_uy))) + ((g_m2) * (g_uy));
    let st: f32 = if (grain) < (0.50000006) { 1. } else { 0. };
    let lo: f32 = (tip) - (0.05);
    let q2: f32 = ((t) - (lo)) / ((tip) - (lo));
    let u2: f32 = if (1.) < (q2) { 1. } else { if (q2) < (0.) { 0. } else { q2 } };
    let fa: f32 = (1.) - (((u2) * (u2)) * ((3.) - ((2.) * (u2))));
    let fb: f32 = (1.) - ((tail) * (st));
    let e055: f32 = 0.55;
    let q3: f32 = ((bristle) - (0.25)) / ((e055) - (0.25));
    let u3: f32 = if (1.) < (q3) { 1. } else { if (q3) < (0.) { 0. } else { q3 } };
    let fc: f32 = ((1.) * ((1.) - (tail))) + ((((u3) * (u3)) * ((3.) - ((2.) * (u3)))) * (tail));
    ((fa) * (fb)) * (fc)
}

#[must_use]
pub fn cv_stroke_outline(u: f32, v: f32, half_w: f32, end_len: f32, soft: f32, round_k: f32, ragged: f32, h: f32) -> f32 {
    let mh: f32 = if (half_w) < (0.001) { 0.001 } else { half_w };
    let o_px: f32 = (u) / ((mh) * (1.4));
    let o_py: f32 = (h) * (41.);
    let o_tx: f32 = o_px.trunc();
    let o_ix: f32 = if (o_px) < (o_tx) { (o_tx) - (1.) } else { o_tx };
    let o_ty: f32 = o_py.trunc();
    let o_iy: f32 = if (o_py) < (o_ty) { (o_ty) - (1.) } else { o_ty };
    let o_fx: f32 = (o_px) - (o_ix);
    let o_fy: f32 = (o_py) - (o_iy);
    let o_ux: f32 = ((o_fx) * (o_fx)) * ((3.) - ((2.) * (o_fx)));
    let o_uy: f32 = ((o_fy) * (o_fy)) * ((3.) - ((2.) * (o_fy)));
    let o_a_vx: f32 = (o_ix) * (0.1031);
    let o_a_tx: f32 = o_a_vx.trunc();
    let o_a_fx: f32 = if (o_a_vx) < (o_a_tx) { (o_a_tx) - (1.) } else { o_a_tx };
    let o_a_qx: f32 = (o_a_vx) - (o_a_fx);
    let o_a_vy: f32 = (o_iy) * (0.1030);
    let o_a_ty: f32 = o_a_vy.trunc();
    let o_a_fy: f32 = if (o_a_vy) < (o_a_ty) { (o_a_ty) - (1.) } else { o_a_ty };
    let o_a_qy: f32 = (o_a_vy) - (o_a_fy);
    let o_a_dq: f32 = ((o_a_qx) * ((o_a_qy) + (33.33))) + ((o_a_qy) * ((o_a_qx) + (33.33)));
    let o_a_ax: f32 = (o_a_qx) + (o_a_dq);
    let o_a_ay: f32 = (o_a_qy) + (o_a_dq);
    let o_a_w: f32 = ((o_a_ax) + (o_a_ay)) * (o_a_ax);
    let o_a_tw: f32 = o_a_w.trunc();
    let o_a_fw: f32 = if (o_a_w) < (o_a_tw) { (o_a_tw) - (1.) } else { o_a_tw };
    let o_a_h: f32 = (o_a_w) - (o_a_fw);
    let o_b_vx: f32 = ((o_ix) + (1.)) * (0.1031);
    let o_b_tx: f32 = o_b_vx.trunc();
    let o_b_fx: f32 = if (o_b_vx) < (o_b_tx) { (o_b_tx) - (1.) } else { o_b_tx };
    let o_b_qx: f32 = (o_b_vx) - (o_b_fx);
    let o_b_vy: f32 = ((o_iy) + (0.)) * (0.1030);
    let o_b_ty: f32 = o_b_vy.trunc();
    let o_b_fy: f32 = if (o_b_vy) < (o_b_ty) { (o_b_ty) - (1.) } else { o_b_ty };
    let o_b_qy: f32 = (o_b_vy) - (o_b_fy);
    let o_b_dq: f32 = ((o_b_qx) * ((o_b_qy) + (33.33))) + ((o_b_qy) * ((o_b_qx) + (33.33)));
    let o_b_ax: f32 = (o_b_qx) + (o_b_dq);
    let o_b_ay: f32 = (o_b_qy) + (o_b_dq);
    let o_b_w: f32 = ((o_b_ax) + (o_b_ay)) * (o_b_ax);
    let o_b_tw: f32 = o_b_w.trunc();
    let o_b_fw: f32 = if (o_b_w) < (o_b_tw) { (o_b_tw) - (1.) } else { o_b_tw };
    let o_b_h: f32 = (o_b_w) - (o_b_fw);
    let o_c_vx: f32 = ((o_ix) + (0.)) * (0.1031);
    let o_c_tx: f32 = o_c_vx.trunc();
    let o_c_fx: f32 = if (o_c_vx) < (o_c_tx) { (o_c_tx) - (1.) } else { o_c_tx };
    let o_c_qx: f32 = (o_c_vx) - (o_c_fx);
    let o_c_vy: f32 = ((o_iy) + (1.)) * (0.1030);
    let o_c_ty: f32 = o_c_vy.trunc();
    let o_c_fy: f32 = if (o_c_vy) < (o_c_ty) { (o_c_ty) - (1.) } else { o_c_ty };
    let o_c_qy: f32 = (o_c_vy) - (o_c_fy);
    let o_c_dq: f32 = ((o_c_qx) * ((o_c_qy) + (33.33))) + ((o_c_qy) * ((o_c_qx) + (33.33)));
    let o_c_ax: f32 = (o_c_qx) + (o_c_dq);
    let o_c_ay: f32 = (o_c_qy) + (o_c_dq);
    let o_c_w: f32 = ((o_c_ax) + (o_c_ay)) * (o_c_ax);
    let o_c_tw: f32 = o_c_w.trunc();
    let o_c_fw: f32 = if (o_c_w) < (o_c_tw) { (o_c_tw) - (1.) } else { o_c_tw };
    let o_c_h: f32 = (o_c_w) - (o_c_fw);
    let o_d_vx: f32 = ((o_ix) + (1.)) * (0.1031);
    let o_d_tx: f32 = o_d_vx.trunc();
    let o_d_fx: f32 = if (o_d_vx) < (o_d_tx) { (o_d_tx) - (1.) } else { o_d_tx };
    let o_d_qx: f32 = (o_d_vx) - (o_d_fx);
    let o_d_vy: f32 = ((o_iy) + (1.)) * (0.1030);
    let o_d_ty: f32 = o_d_vy.trunc();
    let o_d_fy: f32 = if (o_d_vy) < (o_d_ty) { (o_d_ty) - (1.) } else { o_d_ty };
    let o_d_qy: f32 = (o_d_vy) - (o_d_fy);
    let o_d_dq: f32 = ((o_d_qx) * ((o_d_qy) + (33.33))) + ((o_d_qy) * ((o_d_qx) + (33.33)));
    let o_d_ax: f32 = (o_d_qx) + (o_d_dq);
    let o_d_ay: f32 = (o_d_qy) + (o_d_dq);
    let o_d_w: f32 = ((o_d_ax) + (o_d_ay)) * (o_d_ax);
    let o_d_tw: f32 = o_d_w.trunc();
    let o_d_fw: f32 = if (o_d_w) < (o_d_tw) { (o_d_tw) - (1.) } else { o_d_tw };
    let o_d_h: f32 = (o_d_w) - (o_d_fw);
    let o_m1: f32 = ((o_a_h) * ((1.) - (o_ux))) + ((o_b_h) * (o_ux));
    let o_m2: f32 = ((o_c_h) * ((1.) - (o_ux))) + ((o_d_h) * (o_ux));
    let nz: f32 = ((o_m1) * ((1.) - (o_uy))) + ((o_m2) * (o_uy));
    let hw: f32 = (mh) * ((1.) + ((ragged) * (((2.) * (nz)) - (1.))));
    let r: f32 = if (if (end_len) < (0.) { 0. } else { end_len }) < ((hw) * (round_k)) { if (end_len) < (0.) { 0. } else { end_len } } else { (hw) * (round_k) };
    let qx: f32 = (if (u) < (0.) { (0.) - (u) } else { u }) - ((end_len) - (r));
    let qy: f32 = (if (v) < (0.) { (0.) - (v) } else { v }) - ((hw) - (r));
    let mx: f32 = if (qx) < (0.) { 0. } else { qx };
    let my: f32 = if (qy) < (0.) { 0. } else { qy };
    let len: f32 = (((mx) * (mx)) + ((my) * (my))).sqrt();
    let sd: f32 = ((len) + (if (0.) < (if (qx) < (qy) { qy } else { qx }) { 0. } else { if (qx) < (qy) { qy } else { qx } })) - (r);
    let q: f32 = ((sd) + (soft)) / ((0.) + (soft));
    let us: f32 = if (1.) < (q) { 1. } else { if (q) < (0.) { 0. } else { q } };
    (1.) - (((us) * (us)) * ((3.) - ((2.) * (us))))
}

#[must_use]
pub fn cv_stroke_paint_along(t: f32) -> f32 {
    if (1.) < (((t) + (1.)) * (0.5)) { 1. } else { if (((t) + (1.)) * (0.5)) < (0.) { 0. } else { ((t) + (1.)) * (0.5) } }
}

#[must_use]
pub fn cv_stroke_paint_exponent(speed: f32) -> f32 {
    ((1.2) * ((1.) - (speed))) + ((0.7) * (speed))
}

#[must_use]
pub fn cv_stroke_paint_start_heap(along: f32) -> f32 {
    let w: f32 = ((along) - (0.1)) / (0.07);
    let sq: f32 = (w) * (w);
    let x: f32 = (0.) - (if (sq) < (87.) { sq } else { 87. });
    let t: f32 = ((x) * (1.4426950408889634)) + (127.5);
    let k: f32 = (t.trunc()) - (127.0);
    let r: f32 = ((x) - ((k) * (0.693145751953125))) - ((k) * (0.0000014286068203094172));
    let p: f32 = (1.0) + ((r) * ((1.0) + ((r) * ((0.5) + ((r) * ((0.16666666666666666) + ((r) * ((0.041666666666666664) + ((r) * ((0.008333333333333333) + ((r) * ((0.001388888888888889) + ((r) * (0.0001984126984126984))))))))))))));
    (0.7) * (if (sq) < (87.) { (p) * (f32::from_bits((t as u32) << 23u32)) } else { 0. })
}

#[must_use]
pub fn cv_stroke_paint_end_heap(along: f32, speed: f32) -> f32 {
    let w: f32 = ((along) - (0.9)) / (0.05);
    let sq: f32 = (w) * (w);
    let x: f32 = (0.) - (if (sq) < (87.) { sq } else { 87. });
    let t: f32 = ((x) * (1.4426950408889634)) + (127.5);
    let k: f32 = (t.trunc()) - (127.0);
    let r: f32 = ((x) - ((k) * (0.693145751953125))) - ((k) * (0.0000014286068203094172));
    let p: f32 = (1.0) + ((r) * ((1.0) + ((r) * ((0.5) + ((r) * ((0.16666666666666666) + ((r) * ((0.041666666666666664) + ((r) * ((0.008333333333333333) + ((r) * ((0.001388888888888889) + ((r) * (0.0001984126984126984))))))))))))));
    ((0.6) * ((1.) - (speed))) * (if (sq) < (87.) { (p) * (f32::from_bits((t as u32) << 23u32)) } else { 0. })
}

#[must_use]
pub fn cv_stroke_paint_phase(v: f32, wide: f32, h2: f32) -> f32 {
    let gf: f32 = (22.) / (if (wide) < (1.) { 1. } else { wide });
    ((v) * (gf)) + ((h2) * (6.))
}

#[must_use]
pub fn cv_stroke_paint_compose(a: f32, along: f32, speed: f32, u: f32, wide: f32, h3: f32, rise: f32, wave: f32, start_heap: f32, end_heap: f32) -> f32 {
    let amount: f32 = ((1.) * ((1.) - (rise))) + ((((0.55) * ((1.) - (speed))) + ((0.2) * (speed))) * (rise));
    let e01: f32 = 0.1;
    let q1: f32 = ((along) - (0.)) / ((e01) - (0.));
    let u1: f32 = if (1.) < (q1) { 1. } else { if (q1) < (0.) { 0. } else { q1 } };
    let e09: f32 = 0.9;
    let q2: f32 = ((along) - (e09)) / ((1.) - (e09));
    let u2: f32 = if (1.) < (q2) { 1. } else { if (q2) < (0.) { 0. } else { q2 } };
    let ends: f32 = (((u1) * (u1)) * ((3.) - ((2.) * (u1)))) * ((1.) - (((u2) * (u2)) * ((3.) - ((2.) * (u2)))));
    let e072: f32 = 0.72;
    let q3: f32 = ((a) - (0.35)) / ((e072) - (0.35));
    let u3: f32 = if (1.) < (q3) { 1. } else { if (q3) < (0.) { 0. } else { q3 } };
    let q4: f32 = ((a) - (e072)) / ((1.) - (e072));
    let u4: f32 = if (1.) < (q4) { 1. } else { if (q4) < (0.) { 0. } else { q4 } };
    let ridge: f32 = (((amount) * (0.45)) * (((u3) * (u3)) * ((3.) - ((2.) * (u3))))) * ((1.) - (((u4) * (u4)) * ((3.) - ((2.) * (u4)))));
    let e055: f32 = 0.55;
    let q5: f32 = ((a) - (e055)) / ((1.) - (e055));
    let u5: f32 = if (1.) < (q5) { 1. } else { if (q5) < (0.) { 0. } else { q5 } };
    let body: f32 = (amount) * ((1.) - (((u5) * (u5)) * ((3.) - ((2.) * (u5)))));
    let n_px: f32 = ((u) / (if (wide) < (1.) { 1. } else { wide })) * (2.);
    let n_py: f32 = (h3) * (9.);
    let n_tx: f32 = n_px.trunc();
    let n_ix: f32 = if (n_px) < (n_tx) { (n_tx) - (1.) } else { n_tx };
    let n_ty: f32 = n_py.trunc();
    let n_iy: f32 = if (n_py) < (n_ty) { (n_ty) - (1.) } else { n_ty };
    let n_fx: f32 = (n_px) - (n_ix);
    let n_fy: f32 = (n_py) - (n_iy);
    let n_ux: f32 = ((n_fx) * (n_fx)) * ((3.) - ((2.) * (n_fx)));
    let n_uy: f32 = ((n_fy) * (n_fy)) * ((3.) - ((2.) * (n_fy)));
    let n_a_vx: f32 = (n_ix) * (0.1031);
    let n_a_tx: f32 = n_a_vx.trunc();
    let n_a_fx: f32 = if (n_a_vx) < (n_a_tx) { (n_a_tx) - (1.) } else { n_a_tx };
    let n_a_qx: f32 = (n_a_vx) - (n_a_fx);
    let n_a_vy: f32 = (n_iy) * (0.1030);
    let n_a_ty: f32 = n_a_vy.trunc();
    let n_a_fy: f32 = if (n_a_vy) < (n_a_ty) { (n_a_ty) - (1.) } else { n_a_ty };
    let n_a_qy: f32 = (n_a_vy) - (n_a_fy);
    let n_a_dq: f32 = ((n_a_qx) * ((n_a_qy) + (33.33))) + ((n_a_qy) * ((n_a_qx) + (33.33)));
    let n_a_ax: f32 = (n_a_qx) + (n_a_dq);
    let n_a_ay: f32 = (n_a_qy) + (n_a_dq);
    let n_a_w: f32 = ((n_a_ax) + (n_a_ay)) * (n_a_ax);
    let n_a_tw: f32 = n_a_w.trunc();
    let n_a_fw: f32 = if (n_a_w) < (n_a_tw) { (n_a_tw) - (1.) } else { n_a_tw };
    let n_a_h: f32 = (n_a_w) - (n_a_fw);
    let n_b_vx: f32 = ((n_ix) + (1.)) * (0.1031);
    let n_b_tx: f32 = n_b_vx.trunc();
    let n_b_fx: f32 = if (n_b_vx) < (n_b_tx) { (n_b_tx) - (1.) } else { n_b_tx };
    let n_b_qx: f32 = (n_b_vx) - (n_b_fx);
    let n_b_vy: f32 = ((n_iy) + (0.)) * (0.1030);
    let n_b_ty: f32 = n_b_vy.trunc();
    let n_b_fy: f32 = if (n_b_vy) < (n_b_ty) { (n_b_ty) - (1.) } else { n_b_ty };
    let n_b_qy: f32 = (n_b_vy) - (n_b_fy);
    let n_b_dq: f32 = ((n_b_qx) * ((n_b_qy) + (33.33))) + ((n_b_qy) * ((n_b_qx) + (33.33)));
    let n_b_ax: f32 = (n_b_qx) + (n_b_dq);
    let n_b_ay: f32 = (n_b_qy) + (n_b_dq);
    let n_b_w: f32 = ((n_b_ax) + (n_b_ay)) * (n_b_ax);
    let n_b_tw: f32 = n_b_w.trunc();
    let n_b_fw: f32 = if (n_b_w) < (n_b_tw) { (n_b_tw) - (1.) } else { n_b_tw };
    let n_b_h: f32 = (n_b_w) - (n_b_fw);
    let n_c_vx: f32 = ((n_ix) + (0.)) * (0.1031);
    let n_c_tx: f32 = n_c_vx.trunc();
    let n_c_fx: f32 = if (n_c_vx) < (n_c_tx) { (n_c_tx) - (1.) } else { n_c_tx };
    let n_c_qx: f32 = (n_c_vx) - (n_c_fx);
    let n_c_vy: f32 = ((n_iy) + (1.)) * (0.1030);
    let n_c_ty: f32 = n_c_vy.trunc();
    let n_c_fy: f32 = if (n_c_vy) < (n_c_ty) { (n_c_ty) - (1.) } else { n_c_ty };
    let n_c_qy: f32 = (n_c_vy) - (n_c_fy);
    let n_c_dq: f32 = ((n_c_qx) * ((n_c_qy) + (33.33))) + ((n_c_qy) * ((n_c_qx) + (33.33)));
    let n_c_ax: f32 = (n_c_qx) + (n_c_dq);
    let n_c_ay: f32 = (n_c_qy) + (n_c_dq);
    let n_c_w: f32 = ((n_c_ax) + (n_c_ay)) * (n_c_ax);
    let n_c_tw: f32 = n_c_w.trunc();
    let n_c_fw: f32 = if (n_c_w) < (n_c_tw) { (n_c_tw) - (1.) } else { n_c_tw };
    let n_c_h: f32 = (n_c_w) - (n_c_fw);
    let n_d_vx: f32 = ((n_ix) + (1.)) * (0.1031);
    let n_d_tx: f32 = n_d_vx.trunc();
    let n_d_fx: f32 = if (n_d_vx) < (n_d_tx) { (n_d_tx) - (1.) } else { n_d_tx };
    let n_d_qx: f32 = (n_d_vx) - (n_d_fx);
    let n_d_vy: f32 = ((n_iy) + (1.)) * (0.1030);
    let n_d_ty: f32 = n_d_vy.trunc();
    let n_d_fy: f32 = if (n_d_vy) < (n_d_ty) { (n_d_ty) - (1.) } else { n_d_ty };
    let n_d_qy: f32 = (n_d_vy) - (n_d_fy);
    let n_d_dq: f32 = ((n_d_qx) * ((n_d_qy) + (33.33))) + ((n_d_qy) * ((n_d_qx) + (33.33)));
    let n_d_ax: f32 = (n_d_qx) + (n_d_dq);
    let n_d_ay: f32 = (n_d_qy) + (n_d_dq);
    let n_d_w: f32 = ((n_d_ax) + (n_d_ay)) * (n_d_ax);
    let n_d_tw: f32 = n_d_w.trunc();
    let n_d_fw: f32 = if (n_d_w) < (n_d_tw) { (n_d_tw) - (1.) } else { n_d_tw };
    let n_d_h: f32 = (n_d_w) - (n_d_fw);
    let n_m1: f32 = ((n_a_h) * ((1.) - (n_ux))) + ((n_b_h) * (n_ux));
    let n_m2: f32 = ((n_c_h) * ((1.) - (n_ux))) + ((n_d_h) * (n_ux));
    let grain: f32 = ((n_m1) * ((1.) - (n_uy))) + ((n_m2) * (n_uy));
    let groove: f32 = ((((0.04) + ((0.14) * ((1.) - (amount)))) * (wave)) * ((0.5) + ((0.5) * (grain)))) * ((1.) - (a));
    ((((body) + (ridge)) + (groove)) * (ends)) + (((start_heap) + (end_heap)) * ((1.) - ((a) * (a))))
}
