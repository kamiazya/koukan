// The moon's disc, with maria and phases (WESL module `koukan_sky::moon_disc`).
import package::stars::{STAR_TAU};

// Positions and sizes of the lunar maria, the dark areas (coordinates on the disc: right is the
// western limb in the sky and up is north, as seen from the northern hemisphere), and how dark they
// are.
public const MOON_MARIA: array<vec3<f32>, 11> = array<vec3<f32>, 11>(
    vec3(-0.3, 0.42, 0.3), // Mare Imbrium
    vec3(0.17, 0.4, 0.2), // Mare Serenitatis
    vec3(0.3, 0.1, 0.26), // Mare Tranquillitatis
    vec3(0.68, 0.3, 0.13), // Mare Crisium
    vec3(0.56, -0.18, 0.17), // Mare Fecunditatis
    vec3(0.33, -0.3, 0.11), // Mare Nectaris
    vec3(-0.6, 0.1, 0.3), // Oceanus Procellarum
    vec3(-0.55, -0.25, 0.25), // southern Oceanus Procellarum
    vec3(-0.22, -0.35, 0.2), // Mare Nubium
    vec3(-0.05, 0.12, 0.17), // Sinus Medii
    vec3(0.0, 0.7, 0.14), // Mare Frigoris
);
public const MOON_MARE_DARK: f32 = 0.55;

// Brightness factor at the position [p] on the disc (maria are dark, and the surroundings of the
// crater Tycho a little brighter).
public fn moon_albedo(p: vec2<f32>) -> f32 {
    // Maria are soft-edged areas that merge with their neighbors.
    var dark = 0.0;
    for (var k = 0; k < 11; k++) {
        let m = MOON_MARIA[k];
        let d = (p - m.xy) / m.z;
        dark += exp(-dot(d, d) * 0.9);
    }
    dark = 1.0 - exp(-1.6 * dark);
    let tycho = exp(-dot(p - vec2(-0.1, -0.74), p - vec2(-0.1, -0.74)) * 300.0);
    return (1.0 - MOON_MARE_DARK * dark) * (1.0 + 0.25 * tycho);
}

// The moon's disc in its phase. [dir] is the view direction, [moon] the direction of the moon (xyz)
// with its apparent radius (w, radians), [face] the color of the disc with its opacity (a), [age]
// the age of the moon as a fraction of the cycle (0 is new, 0.5 is full), and [pixel] the angle of
// one pixel (radians). Returns the color, multiplied by the opacity, and the opacity. The lit shape
// is that of `sky::moon_shape::lit`.
public fn moon_disc(dir: vec3<f32>, moon: vec4<f32>, face: vec4<f32>, age: f32, pixel: f32) -> vec4<f32> {
    if face.a <= 0.0 || moon.w <= 0.0 {
        return vec4(0.0);
    }
    let c = normalize(moon.xyz);
    let right = normalize(vec3(1.0, 0.0, 0.0) - c * c.x + vec3(0.0, 0.0, 1e-5));
    let up = cross(right, c);
    let p = vec2(dot(dir, right), dot(dir, up)) / moon.w;
    if dot(dir, c) <= 0.0 || dot(p, p) > 2.0 {
        return vec4(0.0);
    }
    let soft = max(pixel / moon.w, 0.02);
    let round = 1.0 - smoothstep(1.0 - soft, 1.0 + soft, length(p));
    let w = sqrt(max(1.0 - p.y * p.y, 0.0));
    let a = fract(age);
    let edge = w * cos(STAR_TAU * a);
    let lo = select(-w, edge, a <= 0.5);
    let hi = select(-edge, w, a <= 0.5);
    let lit = smoothstep(lo - soft, lo + soft, p.x) * (1.0 - smoothstep(hi - soft, hi + soft, p.x));
    let cover = face.a * round * lit;
    return vec4(face.rgb * (cover * moon_albedo(p)), cover);
}
