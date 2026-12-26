// Advances a water height grid on the GPU with the same equations as the CPU version in grid.rs: `poke` matches
// GridWater::poke, `tick` one general step (coefficients from grid::Kernel), and `slope` matches
// GridWater::slopes. The caller supplies the shapes of swimmers' wakes. Two buffers alternate as current and
// previous heights: new heights are written over the previous ones, then the two swap roles.

struct Params {
    // Cells per side, 1 for the 9-point stencil, and the range of pokes (first, end exclusive)
    n: u32,
    square: u32,
    poke_from: u32,
    poke_to: u32,
    // Coefficients of one step (grid::Kernel)
    c2: f32,
    centre: f32,
    back: f32,
    scale: f32,
    local: f32,
    lag: f32,
    // Radius of the grid, cell size (surface coordinates), and number of swimmers
    extent: f32,
    cell: f32,
    fish: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

// Limits: pokes (x, z, height, width) and wakes (two vectors each: x, z, cos, sin; body length, hump, swirl,
// reach)
const MAX_POKES: u32 = 256u;
const MAX_FISH: u32 = 16u;

@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<uniform> pokes: array<vec4<f32>, 256>;
@group(0) @binding(2) var<uniform> fish: array<vec4<f32>, 32>;
@group(0) @binding(3) var<storage, read> keep: array<f32>;
@group(0) @binding(4) var<storage, read_write> now: array<f32>;
@group(0) @binding(5) var<storage, read_write> before: array<f32>;
@group(0) @binding(6) var<storage, read_write> slopes: array<f32>;

// Centre coordinate of column or row i (for x and z alike)
fn coord(i: u32) -> f32 {
    return -p.extent + (f32(i) + 0.5) * p.cell;
}

// Adds the bumps to the cells they reach, and a share `lag` of them to the previous height. The rim is not moved.
@compute @workgroup_size(8, 8)
fn poke(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = p.n;
    if id.x >= n || id.y >= n {
        return;
    }
    let k = id.y * n + id.x;
    if keep[k] <= 0.0 {
        return;
    }
    let x = coord(id.x);
    let z = coord(id.y);
    var lift = 0.0;
    for (var q = p.poke_from; q < min(p.poke_to, MAX_POKES); q++) {
        let s = pokes[q];
        let dx = x - s.x;
        let dz = z - s.y;
        let reach = 3.0 * s.w;
        if abs(dz) > reach || abs(dx) > reach {
            continue;
        }
        lift += s.z * exp(-(dx * dx + dz * dz) / (2.0 * s.w * s.w));
    }
    now[k] += lift;
    before[k] += lift * p.lag;
}

// One step: writes the new height over the previous one. The outermost cells are not written, as on the CPU.
@compute @workgroup_size(8, 8)
fn tick(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = p.n;
    if id.x < 1u || id.y < 1u || id.x >= n - 1u || id.y >= n - 1u {
        return;
    }
    let k = id.y * n + id.x;
    let edges = now[k - 1u] + now[k + 1u] + now[k - n] + now[k + n];
    var around = edges;
    if p.square == 1u {
        let corners = now[k - n - 1u] + now[k - n + 1u] + now[k + n - 1u] + now[k + n + 1u];
        around = (4.0 * edges + corners) / 6.0;
    }
    let next = (around * p.c2 + now[k] * p.centre - p.back * before[k]) * p.scale;
    before[k] = next * keep[k] * p.local;
}

// Height of a swimmer's wake: a hump at the bow, a trough toward the stern and a swirl at the tail, in body axes
// u (forward) and v (sideways). The constants are fractions of the body length, except TROUGH, which is relative
// to the bow.
const ALONG: f32 = 0.22;
const ACROSS: f32 = 0.13;
const BOW: f32 = 0.18;
const STERN: f32 = 0.3;
const TROUGH: f32 = 0.6;
const TAIL: f32 = 0.42;
const TAIL_SPREAD: f32 = 0.1;
const SQRT_E: f32 = 1.6487213;

fn wake_height(x: f32, z: f32, a: vec4<f32>, b: vec4<f32>) -> f32 {
    let u = x * a.z + z * a.w;
    let v = -x * a.w + z * a.z;
    let len = b.x;
    let along = ALONG * len;
    let across = ACROSS * len;
    let side = exp(-(v * v) / (2.0 * across * across));
    let bow = exp(-((u - BOW * len) * (u - BOW * len)) / (2.0 * along * along));
    let stern = exp(-((u + STERN * len) * (u + STERN * len)) / (2.0 * along * along));
    let hump = side * (bow - TROUGH * stern);
    let t = TAIL_SPREAD * len;
    let ut = u + TAIL * len;
    let swirl = v / t * exp(-(ut * ut + v * v) / (2.0 * t * t)) * SQRT_E;
    return b.y * hump + b.z * swirl;
}

// Writes the slopes: neighbour differences (0 in the outermost cells) plus the slopes of the wakes, taken as
// central differences of their shape. Interleaved x, z as in GridWater::slopes.
@compute @workgroup_size(8, 8)
fn slope(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = p.n;
    if id.x >= n || id.y >= n {
        return;
    }
    let k = id.y * n + id.x;
    var s = vec2(0.0);
    if id.x >= 1u && id.y >= 1u && id.x < n - 1u && id.y < n - 1u {
        s = vec2(now[k + 1u] - now[k - 1u], now[k + n] - now[k - n]) / (2.0 * p.cell);
    }
    let x = coord(id.x);
    let z = coord(id.y);
    for (var f = 0u; f < min(p.fish, MAX_FISH); f++) {
        let a = fish[2u * f];
        let b = fish[2u * f + 1u];
        let dx = x - a.x;
        let dz = z - a.y;
        if abs(dx) > b.w || abs(dz) > b.w {
            continue;
        }
        let d = 1e-3 * b.x;
        s.x += (wake_height(dx + d, dz, a, b) - wake_height(dx - d, dz, a, b)) / (2.0 * d);
        s.y += (wake_height(dx, dz + d, a, b) - wake_height(dx, dz - d, a, b)) / (2.0 * d);
    }
    slopes[2u * k] = s.x;
    slopes[2u * k + 1u] = s.y;
}
