import package::color::{oklab, luma};
import package::pigment_mix::{Pigment, pg_body, pg_km};
import package::pigment_table::{PG_LEAD_WHITE};

// Paints and palettes (shared by all styles): choose a colour from the paints that the painter laid out, thin it with
// white or a dark colour to match the lightness, and lay it on the colour below (it mixes with that colour while
// wet). The paints of each painter and the habits of mixing are values of the painter

// The paint of the pigments [a] and [b] mixed with the share [t] of [b] (adds absorption and scattering by the
// shares)
public fn pg_blend(a: Pigment, b: Pigment, t: f32) -> Pigment {
    return Pigment(mix(a.k, b.k, t), mix(a.s, b.s, t), mix(a.grain, b.grain, t));
}

// The colour of a layer of paint of thickness [x] on the colour (reflectance) [under] (the layer formula of
// Kubelka–Munk; the less the paint scatters, and the thinner it is, the more shows through)
public fn pg_film(p: Pigment, x: f32, under: vec3<f32>) -> vec3<f32> {
    let s = max(p.s, vec3(1e-4));
    let a = 1.0 + p.k / s;
    let b = sqrt(max(a * a - 1.0, vec3(1e-8)));
    // (tanh is 1 to the last bit above 20; some implementations overflow for large values)
    let coth = 1.0 / tanh(clamp(b * s * x, vec3(1e-4), vec3(20.0)));
    return (1.0 - under * (a - b * coth)) / (a - under + b * coth);
}

// The direction of the hue of the pigment [p] tinted with lead white (15%) (ab of Oklab with length 1; the hue it has
// on a palette)
public fn pg_tint_hue(p: Pigment) -> vec2<f32> {
    return normalize(oklab(pg_body(pg_blend(PG_LEAD_WHITE, p, 0.15))).yz);
}

// The hue directions of the paints nearest and second nearest to the hue direction [h] (ab of Oklab with length 1),
// in xy and zw. [hues] are the hue directions of the paints of the palette
public fn pg_nearest2(h: vec2<f32>, hues: array<vec2<f32>, 6>) -> vec4<f32> {
    var best = hues[0];
    var best_d = -2.0;
    var second = hues[1];
    var second_d = -2.0;
    for (var k = 0; k < 6; k++) {
        let d = dot(hues[k], h);
        if d > best_d {
            second = best;
            second_d = best_d;
            best = hues[k];
            best_d = d;
        } else if d > second_d {
            second = hues[k];
            second_d = d;
        }
    }
    return vec4(best, second);
}

// Thins the paint [pigment] (linear rgb) with the white [white] or the dark colour [dark] until its lightness (linear
// luminance) is [y]. At most the share [most].x of white and [most].y of the dark colour (keeps the colour pure)
public fn pg_thin(pigment: vec3<f32>, y: f32, white: vec3<f32>, dark: vec3<f32>, most: vec2<f32>) -> vec3<f32> {
    let y_p = luma(pigment);
    if y_p < y {
        return mix(pigment, white, clamp((y - y_p) / max(luma(white) - y_p, 1e-4), 0.0, most.x));
    }
    return mix(pigment, dark, clamp((y_p - y) / max(y_p - luma(dark), 1e-4), 0.0, most.y));
}

// Lays paint of the colour [color] on the colour [under] with the cover [cover]. [wet] is the share by which it mixes
// with the colour below while wet (0 on a dry one), [k] a factor of the difference from the colour below (1 leaves
// it)
public fn pg_lay(under: vec3<f32>, color: vec3<f32>, cover: f32, wet: f32, k: f32) -> vec3<f32> {
    return mix(under, under + k * (pg_km(color, under, wet) - under), cover);
}

// A palette: the pigments that the painter laid out (the first [n])
public struct Palette {
    p: array<Pigment, 10>,
    n: u32,
}

// The hue angle of the pigment [p] (Oklab, tinted with lead white)
public fn pg_hue_angle(p: Pigment) -> f32 {
    let d = pg_tint_hue(p);
    return atan2(d.y, d.x);
}

// The numbers of the two pigments of the palette on either side of the hue angle [h] (x: the lower side, y: the
// upper) and the share of the upper one (z): the share at which dots side by side mix in the eye to a hue near [h]
public fn pg_bracket(pal: Palette, h: f32) -> vec3<f32> {
    var lo = 0u;
    var hi = 0u;
    var d_lo = 10.0;
    var d_hi = 10.0;
    for (var k = 0u; k < pal.n; k++) {
        let a = pg_hue_angle(pal.p[k]);
        let up = fract((a - h) / 6.2831853) * 6.2831853;
        let down = fract((h - a) / 6.2831853) * 6.2831853;
        if down < d_lo {
            d_lo = down;
            lo = k;
        }
        if up < d_hi {
            d_hi = up;
            hi = k;
        }
    }
    return vec3(f32(lo), f32(hi), d_lo / max(d_lo + d_hi, 1e-4));
}

// The number of the pigment of the palette nearest to the hue angle [h]
public fn pg_nearest(pal: Palette, h: f32) -> u32 {
    let b = pg_bracket(pal, h);
    return u32(select(b.x, b.y, b.z > 0.5));
}

// The thickness at which a layer of the pigment [pig] on [under] has the lightness (linear luminance) [y] (up to
// [most]; it cannot be lighter than what is below). Finds the density of a wash, a glaze or a printed layer from the
// intended lightness ([pg_toward] finds a share of mixing, this a thickness)
public fn pg_wash_over(pig: Pigment, y: f32, under: vec3<f32>, most: f32) -> f32 {
    var lo = 0.0;
    var hi = most;
    for (var k = 0; k < 12; k++) {
        let x = 0.5 * (lo + hi);
        if luma(pg_film(pig, x, under)) > y {
            lo = x;
        } else {
            hi = x;
        }
    }
    return 0.5 * (lo + hi);
}

// Settling grains (granulation of watercolour): in a layer of thickness [x], a pigment of heavy grains (`grain`;
// ultramarine, earths) is thick in the hollows of the paper (where [tooth] is near 0) and thin on its heights, more
// visibly in a denser layer. [amount] is the strength of the painter, [wet] how wet the paper is (stronger when
// wetter). A staining pigment does not granulate
public fn pg_settle(pig: Pigment, x: f32, amount: f32, wet: f32, tooth: f32) -> f32 {
    return x * max(1.0 + amount * pig.grain * wet * smoothstep(0.6, 3.0, x) * (1.0 - 2.0 * tooth), 0.1);
}

// The colour of the pigment [p] mixed with the pigment [q] so that the lightness (linear luminance) comes near [y]
// (at most the share [most] of [q]). Lighter with white, darker with a deep pigment (such as ultramarine and madder)
public fn pg_toward(p: Pigment, q: Pigment, y: f32, most: f32) -> vec3<f32> {
    let up = luma(pg_body(q)) > luma(pg_body(p));
    var lo = 0.0;
    var hi = most;
    for (var k = 0; k < 10; k++) {
        let t = 0.5 * (lo + hi);
        if (luma(pg_body(pg_blend(p, q, t))) < y) == up {
            lo = t;
        } else {
            hi = t;
        }
    }
    return pg_body(pg_blend(p, q, 0.5 * (lo + hi)));
}
