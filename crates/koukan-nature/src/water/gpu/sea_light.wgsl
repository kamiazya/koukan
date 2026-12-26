import package::caustic_waves::{CAUSTIC_TILE, CAUSTIC_WAVES};

// Light on the bottom of a sea or stream, drawn by adding up the triangles of a mesh over the rippled surface
// (for a mesh driven by a height grid, see floor_light.wgsl). The brightness is added to the alpha channel of a
// texture that tiles with the side waves.x. At each mesh corner the slopes of the 14 waves are evaluated exactly,
// sunlight is refracted by Snell's law down to the depth toward.w, and the offset of light refracted by flat
// water is subtracted. A point on the bottom is thus stored where its light would have entered flat water. The
// mesh extends a little beyond the tile: because the waves repeat, triangles that leave on one side are replaced
// by those entering from the opposite margin.

struct SeaLight {
    // Direction toward the sun (in air), and the depth onto which the mesh is projected (m)
    toward: vec4<f32>,
    // Side of the tile (m), factor on the ripple strength, wave clock (s × speed factor), and mesh corners per
    // side
    waves: vec4<f32>,
    // Limit for triangles whose landed area is close to 0, and mesh margin as a fraction of the tile
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> sea: SeaLight;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) source: vec2<f32>,
    @location(1) placed: vec2<f32>,
    @location(2) gain: f32,
};

const WATER_IOR: f32 = 1.333;
const GRAVITY: f32 = 9.81;

fn refract_in(d: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let eta = 1.0 / WATER_IOR;
    let cosi = clamp(-dot(n, d), 0.0, 1.0);
    let k = max(1.0 - eta * eta * (1.0 - cosi * cosi), 0.0);
    return eta * d + (eta * cosi - sqrt(k)) * n;
}

fn transmit(d: vec3<f32>, n: vec3<f32>) -> f32 {
    let incident = clamp(-dot(n, d), 0.0, 1.0);
    let bent = -dot(refract_in(d, n), n);
    let rs = pow((incident - WATER_IOR * bent) / max(incident + WATER_IOR * bent, 1e-6), 2.0);
    let rp = pow((bent - WATER_IOR * incident) / max(bent + WATER_IOR * incident, 1e-6), 2.0);
    return 1.0 - 0.5 * (rs + rp);
}

// Slope of the surface: the derivative of height = Σ strength × factor / wavenumber² × sin(phase)
fn sea_slope(q: vec2<f32>) -> vec2<f32> {
    let tile = sea.waves.x;
    var s = vec2(0.0);
    for (var w = 0; w < 14; w++) {
        let wave = CAUSTIC_WAVES[w];
        let k = wave.xy * (6.2831853 / tile);
        let k2 = dot(k, k);
        let omega = sqrt(GRAVITY * sqrt(k2));
        s += k * (wave.z * sea.waves.y / k2) * cos(dot(k, q) - omega * sea.waves.z + wave.w);
    }
    return s;
}

const CORNER = array<vec2<u32>, 6>(vec2(0u, 0u), vec2(1u, 0u), vec2(1u, 1u), vec2(0u, 0u), vec2(1u, 1u), vec2(0u, 1u));

@vertex
fn vs(@builtin(vertex_index) v: u32) -> Out {
    let n = u32(sea.waves.w);
    let cells = n - 1u;
    let cell = v / 6u;
    let at = vec2(cell % cells, cell / cells) + CORNER[v % 6u];
    let tile = sea.waves.x;
    let wide = tile * (1.0 + 2.0 * sea.misc.y);
    let source = vec2<f32>(at) / f32(cells) * wide - tile * sea.misc.y;
    let s = sea_slope(source);
    let face = normalize(vec3(-s.x, 1.0, -s.y));
    let down = -normalize(sea.toward.xyz);
    let inside = refract_in(down, face);
    let flat = refract_in(down, vec3(0.0, 1.0, 0.0));
    let depth = sea.toward.w;
    let placed = source + (inside.xz / max(-inside.y, 1e-4) - flat.xz / max(-flat.y, 1e-4)) * depth;
    var out: Out;
    let uv = placed / tile;
    // z = 0 maps to the bottom edge of the texture, so a reader samples v = 1 − z / tile. Other data stored in
    // the same texture must use the same orientation to describe the same surface.
    out.clip = vec4(uv.x * 2.0 - 1.0, uv.y * 2.0 - 1.0, 0.0, 1.0);
    out.source = source;
    out.placed = placed;
    out.gain = transmit(down, face) / transmit(down, vec3(0.0, 1.0, 0.0));
    return out;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let a = dpdx(i.source);
    let b = dpdy(i.source);
    let c = dpdx(i.placed);
    let d = dpdy(i.placed);
    let source_area = abs(a.x * b.y - a.y * b.x);
    let placed_area = abs(c.x * d.y - c.y * d.x);
    let f = sea.misc.x;
    return vec4(0.0, 0.0, 0.0, (1.0 + f) / (placed_area / max(source_area, 1e-12) + f) * i.gain);
}
