// The light on the painting and the shading of raised paint (light and eye turn with the tilt of the painting
// in the hand). This part has no bindings.
//
// Directions are right, down and towards the viewer (down is positive). The tilt of the device [tilt] is right and up
// (−1 to 1).

// The light on the painting without a tilt (a window at the upper left, about 31° high)
public const PAINT_LIGHT_REST = vec3(-0.55, -0.65, 0.52);
// The angle by which the painting turns at a tilt of 1 (radians; sideways, back and forth; about 9° and 14°).
// The light and the eye follow the hand exactly when the caller scales its reading of the tilt to the same angles
public const PAINT_TILT_ANGLE = vec2(0.15, 0.25);
// The tangent of the apparent radius of the window (about 14°: a window 1.5 m wide seen from 3 m; a chosen room), by which
// a caller can widen the peak of a gloss
public const PAINT_WINDOW = 0.25;
// The share of directed light in the light on the painting (the rest is soft light from everywhere)
public const PAINT_KEY = 0.8;
// The largest slope of raised paint (paint keeps its shape by its yield stress and forms no cliffs)
public const PAINT_MAX_SLOPE = 0.35;

// Turns a direction [v] of the painting by the tilt [tilt] of the device: tilted to the right, light and eye move to
// the right of the painting (about the vertical axis); tilted forwards, up (about the horizontal axis)
public fn paint_tilted(v: vec3<f32>, tilt: vec2<f32>) -> vec3<f32> {
    let a = tilt * PAINT_TILT_ANGLE;
    let s = sin(a);
    let c = cos(a);
    let r = vec3(v.x * c.x + v.z * s.x, v.y, v.z * c.x - v.x * s.x);
    return vec3(r.x, r.y * c.y - r.z * s.y, r.z * c.y + r.y * s.y);
}

// The direction of the light on the painting at the tilt [tilt] (the light of the window at the upper left, turned by
// the angle of the tilt)
public fn paint_light_of(tilt: vec2<f32>) -> vec3<f32> {
    return paint_tilted(normalize(PAINT_LIGHT_REST), tilt);
}

// The direction from which the painting is seen at the tilt [tilt] (when the hand tilts the painting, the light of
// the room and the eye both move by the same angle)
public fn paint_view_of(tilt: vec2<f32>) -> vec3<f32> {
    return paint_tilted(vec3(0.0, 0.0, 1.0), tilt);
}

// The normal of raised paint: of the slope of the height [grad] (per pixel to the right and down), reduced to
// PAINT_MAX_SLOPE
public fn paint_normal(grad: vec2<f32>) -> vec3<f32> {
    let g = grad * min(1.0, PAINT_MAX_SLOPE / max(length(grad), 1e-6));
    return normalize(vec3(-g, 1.0));
}

// The brightness that the surface [n] receives from the light [l] (a factor, 1 on a flat surface): soft light from
// all around (1 − PAINT_KEY) and the main light (PAINT_KEY; Lambert in the direction [l]). Slopes towards the light
// are brighter than 1, slopes away from it darker
public fn paint_relief(n: vec3<f32>, l: vec3<f32>) -> f32 {
    return (1.0 - PAINT_KEY) + PAINT_KEY * max(dot(n, l), 0.0) / l.z;
}
