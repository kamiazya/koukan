// A hand copy of koukan-art shaders/color.wgsl (the original koukan-art sources, commit
// 7f08981e83693d7d9cef3687ff104f9676429bce), for the comparison on the GPU (tests/gpu.rs) and for
// naga (check.sh); src/color.wesl replaces it. The function bodies are verbatim. Changed: the
// comment below is translated from Japanese into English, and the WESL visibility keyword
// `public` before each `fn` is removed, so that the file is a plain WGSL module.
//
// The colour and noise parts used by the imitations of painting styles (a WESL module
// package::paint_color, taken out of ukiyoe.wgsl). Colours are in OKLab (a colour space in which
// lightness L and the hue a, b are handled separately; Björn Ottosson 2020). Do not use the
// declarations of other files (build.rs).

fn oklab(c: vec3<f32>) -> vec3<f32> {
    let lms = vec3(
        dot(c, vec3(0.4122214708, 0.5363325363, 0.0514459929)),
        dot(c, vec3(0.2119034982, 0.6806995451, 0.1073969566)),
        dot(c, vec3(0.0883024619, 0.2817188376, 0.6299787005)),
    );
    let r = pow(max(lms, vec3(0.0)), vec3(1.0 / 3.0));
    return vec3(
        dot(r, vec3(0.2104542553, 0.7936177850, -0.0040720468)),
        dot(r, vec3(1.9779984951, -2.4285922050, 0.4505937099)),
        dot(r, vec3(0.0259040371, 0.7827717662, -0.8086757660)),
    );
}

fn from_oklab(lab: vec3<f32>) -> vec3<f32> {
    let r = vec3(
        lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z,
        lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z,
        lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z,
    );
    let lms = r * r * r;
    return max(vec3(
        dot(lms, vec3(4.0767416621, -3.3077115913, 0.2309699292)),
        dot(lms, vec3(-1.2684380046, 2.6097574011, -0.3413193965)),
        dot(lms, vec3(-0.0041960863, -0.7034186147, 1.7076147010)),
    ), vec3(0.0));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2(1.0, 0.0));
    let c = hash21(i + vec2(0.0, 1.0));
    let d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
