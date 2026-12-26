// Stars and the Milky Way, read from map textures (WESL module `koukan_sky::stars`).

// The stars are about 8,400 entries of the Yale Bright Star Catalogue (see sky::stars in the Rust
// library). The caller binds two textures: a grid in right ascension and declination with at most
// one star per cell (position in the cell in rg, brightness in b, color in a), and the brightness
// of the Milky Way. It also passes the rotation from world to equatorial coordinates, which depends
// on latitude and sidereal time. A star is drawn as a point of about one pixel.

// For a layer that stores sky visibility in its alpha channel: the range of alpha used (alpha = 1 −
// STAR_KEY × openness; see sky_open).
public const STAR_KEY: f32 = 0.02;
// The caller works out the limiting magnitude from the darkness of the sky, twilight, moonlight,
// and transmission through cloud and haze (`limit` in sky::stars). Here, the extinction by the air
// in each direction (magnitudes per air mass; equal to `EXTINCTION` in sky::stars) and the
// transmission between clouds (2.5 log10) are subtracted. STARS_OLD selects a cruder form that
// lowers the limiting magnitude by up to STAR_FADE instead.
public const STAR_EXTINCTION: f32 = 0.3;
public const STARS_OLD: bool = false;
// Brightness of a first-magnitude star (before exposure); factor that compresses magnitude
// differences into differences in displayed brightness (with true ratios, only the bright stars
// would stand out); and largest brightness relative to a first-magnitude star.
public const STAR_BRIGHT: f32 = 12.0;
public const STAR_SQUASH: f32 = 0.7;
public const STAR_MOST: f32 = 4.0;
// Range of magnitudes stored in the grid texture (`MAP_FAINT`, `MAP_BRIGHT` in sky::stars) and of
// the color index B−V (`MAP_BLUE`, `MAP_RED`).
public const STAR_MAP_FAINT: f32 = 6.5;
public const STAR_MAP_BRIGHT: f32 = -1.5;
public const STAR_MAP_BLUE: f32 = -0.4;
public const STAR_MAP_RED: f32 = 2.0;
// Greatest brightness of the Milky Way (before exposure), and the limiting magnitudes at which it
// begins to show and is fully visible (under a sky too bright for fifth-magnitude stars it is not
// visible).
public const MILKY_BRIGHT: f32 = 0.05;
public const MILKY_FROM: f32 = 5.0;
public const MILKY_ALL: f32 = 6.3;
public const STAR_TAU: f32 = 6.2831853;
public const STAR_PI: f32 = 3.14159265;

// The starry sky as passed by the caller: the three rows of the rotation from the view direction
// (world) to equatorial coordinates, with the limiting magnitude in r0.w and the brightness factor
// of the Milky Way in r1.w.
public struct StarSky {
    r0: vec4<f32>,
    r1: vec4<f32>,
    r2: vec4<f32>,
};

// Pseudo-random number, at least 0 and below 1, for the cell [p] (based on sin; its exact value
// depends on the GPU).
public fn star_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Position in the grid texture (pixels) of the direction [eq] in equatorial coordinates. Right
// ascension runs across and declination down, with the north pole at the top.
public fn star_grid(eq: vec3<f32>, size: vec2<f32>) -> vec2<f32> {
    let u = fract(atan2(eq.y, eq.x) / STAR_TAU + 1.0);
    let v = acos(clamp(eq.z, -1.0, 1.0)) / STAR_PI;
    return vec2(u, v) * size;
}

// Direction (equatorial coordinates) of the position [p] (pixels) in the grid texture.
public fn star_dir(p: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let ra = p.x / size.x * STAR_TAU;
    let polar = p.y / size.y * STAR_PI;
    return vec3(sin(polar) * cos(ra), sin(polar) * sin(ra), cos(polar));
}

// Visible color of a star from its color index B−V (blue-white, white, yellow, orange, red).
public fn star_tint(bv: f32) -> vec3<f32> {
    let t = clamp(bv, -0.4, 2.0);
    let blue = vec3(0.78, 0.86, 1.0);
    let white = vec3(1.0, 1.0, 1.0);
    let yellow = vec3(1.0, 0.94, 0.84);
    let red = vec3(1.0, 0.74, 0.52);
    if t < 0.3 {
        return mix(blue, white, smoothstep(-0.3, 0.3, t));
    }
    if t < 0.6 {
        return mix(white, yellow, smoothstep(0.3, 0.6, t));
    }
    return mix(yellow, red, smoothstep(0.6, 1.8, t));
}

// Colored starlight in the view direction [dir] (world, after star_lift). [time] is the clock for
// twinkling (seconds), [pixel] the angle of one pixel (radians), and [limit] the limiting magnitude
// in that direction (larger for a darker sky).
public fn star_light(map: texture_2d<f32>, sky: StarSky, dir: vec3<f32>, time: f32, pixel: f32, limit: f32) -> vec3<f32> {
    let eq = normalize(vec3(dot(sky.r0.xyz, dir), dot(sky.r1.xyz, dir), dot(sky.r2.xyz, dir)));
    let size = vec2<f32>(textureDimensions(map));
    let p = star_grid(eq, size);
    let cell = floor(p);
    // A star can lie anywhere in its cell, so also look at the nearest neighboring cells (2 × 2).
    let side = select(vec2(-1.0), vec2(1.0), p - cell > vec2(0.5));
    var light = vec3(0.0);
    // Stars twinkle more in the lower sky, where the light crosses more moving air.
    let low = 1.0 - smoothstep(0.0, 0.6, dir.y);
    for (var k = 0; k < 4; k++) {
        let c = cell + vec2(f32(k & 1), f32(k >> 1u)) * side;
        let at = vec2<i32>(i32(c.x + size.x) % i32(size.x), clamp(i32(c.y), 0, i32(size.y) - 1));
        let s = textureLoad(map, at, 0);
        if s.b <= 0.0 {
            continue;
        }
        let star = star_dir(c + s.rg, size);
        let d = length(eq - star);
        let mag = STAR_MAP_FAINT - s.b * (STAR_MAP_FAINT - STAR_MAP_BRIGHT);
        let seen = smoothstep(limit + 0.3, limit - 0.6, mag);
        let flux = min(pow(10.0, -0.4 * STAR_SQUASH * (mag - 1.0)), STAR_MOST);
        let h = star_hash(c);
        let twinkle = 1.0 + (0.12 + 0.4 * low) * sin(time * (2.0 + 3.0 * h) + h * 60.0);
        // Brighter stars are slightly larger, as if glowing. The size follows the angle of a pixel,
        // so it is about one pixel at any resolution.
        let spread = pixel * (0.7 + 0.25 * flux);
        // Faint stars show no color (the eye sees color only in bright stars).
        let bv = STAR_MAP_BLUE + s.a * (STAR_MAP_RED - STAR_MAP_BLUE);
        let tint = mix(vec3(1.0), star_tint(bv), clamp(flux * 0.6, 0.0, 1.0));
        light += tint * (STAR_BRIGHT * flux * seen * twinkle * exp(-d * d / (spread * spread)));
    }
    return light;
}

// Light of the Milky Way in the view direction [dir] (world, after star_lift). [limit] is the
// limiting magnitude in that direction.
public fn milky_light(map: texture_2d<f32>, smp: sampler, sky: StarSky, dir: vec3<f32>, limit: f32) -> vec3<f32> {
    let eq = normalize(vec3(dot(sky.r0.xyz, dir), dot(sky.r1.xyz, dir), dot(sky.r2.xyz, dir)));
    let uv = star_grid(eq, vec2(1.0));
    let m = textureSampleLevel(map, smp, uv, 0.0).r;
    return vec3(0.92, 0.95, 1.0) * (MILKY_BRIGHT * sky.r1.w * m * smoothstep(MILKY_FROM, MILKY_ALL, limit));
}

// With STARS_OLD: how far the limiting magnitude falls when the visibility is 0 (faint stars
// disappear first).
public const STAR_FADE: f32 = 4.0;

// Light of the stars and the Milky Way in the view direction [dir] (world, after star_lift). [seen]
// is the visibility of the stars (0 to 1).
public fn night_sky_light(
    map: texture_2d<f32>,
    milky: texture_2d<f32>,
    smp: sampler,
    sky: StarSky,
    dir: vec3<f32>,
    time: f32,
    pixel: f32,
    seen: f32,
) -> vec3<f32> {
    if sky.r0.w <= 0.0 || seen <= 0.0 {
        return vec3(0.0);
    }
    var limit = sky.r0.w - STAR_FADE * (1.0 - seen);
    if !STARS_OLD {
        limit = sky.r0.w + 2.5 * log2(max(seen, 1e-4)) * 0.30103 - star_dimmed(dir.y);
    }
    let light = star_light(map, sky, dir, time, pixel, limit) + milky_light(milky, smp, sky, dir, limit);
    return light * smoothstep(0.0, 0.15, seen);
}

// Openness given to sky even where no stars can be seen, so that sky can be told from objects in
// front of it, for example to hide the moon behind them. Translucent objects such as leaves let a
// part of this mark through (about 0.1), so the mark is large enough to tell overlapping leaves
// from sky.
public const SKY_MARK: f32 = 0.5;

// Magnitudes by which a star at the sine of elevation [y] is dimmed relative to the zenith (thicker
// air; the Kasten & Young air mass, as `dimmed` in sky::stars). Elevations below −0.5° are treated
// as −0.5°.
public fn star_dimmed(y: f32) -> f32 {
    let h = degrees(asin(clamp(y, -0.0087, 1.0)));
    let mass = 1.0 / (sin(radians(h)) + 0.50572 * pow(h + 6.07995, -1.6364));
    return STAR_EXTINCTION * (mass - 1.0);
}

// From the alpha [alpha] of a layer that uses STAR_KEY: the fraction of sky (0 is an object, 1 is
// sky) and the visibility of the stars.
public fn sky_open(alpha: f32) -> vec2<f32> {
    let open = clamp((1.0 - alpha) / STAR_KEY, 0.0, 1.0);
    return vec2(smoothstep(0.2, SKY_MARK - 0.05, open), max(open - SKY_MARK, 0.0) / (1.0 - SKY_MARK));
}

// Raises the view direction [dir0] (world) by multiplying its elevation by [lift] (up to 1.55 rad),
// so that the top of a narrow view shows high sky. Use the same lift for the sky color and the
// stars.
public fn star_lift(dir0: vec3<f32>, lift: f32) -> vec3<f32> {
    let flat = normalize(vec3(dir0.x, 0.0, dir0.z) + vec3(1e-5, 0.0, 0.0));
    let up = asin(clamp(dir0.y, -1.0, 1.0));
    let lifted = clamp(max(up, 0.0) * lift, 0.0, 1.55);
    return flat * cos(lifted) + vec3(0.0, sin(lifted), 0.0);
}
