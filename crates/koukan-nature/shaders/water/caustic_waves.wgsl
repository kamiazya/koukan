// Fourteen ripples of a sea or stream surface that repeat over a square tile, used for light patterns on the
// bottom. CAUSTIC_TILE is the side of the tile (m) at scale 1. Each wave holds its cycles per tile along x and z,
// its focusing strength (height amplitude × wavenumber²) and its phase (rad).
public const CAUSTIC_TILE: f32 = 6.0;
public const CAUSTIC_WAVES = array<vec4<f32>, 14>(
    vec4(-1.0, 2.0, 0.115, 0.8),
    vec4(2.0, 2.0, 0.106, 1.4),
    vec4(-2.0, -3.0, 0.098, 3.9),
    vec4(4.0, 2.0, 0.092, 6.0),
    vec4(-5.0, -1.0, 0.089, 3.6),
    vec4(-4.0, 4.0, 0.086, 2.5),
    vec4(6.0, 2.0, 0.083, 6.1),
    vec4(-8.0, 0.0, 0.078, 0.3),
    vec4(10.0, 2.0, 0.072, 5.4),
    vec4(-11.0, 5.0, 0.069, 1.8),
    vec4(13.0, 6.0, 0.065, 0.9),
    vec4(14.0, 9.0, 0.062, 0.7),
    vec4(-18.0, 9.0, 0.059, 1.9),
    vec4(11.0, -21.0, 0.056, 5.1),
);
