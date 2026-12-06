// A hand copy of koukan-art src/grading.rs (the original koukan-art sources, git blob
// 6aeb96daddacfbb636fc8019f988ea77155244e9). The code is verbatim; the comments, doc comments and
// the `reason` string of the one `#[expect]` attribute are translated from Japanese into English
// (a change, in the sense of the Apache License 2.0, section 4(b)), and this header is added.
//
// This file is derived from Google Filament 1.77 (filament/src/details/ColorGrading.cpp and
// filament/src/ColorSpaceUtils.h, Copyright (C) 2020 The Android Open Source Project;
// filament/src/PostProcessManager.cpp, Copyright (C) 2016 The Android Open Source Project;
// shaders/src/inline_vignette.fs), licensed under the Apache License, Version 2.0 (LICENSE-Apache-2.0 in this directory). It is distributed here as
// part of a project licensed under AGPL-3.0-only; see ../README.md.
//! Colour adjustment of the whole picture (taken from `ColorGrading` and `VignetteOptions` of Filament 1.77).
//! Brightness (exposure), colour temperature (white balance), darkening at the edges of the picture (vignette). Tone mapping is Linear (unchanged).
//! Sources: filament/src/details/ColorGrading.cpp (`adaptationTransform`), `ColorSpaceUtils.h`,
//! `PostProcessManager.cpp` (`getVignetteParameters`), `shaders/src/inline_vignette.fs`.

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

/// The 3×3 into the working colour space of Filament's colour grading (linear Rec.2020): maps sRGB (linear) to Rec.2020 and, with the colour temperature
/// temperature (−1 to 1, the first of Filament's `whiteBalance`; the tint is not used, so 0), balances the white (Filament's
/// `combinedInTransform` = `adaptationTransform` × `sRGB_to_Rec2020`).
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

/// The 3×3 from the working colour space (Rec.2020) back to the display's sRGB (linear) (Filament's `colorGradingOut`).
#[must_use]
pub fn grading_out() -> Mat3 {
    XYZ_TO_SRGB * REC2020_TO_XYZ
}

/// The luminance weights of Rec.2020 (Filament's `LUMINANCE_Rec2020`; saturation is measured with them).
pub const LUMINANCE_REC2020: Vec3 = Vec3::new(0.262_700_2, 0.677_998_1, 0.059_301_7);

/// The 3×3 on sRGB (linear) that balances the white for the colour temperature temperature (into the working colour space and back; the identity for 0).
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

/// The vignette values passed to the shader (mid point, radius, aspect ratio, feather; Filament's `getVignetteParameters`).
#[must_use]
pub fn vignette_parameters(v: Vignette, width: u32, height: u32) -> Vec4 {
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let oval = v.roundness.min(0.5) * 2.0;
    let circle = (v.roundness.max(0.5) - 0.5) * 2.0;
    let roundness = (1.0 - oval) * 6.0 + oval;
    let mid_point = (1.0 - v.mid_point) * mix(2.2, 3.0, oval) * (1.0 - 0.1 * v.feather);
    let radius = roundness * mix(1.0 + 4.0 * (1.0 - v.feather), 1.0, oval.sqrt());
    #[expect(clippy::cast_precision_loss, reason = "the picture sizes are in the thousands")]
    let aspect = mix(1.0, width as f32 / height.max(1) as f32, circle);
    Vec4::new(mid_point, radius, aspect, v.feather)
}

/// The brightness factor of the vignette at the position `uv` (0 to 1) of the picture (0 to 1; the same computation as the shader; for tests).
#[must_use]
pub fn vignette_at(params: Vec4, uv: [f32; 2]) -> f32 {
    let dx = ((uv[0] - 0.5).abs() * params.x * params.z)
        .clamp(0.0, 1.0)
        .powf(params.y);
    let dy = ((uv[1] - 0.5).abs() * params.x).clamp(0.0, 1.0).powf(params.y);
    (1.0 - (dx * dx + dy * dy)).clamp(0.0, 1.0).powf(params.w * 5.0)
}
