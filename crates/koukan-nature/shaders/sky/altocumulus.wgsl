// Altocumulus clouds (WESL module `koukan_sky::altocumulus`).
import package::noise::{dome_hash, dome_noise, dome_fbm};

// Each convection cell on the cloud surface becomes one cloudlet (Worley cells). Cloudlets have an
// apparent width of 1 to 5° when seen more than 30° above the horizon (WMO International Cloud
// Atlas). At 30°, clouds at a height of 4 km are 8 km away, so cloudlets are 0.14 to 0.7 km wide.
// They gather in patches of fBm noise that widen with the cloud amount. In dense parts of a patch
// the gaps are narrow grooves; in thin parts they are wide and the cloudlets small. Cloudlets vary
// in size (equal sizes would look like paving), line up in rows, and grow and shrink over minutes.
// The caller derives the look of the edges from the values of [Altocumulus]. AC_CELL: cell spacing
// (km). AC_PATCH: frequency of the patch noise (1/km). AC_ROWS: row spacing (cells).
public const AC_CELL: f32 = 0.45;
public const AC_PATCH: f32 = 0.144;
public const AC_ROWS: f32 = 2.6;
// Fraction of a patch that cloudlets cover (patches cover amount ÷ this; also the mean density
// where cloudlets cannot be resolved), and the measured mean and standard deviation of the patch
// noise (dome_fbm).
public const AC_FILL: f32 = 0.55;
public const AC_FBM_MEAN: f32 = 0.485;
public const AC_FBM_SD: f32 = 0.13;
public struct Altocumulus {
    // Depth into a cloudlet (in cells; positive inside, 0 at the edge).
    inside: f32,
    // Density of the patch (0 to 1).
    group: f32,
    // Light on a cloudlet seen as a round mass (0 in shade to 1 in the sun).
    face: f32,
    // How far cloudlets are larger than a pixel and can be resolved (at 0, use the mean density of
    // the patch).
    resolved: f32,
};
// [p] is the position on the cloud surface (km, after moving it with the wind), [amount] the cloud
// amount, [foot] the width covered by one pixel (km), [rows] the direction in which one row follows
// another (that of the wind shear), [toward] the direction toward the sun on the surface, and [t]
// the time in seconds, by which cloudlets grow and shrink (constant to hold them still).
public fn altocumulus(p: vec2<f32>, amount: f32, foot: f32, rows: vec2<f32>, toward: vec2<f32>, t: f32) -> Altocumulus {
    var a: Altocumulus;
    a.inside = -1.0;
    a.face = 0.5;
    a.resolved = 1.0 - smoothstep(0.3, 0.8, foot / AC_CELL);
    // Threshold at which the fraction of the area in patches is amount ÷ AC_FILL (the quantile of a
    // normal distribution, approximated by a logistic function).
    let share = clamp(amount / AC_FILL, 0.001, 0.985);
    let edge_at = AC_FBM_MEAN + AC_FBM_SD * log((1.0 - share) / share) / 1.702 - 0.05;
    let raw = dome_fbm(p * AC_PATCH + vec2(3.1, 7.7));
    a.group = smoothstep(edge_at, edge_at + 0.1, raw);
    // Do not search for cells outside the patches (Worley noise is expensive).
    if a.group < 0.002 {
        return a;
    }
    let warp = vec2(dome_noise(p * AC_PATCH), dome_noise(p * AC_PATCH + vec2(5.2, 1.3))) - 0.5;
    let g = p / AC_CELL + warp * 1.4;
    let i = floor(g);
    let f = fract(g);
    var f1 = 9.0;
    var f2 = 9.0;
    var rel = vec2(0.0);
    var own = vec3(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = i + vec2(f32(x), f32(y));
            let h = vec3(dome_hash(c), dome_hash(c + vec2(17.0, 31.0)), dome_hash(c + vec2(43.0, 7.0)));
            // Each cloudlet has its own size.
            let o = (vec2(f32(x), f32(y)) + 0.2 + 0.6 * h.xy - f) / mix(0.7, 1.15, h.z);
            let l = dot(o, o);
            if l < f1 {
                f2 = f1;
                f1 = l;
                rel = o;
                own = h;
            } else if l < f2 {
                f2 = l;
            }
        }
    }
    // Approximate distance to the border with the next cell.
    let edge = 0.5 * (sqrt(f2) - sqrt(f1));
    // Rows perpendicular to the wind shear (gently curved).
    let across = dot(g, normalize(rows + vec2(1e-5, 0.0)));
    let ridge = 0.5 + 0.5 * cos(6.2832 * (across / AC_ROWS + 0.6 * dome_noise(p * AC_PATCH * 0.7 + vec2(9.0, 4.0))));
    let dense = a.group * mix(0.75, 1.1, ridge);
    // Gaps: narrow grooves in dense parts, wide in thin parts. They differ a little between cells,
    // and grow and shrink slowly. The difference goes to 0 near the border, as a jump there would
    // make the edge a staircase.
    let life = 0.06 * sin(6.2832 * fract(t / mix(240.0, 540.0, own.y) + own.x));
    // Above a cloud amount of 0.55 the gaps in the patches also close (patches alone cannot cover
    // more than AC_FILL).
    let gap = mix(0.45, 0.09, dense * dense) * (1.0 - 0.75 * smoothstep(0.55, 1.0, amount)) + (0.08 * (own.z - 0.5) + life) * smoothstep(0.0, 0.2, edge);
    // Half of the distance to the border and half of a round radius from the cell's point (the
    // border alone gives angular polygons). Noise makes the edge irregular.
    let round = 0.36 - 0.5 * sqrt(f1) - 0.5 * gap;
    let lumpy = dome_noise(g * vec2(1.3, 2.6)) - 0.5;
    a.inside = 0.5 * (edge - gap) + round + 0.12 * lumpy;
    // The side of a cloudlet whose outward direction (-rel) faces the sun is brighter.
    a.face = 0.5 + 0.5 * dot(-rel / max(sqrt(f1), 1e-4) * min(sqrt(f1) / 0.6, 1.0), toward);
    return a;
}
