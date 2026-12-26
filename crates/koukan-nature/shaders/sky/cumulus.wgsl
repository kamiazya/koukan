// Cumulus clouds (WESL module `koukan_sky::cumulus`).
import package::noise::{dome_hash, dome_noise};

// Fair-weather clouds of the day, with flat bases and billowing tops. Cells on the ground hold at
// most one cloud each (whether it is there, its size and its offset come from random numbers of the
// cell). A cloud is a group of CU_PUFF_N round puffs cut at the height of the base (Espy's formula;
// see sky::clouds::convection). The view ray visits the cells from near to far (Amanatides & Woo)
// and shades the puff surfaces it meets. A base seen from below gets no direct sun and is gray; a
// rounded surface is lit according to its direction. CU_CELL: size of a cell (km). CU_HAZE:
// distance over which clouds fade into the haze (km).
public const CU_CELL: f32 = 4.0;
public const CU_HAZE: f32 = 40.0;
// Brightness of a cloud base, relative to a sunlit top (0.35). The base is lit by the sky and by
// light reflected from the ground; in photographs it is about 0.4 to 0.6 of the top.
public const CU_BASE_LIGHT: f32 = 0.35;
// Height over which the base of a cloud is blurred (km).
public const CU_BASE_SOFT: f32 = 0.03;
// For a sky reflected in water: the fraction of the cumulus amount to add to the threshold of the
// low cloud pattern.
public const CU_MIRROR: f32 = 0.8;

// Meets a ray from the eye in the direction [d] with one puff: center [c], radius [r], vertical
// scale [tall], cut at the base height [base]. Returns the distance in x (negative for a miss), the
// light in y and the density in z. For a base seen from below, y is [base_light]; for a rounded
// surface it is negative, and the caller works out the light. The edge is blurred by how close the
// ray passes to the center, and noise in the direction of the closest approach varies the radius to
// give a cauliflower-like edge ([ragged]).
public fn cu_puff(d: vec3<f32>, c: vec3<f32>, r: f32, tall: f32, base: f32, sun: vec3<f32>, seed: f32, ragged: f32, edge: f32, base_light: f32) -> vec3<f32> {
    let squash = vec3(1.0, 1.0 / tall, 1.0);
    let ds = d * squash;
    let cs = c * squash;
    let a = dot(ds, ds);
    let b = dot(ds, cs);
    let near2 = dot(cs, cs) - b * b / a;
    // Skip only rays outside the largest radius that the bumps can give (lump is within ±0.5). A
    // tighter limit would cut the blurred edge off in a visible line along the outline of the puff.
    let widest = r * (1.0 + 0.5 * ragged);
    if near2 > widest * widest {
        return vec3(-1.0, 0.0, 0.0);
    }
    let toward = (ds * (b / a) - cs) / r;
    let offset = vec2(seed * 7.3, seed * 3.1);
    // The bumps use a single octave to limit the cost.
    let lump = dome_noise(toward.xy * 3.2 + offset) - 0.5;
    let rr = r * (1.0 + ragged * lump);
    // Edge: if [edge] is 1 or less, blur by closeness to the center. If it is more than 1, the
    // density follows from the length of the ray inside the puff (the chord), and [edge] is the
    // density per length; thin edges are then translucent and the inside is dense.
    var soft = 1.0 - smoothstep(rr * rr * edge, rr * rr, near2);
    if edge > 1.0 {
        soft = 1.0 - exp(-edge * 2.0 * sqrt(max(rr * rr - near2, 0.0)) / r);
    }
    let half = sqrt(max(b * b - a * (dot(cs, cs) - rr * rr * 0.999), 0.0)) / a;
    let t_in = b / a - half;
    let t_out = b / a + half;
    // The base plane: where the ray passes the height of the base.
    let t_base = base / max(d.y, 1e-4);
    if soft <= 0.0 || t_out < t_base {
        return vec3(-1.0, 0.0, 0.0);
    }
    // The caller lights a rounded surface later, from the smoothly blended direction of all the
    // puffs (y is negative).
    if t_in >= t_base {
        // The base thickens over some tens of meters, because the condensation level varies a
        // little from place to place. Rays that graze just above it are thin. With a sharp base,
        // the sky would show as a one-pixel line between the base of a near cloud and a farther
        // cloud.
        let rise = d.y * t_in - base;
        return vec3(t_in, -1.0 - select(0.3, 0.08, edge > 1.0) * lump, soft * smoothstep(0.0, CU_BASE_SOFT, rise));
    }
    // Where the chord sets the density, use the length left above the base (rays just above the
    // base are thin).
    if edge > 1.0 {
        soft = 1.0 - exp(-edge * max(t_out - t_base, 0.0) / r);
    }
    // The ray meets the base plane (a base seen from below). Blur the edge by the distance from the
    // center of the base. The base is evenly gray; a brighter rim would show as many lines where
    // puffs overlap.
    let q = (d * t_base - c) * squash;
    let out = dot(q, q) / (rr * rr);
    return vec3(t_base, base_light, min(soft, 1.0 - smoothstep(min(edge, 0.9) * min(edge, 0.9), 1.0, out)));
}

// Where the edge of a puff starts to blur (squared distance from the center ÷ squared radius). With
// a smaller value, light scattered forward in the wide blur would make a thick white rim.
public const CU_EDGE: f32 = 0.8;
// Fraction of the forward-scattered light left on edges away from the sun (light from the sky and
// through other puffs).
public const CU_RIM_SHADED: f32 = 0.15;

// Number of puffs in a cloud (one body and the heads).
public const CU_PUFF_N: i32 = 7;

// One cloud: center [at] (km on the ground), radius [r] (km), vertical scale [tall] and whether it
// is there. Sizes vary from cell to cell, with many small clouds and few large ones (the size
// distribution is close to a power law with an exponent of about −1.7; Neggers et al. 2003). The
// puffs spread out downwind, and higher puffs are shifted farther downwind, because the wind is
// stronger aloft and tilts the cloud.
public struct CuCloud {
    at: vec2<f32>,
    r: f32,
    tall: f32,
    there: bool,
};

// Cumulus amount at which nearly every cell has a cloud. A sky with more is covered by larger
// clouds rather than by more of them (convective skies with more cloud have larger clouds; Neggers
// et al. 2003).
public const CU_FULL: f32 = 0.3;

public fn cu_cloud(cell: vec2<f32>, present: f32, depth: f32, stretch: f32, shear: f32, amount: f32) -> CuCloud {
    let h = vec3(dome_hash(cell), dome_hash(cell + vec2(17.0, 31.0)), dome_hash(cell + vec2(43.0, 7.0)));
    // The radius is proportional to (1 − a uniform random number)^−0.6, up to what fits in the
    // cell, so small clouds are the most common. Once the cells are full, it grows with the square
    // root of the amount, as the covered area is proportional to the amount. To fit in the cell,
    // count the farthest offset of a head from the body (1.2 × stretch downwind and 0.75 across),
    // the largest head with its bumps (0.8 × 1.33 ≈ 1.1), and the tilt of the upper puffs (at most
    // 1 × shear). A cloud that reached into a neighboring cell the ray does not visit would be cut
    // off in a straight vertical line at the border.
    let reach = length(vec2(1.2 * stretch, 0.75)) + 1.1 + shear;
    let grow = sqrt(max(amount / CU_FULL, 1.0));
    let r = min(CU_CELL * 0.09 * grow * pow(max(1.0 - h.y, 0.02), -0.6), CU_CELL * 0.49 / reach);
    let room = max(CU_CELL * 0.5 - r * reach, 0.0);
    let at = (cell + 0.5) * CU_CELL + (h.zy - 0.5) * 2.0 * room;
    // Small clouds are low and flat (humilis); large ones grow up to the full depth (mediocris).
    let grown = min(depth, r * mix(1.0, 1.8, h.z));
    return CuCloud(at, r, grown / r * 0.55, h.x < present);
}

// The stronger the wind (m/s), the more clouds stretch and tilt downwind (above about 10 m/s they
// line up along the wind).
public fn cu_stretch(wind: f32) -> f32 {
    return 1.0 + min(wind * 0.06, 0.8);
}
public fn cu_shear(wind: f32) -> f32 {
    return min(wind * 0.05, 0.6);
}

// The cumulus cloud of the cell [cell]. The sky (`cumulus_trace`) and the shadows on the ground can
// read the same clouds. Clouds cluster: a large pattern, longer in the downwind direction [along],
// varies how likely a cell is to have a cloud (clouds rising from a few places gather and merge,
// and form rows in strong wind).
public fn cu_cell_cloud(cell: vec2<f32>, along: vec2<f32>, cu: Cumulus) -> CuCloud {
    let across = vec2(-along.y, along.x);
    let wind_cell = vec2(dot(cell, along) / (1.0 + 2.0 * cu_shear(cu.wind)), dot(cell, across));
    let flock = dome_noise(wind_cell * 0.45 + vec2(3.7, 1.9));
    let present = clamp(cu.amount / 0.2 * mix(0.0, 2.2, flock * flock), 0.0, 1.0);
    return cu_cloud(cell, present, cu.depth, cu_stretch(cu.wind), cu_shear(cu.wind), cu.amount);
}

// Center (km) and radius (w) of the puff [j] of the cloud [c] in the cell [cell]. Puff 0 is the
// body.
public fn cu_puff_at(c: CuCloud, j: i32, cell: vec2<f32>, along: vec2<f32>, stretch: f32, shear: f32, base: f32) -> vec4<f32> {
    if j == 0 {
        return vec4(c.at.x, base + 0.2 * c.r * c.tall, c.at.y, c.r * 0.9);
    }
    let k = vec3(
        dome_hash(cell + vec2(f32(j) * 5.3, 2.1)),
        dome_hash(cell + vec2(1.7, f32(j) * 7.9)),
        dome_hash(cell + vec2(f32(j) * 3.1, f32(j) * 11.3)),
    );
    // Heads piled irregularly around the body (longer downwind, higher in the middle).
    let across = vec2(-along.y, along.x);
    // The puffs scatter widely, like several clouds joined together rather than a single round
    // hill.
    let spot = ((k.x - 0.5) * 2.4 * stretch * along + (k.y - 0.5) * 1.5 * across) * c.r;
    let rise = (0.15 + 0.85 * k.z * k.z) * (1.0 - 0.35 * length(spot) / (c.r * stretch));
    let lean = along * rise * c.r * c.tall * shear;
    return vec4(c.at.x + spot.x + lean.x, base + rise * c.r * c.tall, c.at.y + spot.y + lean.y, c.r * mix(0.3, 0.8, k.y));
}

// What one pixel sees of cumulus: density, light, haze from distance, fraction of the cloud lying
// above the visible point (1 at the base, 0 at the top, from the height in the cloud), and distance
// to the visible point (km). `cu_shade` returns sums weighted by density; `cumulus_seen` divides
// them by the total at the end.
public struct CuShade {
    alpha: f32,
    light: f32,
    haze: f32,
    over: f32,
    far: f32,
};

// Shades one cloud [cloud] (the puffs of the cell [cell]) in the view direction [dir], and returns
// what it adds on top of the density already in front of it, [alpha_in].
public fn cu_shade(dir: vec3<f32>, cloud: CuCloud, cell: vec2<f32>, along: vec2<f32>, stretch: f32, shear: f32, base: f32, sun: vec3<f32>,
            ragged: f32, drift: vec2<f32>, alpha_in: f32) -> CuShade {
    var alpha = alpha_in;
    var light = 0.0;
    var haze = 0.0;
    var over = 0.0;
    var far = 0.0;
        // Layer the puffs from near to far. Shading only the nearest puff would make the brightness
        // jump where puffs meet.
        var hits: array<vec3<f32>, CU_PUFF_N>;
        var n = 0;
        // Height of the top of the cloud (the upper edge of the highest puff, with the vertical
        // scale applied).
        var top = base + 0.1;
        for (var j = 0; j < CU_PUFF_N; j++) {
            let o = cu_puff_at(cloud, j, cell, along, stretch, shear, base);
            top = max(top, o.y + o.w * cloud.tall);
            let one = cu_puff(dir, o.xyz - vec3(drift.x, 0.0, drift.y), o.w, cloud.tall, base, sun, f32(j) + cell.x * 0.37, ragged, CU_EDGE, CU_BASE_LIGHT);
            if one.x > 0.0 {
                var i = n;
                while i > 0 && hits[i - 1].x > one.x {
                    hits[i] = hits[i - 1];
                    i--;
                }
                hits[i] = one;
                n++;
            }
        }
        // Direction of the rounded surface: that of a shape in which the puffs blend smoothly
        // (nearer puffs weigh more). A direction that jumps where puffs meet would show as steps.
        var side_light = 0.5;
        if n > 0 {
            // Take the direction at the mean depth, weighted by visible density. At the point on
            // the nearest puff alone, the puffs seen through its translucent edge would be shaded
            // with the direction of that edge, and the brightness would jump along its outline.
            var seen_t = 0.0;
            var seen_w = 0.0;
            var cover = alpha;
            for (var j = 0; j < n; j++) {
                let a = hits[j].z * (1.0 - cover);
                seen_t += a * hits[j].x;
                seen_w += a;
                cover += a;
            }
            let at_p = dir * (seen_t / max(seen_w, 1e-5));
            var normal = vec3(0.0);
            for (var j = 0; j < CU_PUFF_N; j++) {
                let o = cu_puff_at(cloud, j, cell, along, stretch, shear, base);
                let q = (at_p - (o.xyz - vec3(drift.x, 0.0, drift.y))) * vec3(1.0, 1.0 / cloud.tall, 1.0) / o.w;
                normal += exp(-6.0 * (length(q) - 1.0)) * normalize(q * vec3(1.0, 1.0 / cloud.tall, 1.0));
            }
            // Lower parts are shaded by the puffs above (sides near the base are dark and blend
            // into the gray of the base).
            let rise = smoothstep(0.0, 1.0, (at_p.y - base) / max(cloud.r * cloud.tall, 0.1));
            side_light = (0.5 + 0.5 * dot(normalize(normal), sun)) * mix(0.55, 1.0, rise);
        }
        for (var j = 0; j < n; j++) {
            let a = hits[j].z * (1.0 - alpha);
            light += a * select(hits[j].y, clamp(side_light - 1.0 - hits[j].y, 0.0, 1.0), hits[j].y < 0.0);
            haze += a * (1.0 - exp(-hits[j].x / CU_HAZE));
            over += a * (1.0 - clamp((dir.y * hits[j].x - base) / (top - base), 0.0, 1.0));
            far += a * hits[j].x;
            alpha += a;
        }
    return CuShade(alpha - alpha_in, light, haze, over, far);
}

// Parameters of a cumulus sky: amount (0 to 1), base height (km), depth (km), wind (m/s), and
// displacement by the wind (km, along x and z on the ground).
public struct Cumulus {
    amount: f32,
    base: f32,
    depth: f32,
    wind: f32,
    drift: vec2<f32>,
};

// Shades the cumulus in the direction [dir] from the eye (y is up, −z is into the distance),
// visiting up to [steps] cells on the ground from near to far. Returns density, light (0 in shade
// to 1 in the sun), 0, and haze from distance (0 to 1).
public fn cumulus_trace(dir: vec3<f32>, sun: vec3<f32>, cu: Cumulus, steps: i32) -> vec4<f32> {
    let s = cumulus_seen(dir, sun, cu, steps);
    return vec4(s.alpha, s.light, 0.0, s.haze);
}

// The full result behind `cumulus_trace`: density (0 to 1), and the light, haze, fraction of cloud
// above and distance (km) as means weighted by the density of the clouds seen.
public fn cumulus_seen(dir: vec3<f32>, sun: vec3<f32>, cu: Cumulus, steps: i32) -> CuShade {
    let amount = cu.amount;
    let base = cu.base;
    let depth = cu.depth;
    let wind = cu.wind;
    let up = max(dir.y, 0.02);
    // Wind direction (that of the displacement).
    let drift = cu.drift;
    let along = normalize(drift + vec2(1e-3, 0.0));
    // The stronger the wind, the more clouds stretch, tilt and fray at the edges.
    let stretch = cu_stretch(wind);
    let shear = cu_shear(wind);
    let ragged = 0.3 + min(wind * 0.03, 0.35);
    // From where the ray passes the height of the base to where it passes the height of the tops.
    let step_dir = normalize(dir.xz + vec2(1e-5, 0.0));
    let p = dir.xz * (base / up) + drift - step_dir * CU_CELL;
    var cell = floor(p / CU_CELL);
    let sgn = sign(step_dir) + select(vec2(0.0), vec2(1.0), step_dir == vec2(0.0));
    let inv = abs(1.0 / (step_dir + vec2(1e-6)));
    var side = ((cell + max(sgn, vec2(0.0))) * CU_CELL - p) / (step_dir + vec2(1e-6));
    let reach = (depth * 1.6) / up * length(dir.xz) + 2.0 * CU_CELL;
    var alpha = 0.0;
    var light = 0.0;
    var haze = 0.0;
    var over = 0.0;
    var far = 0.0;
    for (var k = 0; k < steps; k++) {
        if alpha > 0.97 || min(side.x, side.y) > reach + CU_CELL {
            break;
        }
        let cloud = cu_cell_cloud(cell, along, cu);
        if cloud.there {
            let shade = cu_shade(dir, cloud, cell, along, stretch, shear, base, sun, ragged, drift, alpha);
            light += shade.light;
            haze += shade.haze;
            over += shade.over;
            far += shade.far;
            alpha += shade.alpha;
        }
        // On to the next cell.
        let take_x = side.x < side.y;
        cell += select(vec2(0.0, sgn.y), vec2(sgn.x, 0.0), take_x);
        side += select(vec2(0.0, inv.y * CU_CELL), vec2(inv.x * CU_CELL, 0.0), take_x);
    }
    let seen = max(alpha, 1e-4);
    // Distant clouds that the steps do not reach look like a continuous band above the horizon.
    let band = min(amount * 1.4, 0.8) * smoothstep(18.0, 45.0, base / up) * (1.0 - alpha);
    let weight = max(seen + band, 1e-4);
    // The band mixes the sides and bases of distant clouds: take half of the cloud as lying above,
    // and the distance at the height of the base.
    return CuShade(alpha + band, (light + band * 0.6) / weight, (haze + band) / weight, (over + band * 0.5) / weight, (far + band * base / up) / weight);
}
