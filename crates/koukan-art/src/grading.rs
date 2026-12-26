//! Colour adjustment of the whole picture: white balance, and darkening at the edges (vignette). CPU only.
//!
//! Derived from Google Filament 1.77 (`filament/src/details/ColorGrading.cpp`, `filament/src/ColorSpaceUtils.h`,
//! `filament/src/PostProcessManager.cpp`, `shaders/src/inline_vignette.fs`; Copyright (C) The Android Open Source Project),
//! licensed under the Apache License 2.0. Rewritten in Rust, with the radius for a negative roundness changed. See
//! `THIRD_PARTY_NOTICES.md` at the root of the repository.

use glam::{Mat3, Vec3, Vec4};

// Colour space conversions (Filament's `ColorSpaceUtils.h`; listed column by column)
const XYZ_TO_SRGB: Mat3 = Mat3::from_cols_array(&[
    3.240_454_2,
    -0.969_266,
    0.055_643_4,
    -1.537_138_5,
    1.876_010_8,
    -0.204_025_9,
    -0.498_531_4,
    0.041_556,
    1.057_225_2,
]);
const SRGB_TO_XYZ: Mat3 = Mat3::from_cols_array(&[
    0.412_456,
    0.212_673,
    0.019_333_9,
    0.357_576,
    0.715_152,
    0.119_192,
    0.180_438,
    0.072_175,
    0.950_304,
]);
const REC2020_TO_XYZ: Mat3 = Mat3::from_cols_array(&[
    0.636_953,
    0.262_698_3,
    0.0,
    0.144_616_9,
    0.678_008_8,
    0.028_073_1,
    0.168_855_8,
    0.059_292_9,
    1.060_827_2,
]);
const XYZ_TO_REC2020: Mat3 = Mat3::from_cols_array(&[
    1.716_663_4,
    -0.666_673_8,
    0.017_642_5,
    -0.355_673_3,
    1.616_455_7,
    -0.042_777,
    -0.253_368_1,
    0.015_768_3,
    0.942_243_3,
]);
const XYZ_TO_CIECAT16: Mat3 = Mat3::from_cols_array(&[
    0.401_288, -0.250_268, -0.002_079, 0.650_173, 1.204_414, 0.048_952, -0.051_461, 0.045_854, 0.953_127,
]);
const CIECAT16_TO_XYZ: Mat3 = Mat3::from_cols_array(&[
    1.862_068, 0.387_527, -0.015_841, -1.011_255, 0.621_447, -0.034_123, 0.149_187, -0.008_974, 1.049_964,
]);

/// The chromaticity (x, y) of the standard illuminant D65, and its CIECAT16 LMS.
const D65_X: f32 = 0.31271;
const D65_LMS: Vec3 = Vec3::new(0.975_533, 1.016_483, 1.084_837);

/// The matrix from linear sRGB into the working colour space (linear Rec. 2020), with the white balanced for `temperature`
/// (clamped to −1 to 1; the first value of Filament's `whiteBalance`, with a tint of 0). Filament's `combinedInTransform` =
/// `adaptationTransform` × `sRGB_to_Rec2020`.
#[must_use]
pub fn grading_in(temperature: f32) -> Mat3 {
    let k = temperature.clamp(-1.0, 1.0);
    // The chromaticity moves by different amounts on the cool and the warm side (as in Filament)
    let x = D65_X - k.max(0.0) * 0.066 - k.min(0.0) * 0.0214;
    // The chromaticity curve of daylight (D series)
    let y = 2.87 * x - 3.0 * x * x - 0.275;
    let xyz = Vec3::new(x / y.max(1e-5), 1.0, (1.0 - x - y) / y.max(1e-5));
    let lms = XYZ_TO_CIECAT16 * xyz;
    let adapt =
        XYZ_TO_REC2020 * CIECAT16_TO_XYZ * Mat3::from_diagonal(D65_LMS / lms) * XYZ_TO_CIECAT16 * REC2020_TO_XYZ;
    adapt * XYZ_TO_REC2020 * SRGB_TO_XYZ
}

/// The matrix from the working colour space back to linear sRGB (Filament's `colorGradingOut`).
#[must_use]
pub fn grading_out() -> Mat3 {
    XYZ_TO_SRGB * REC2020_TO_XYZ
}

/// The luminance weights of Rec. 2020 (Filament's `LUMINANCE_Rec2020`), for measuring saturation.
pub const LUMINANCE_REC2020: Vec3 = Vec3::new(0.262_700_2, 0.677_998_1, 0.059_301_7);

/// The matrix on linear sRGB that balances the white for `temperature`: into the working colour space and back. It is close to
/// the identity for 0.
#[must_use]
pub fn white_balance(temperature: f32) -> Mat3 {
    grading_out() * grading_in(temperature)
}

/// The vignette settings (Filament's `VignetteOptions`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    pub mid_point: f32,
    pub roundness: f32,
    pub feather: f32,
}

/// The vignette values for a shader: mid point, radius, aspect ratio and feather (Filament's `getVignetteParameters`). A
/// negative roundness gives the radius of roundness 0 (Filament clamps the roundness to 0 to 1 before this function).
#[must_use]
pub fn vignette_parameters(v: Vignette, width: u32, height: u32) -> Vec4 {
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let oval = v.roundness.min(0.5) * 2.0;
    let circle = (v.roundness.max(0.5) - 0.5) * 2.0;
    let mid_point = (1.0 - v.mid_point) * mix(2.2, 3.0, oval) * (1.0 - 0.1 * v.feather);
    // (without this, the square root of a negative value would make the radius a NaN)
    let oval = if v.roundness < 0.0 { 0.0 } else { oval };
    let roundness = (1.0 - oval) * 6.0 + oval;
    let radius = roundness * mix(1.0 + 4.0 * (1.0 - v.feather), 1.0, oval.sqrt());
    #[expect(clippy::cast_precision_loss, reason = "the picture sizes are in the thousands")]
    let aspect = mix(1.0, width as f32 / height.max(1) as f32, circle);
    Vec4::new(mid_point, radius, aspect, v.feather)
}

/// The brightness factor (0 to 1) of the vignette at the position `uv` (0 to 1) of the picture, as in Filament's
/// `inline_vignette.fs`.
#[must_use]
pub fn vignette_at(params: Vec4, uv: [f32; 2]) -> f32 {
    let dx = ((uv[0] - 0.5).abs() * params.x * params.z)
        .clamp(0.0, 1.0)
        .powf(params.y);
    let dy = ((uv[1] - 0.5).abs() * params.x).clamp(0.0, 1.0).powf(params.y);
    (1.0 - (dx * dx + dy * dy)).clamp(0.0, 1.0).powf(params.w * 5.0)
}
