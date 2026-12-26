// Draws light on the bottom (caustics) by adding up the triangles of a mesh over the water surface. At each mesh
// corner it reads the slope of the height grid, refracts sunlight by Snell's law and lets it land at a given
// depth. The brightness of a triangle is original area ÷ landed area (a ratio of screen-space derivatives,
// constant within the triangle). Additive blending sums the light that reaches one point of the bottom from
// several places on the surface.

struct FloorLight {
    // Direction toward the sun (in air), and the depth of the bottom (surface coordinates)
    toward: vec4<f32>,
    // Radius of the grid, cells per side, spacing of mesh corners (cells), and an unused value
    grid: vec4<f32>,
    // Limit for triangles whose landed area is close to 0
    misc: vec4<f32>,
    // Rectangle of the bottom covered by the image (centre x, z and half-size x, z), and the part of the surface
    // that carries the mesh (first cell x, z plus the cells per side, and number of corners x, z)
    region: vec4<f32>,
    source: vec4<f32>,
};

@group(0) @binding(0) var<uniform> light: FloorLight;
@group(0) @binding(1) var grid_slopes: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Point on the surface and landing point on the bottom (surface coordinates), and Fresnel transmission
    // relative to flat water
    @location(0) source: vec2<f32>,
    @location(1) landed: vec2<f32>,
    @location(2) gain: f32,
};

const WATER_IOR: f32 = 1.333;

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

// Corners of the two triangles of a mesh square (corner index 0 to 5)
const CORNER = array<vec2<u32>, 6>(vec2(0u, 0u), vec2(1u, 0u), vec2(1u, 1u), vec2(0u, 0u), vec2(1u, 1u), vec2(0u, 1u));

@vertex
fn vs(@builtin(vertex_index) v: u32) -> Out {
    let cells = u32(light.source.z) - 1u;
    let cell = v / 6u;
    let at = vec2(cell % cells, cell / cells) + CORNER[v % 6u];
    // Cell numbers are offset by the cells per side. Outside the grid the water is flat.
    let n = i32(light.grid.y);
    let texel = vec2<i32>(light.source.xy) - vec2(n) + vec2<i32>(at) * i32(light.grid.z);
    let extent = light.grid.x;
    let source = (vec2<f32>(texel) + 0.5) / f32(n) * 2.0 * extent - extent;
    var s = vec2(0.0);
    if all(texel >= vec2(0)) && all(texel < vec2(n)) {
        s = textureLoad(grid_slopes, texel, 0).xy;
    }
    let face = normalize(vec3(-s.x, 1.0, -s.y));
    let down = -normalize(light.toward.xyz);
    let inside = refract_in(down, face);
    let landed = source + inside.xz / max(-inside.y, 1e-4) * light.toward.w;
    var out: Out;
    let uv = (landed - light.region.xy) / light.region.zw * 0.5 + 0.5;
    out.clip = vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.source = source;
    out.landed = landed;
    out.gain = transmit(down, face) / transmit(down, vec3(0.0, 1.0, 0.0));
    return out;
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    let a = dpdx(i.source);
    let b = dpdy(i.source);
    let c = dpdx(i.landed);
    let d = dpdy(i.landed);
    let source_area = abs(a.x * b.y - a.y * b.x);
    let landed_area = abs(c.x * d.y - c.y * d.x);
    let f = light.misc.x;
    let bright = (1.0 + f) / (landed_area / max(source_area, 1e-12) + f) * i.gain;
    return vec4(bright, 0.0, 0.0, 1.0);
}
