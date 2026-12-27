// Divides planes by the marks of the brush: instead of large planes cut from widely averaged forms by lightness, this
// draws overlapping marks of the brush (small planes, each with its own edge).
// The threshold at the border of a wash is therefore shifted a little for each mark. Where the
// intended lightness is near the threshold (beside the border of a form, in a gentle change of light) each mark is
// painted or left, which gives overlapping small planes with edges; far from the threshold (clearly light or dark)
// nothing changes. The marks are rounded irregular shapes, cut by a threshold from smooth noise stretched along the
// brush (polygons from a grid looked like stained glass with straight edges).

import package::color::value_noise;

// The size and the shape of the marks, from the painter
public struct CvDabHand {
    // The size of a mark across the brush (px of a picture 1200 px high), and how much longer it is along the brush
    // (a factor)
    size: f32,
    stretch: f32,
    // The range by which the threshold shifts (lightness; ± half of it)
    amp: f32,
    // How strongly the border bends (a multiple of the size of a mark)
    warp: f32,
};

// The value of the mark (0 to 1) at the pixel [p] (px, with the factor [scale] to a picture 1200 px high). [angle] is
// the direction of the brush (radians, 0 is horizontal), [seed] gives each wash other marks
public fn cv_dab(p: vec2<f32>, scale: f32, angle: f32, seed: f32, hand: CvDabHand) -> f32 {
    let c = cos(angle);
    let s = sin(angle);
    let unit = hand.size * scale;
    let bend = (vec2(value_noise(p / (unit * 1.7) + seed * 1.3 + 501.0), value_noise(p / (unit * 1.7) + seed * 1.7 + 523.0)) - 0.5)
        * hand.warp * unit;
    let r = p + bend;
    let q = vec2(c * r.x + s * r.y, -s * r.x + c * r.y) / vec2(unit * hand.stretch, unit);
    // (Two scales: with one, round spots of the same size stand in a row)
    let n = 0.7 * value_noise(q + seed * 0.37 + 17.0) + 0.3 * value_noise(q * 2.3 + seed * 0.53 + 29.0);
    return clamp(0.5 + (n - 0.5) * 1.6, 0.0, 1.0);
}

// The shift of the threshold (lightness): turns the value of the mark into ±amp/2
public fn cv_dab_shift(p: vec2<f32>, scale: f32, angle: f32, seed: f32, hand: CvDabHand) -> f32 {
    return hand.amp * (cv_dab(p, scale, angle, seed, hand) - 0.5);
}

// The cover (0 to 1) of small planes of colour that are added on top: only the
// upper [share] of the mark value [m] (`cv_dab`) becomes a plane (between the planes the layer below or the white
// paper remains). With a larger [share] in dark parts, the planes overlap and darken. [edge] is the width of the edge
// of a plane (in mark values; the smaller, the sharper)
public fn cv_dab_cover(m: f32, share: f32, edge: f32) -> f32 {
    let at = 1.0 - share;
    return smoothstep(at - edge, at + edge, m);
}
