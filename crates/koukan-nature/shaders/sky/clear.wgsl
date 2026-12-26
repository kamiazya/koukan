// Color of the clear day sky, with the Perez distribution of Preetham 1999 (WESL module
// `koukan_sky::clear`).

// Perez luminance distribution (Preetham 1999, equation 3; θ from the zenith and γ from the sun, in
// radians).
public fn perez(theta: f32, gamma: f32, c: array<f32, 5>) -> f32 {
    let cos_t = max(cos(theta), 0.02);
    return (1.0 + c[0] * exp(c[1] / cos_t)) * (1.0 + c[2] * exp(c[3] * gamma) + c[4] * cos(gamma) * cos(gamma));
}

// Color of the clear day sky in the direction [dir] with the sun at [sun] (linear sRGB, with a
// luminance of 1 at the zenith). Coefficients from the appendix of Preetham 1999 (turbidity t,
// solar zenith angle ts). Both are unit vectors with y up; directions below the horizon are treated
// as at the horizon.
public fn dome_clear(dir: vec3<f32>, sun: vec3<f32>, t: f32) -> vec3<f32> {
    let ts = acos(clamp(sun.y, 0.0, 1.0));
    let theta = acos(clamp(dir.y, 0.0, 1.0));
    let gamma = acos(clamp(dot(dir, sun), -1.0, 1.0));
    let cy = array<f32, 5>(0.1787 * t - 1.4630, -0.3554 * t + 0.4275, -0.0227 * t + 5.3251, 0.1206 * t - 2.5771, -0.0670 * t + 0.3703);
    let cx = array<f32, 5>(-0.0193 * t - 0.2592, -0.0665 * t + 0.0008, -0.0004 * t + 0.2125, -0.0641 * t - 0.8989, -0.0033 * t + 0.0452);
    let cyy = array<f32, 5>(-0.0167 * t - 0.2608, -0.0950 * t + 0.0092, -0.0079 * t + 0.2102, -0.0441 * t - 1.6537, -0.0109 * t + 0.0529);
    let t2 = t * t;
    let s1 = ts;
    let s2 = ts * ts;
    let s3 = s2 * ts;
    let xz = t2 * (0.00166 * s3 - 0.00375 * s2 + 0.00209 * s1) + t * (-0.02903 * s3 + 0.06377 * s2 - 0.03202 * s1 + 0.00394)
        + (0.11693 * s3 - 0.21196 * s2 + 0.06052 * s1 + 0.25886);
    let yz = t2 * (0.00275 * s3 - 0.00610 * s2 + 0.00317 * s1) + t * (-0.04214 * s3 + 0.08970 * s2 - 0.04153 * s1 + 0.00516)
        + (0.15346 * s3 - 0.26756 * s2 + 0.06670 * s1 + 0.26688);
    let lum = perez(theta, gamma, cy) / perez(0.0, ts, cy);
    let x = xz * perez(theta, gamma, cx) / perez(0.0, ts, cx);
    let y = yz * perez(theta, gamma, cyy) / perez(0.0, ts, cyy);
    // xyY → XYZ → linear sRGB
    let big_x = x / max(y, 1e-4) * lum;
    let big_z = (1.0 - x - y) / max(y, 1e-4) * lum;
    let rgb = vec3(
        3.2406 * big_x - 1.5372 * lum - 0.4986 * big_z,
        -0.9689 * big_x + 1.8758 * lum + 0.0415 * big_z,
        0.0557 * big_x - 0.2040 * lum + 1.0570 * big_z,
    );
    return max(rgb, vec3(0.0));
}
