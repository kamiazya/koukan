# Third-party notices

koukan is AGPL-3.0-only, except for the files that [`test-vectors/README.md`](test-vectors/README.md) lists as under CC0-1.0. The parts below come from, or closely follow, work by others. They were translated or adapted.

| Part | From | License |
|---|---|---|
| `crates/koukan-nature/src/sky/atmosphere.rs`: the tables of sunlight and ozone, and the coordinates of the transmittance table | Eric Bruneton, "Precomputed Atmospheric Scattering" (2017), `demo.cc` and `functions.glsl` | BSD 3-Clause ([text](LICENSES/BSD-3-Clause-Bruneton.txt)) |
| `crates/koukan-nature/src/sky.rs`: `white_balance` | Google Filament, `ColorGrading.cpp`. Copyright (C) The Android Open Source Project | Apache License 2.0 ([text](LICENSES/Apache-2.0.txt)) |
| `crates/koukan-art/src/grading.rs` | Google Filament 1.77, `ColorGrading.cpp`, `ColorSpaceUtils.h`, `PostProcessManager.cpp` and `inline_vignette.fs`. Copyright (C) The Android Open Source Project | Apache License 2.0 ([text](LICENSES/Apache-2.0.txt)) |
| `crates/koukan-art`: `hash21` | David Hoskins, "Hash without Sine" (the same form and constants) | MIT ([text](LICENSES/MIT-Hoskins.txt)) |
| `crates/koukan-art/src/color.rs`, `crates/koukan-art/tests/constants.rs`, and the shaders that `crates/koukan-art/build.rs` takes from [kasane](https://github.com/kamiazya/kasane): the matrices of OKLab | Björn Ottosson, `ok_color.h` (the same constants). Copyright (c) 2021 Björn Ottosson | MIT ([text](LICENSES/MIT-Ottosson.txt)) |
| `crates/koukan-art/tests/css_color_4.rs`: the matrices `RGB_TO_XYZ`, `XYZ_TO_LMS` and `LMS_TO_LAB` | The sample code of CSS Color Module Level 4, [`css-color-4/conversions.js`](https://github.com/w3c/csswg-drafts/blob/main/css-color-4/conversions.js), read on 2026-12-28. Changed: three matrices copied and rewritten as Rust constants. Copyright (c) W3C® (MIT, ERCIM, Keio, Beihang) | W3C Software and Document License, version of 2015-05-13 ([text](LICENSES/W3C-20150513.txt)) |
| `kotlin/gradlew`, `kotlin/gradlew.bat`, `kotlin/gradle/wrapper/gradle-wrapper.jar` | The Gradle wrapper 8.14.3, unchanged | Apache License 2.0 ([text](LICENSES/Apache-2.0.txt)) |

## Algorithms and data

- Random numbers and hashes in `koukan-util`: the authors are named in `src/rng.rs` and `src/digest.rs`.
- OKLab: Björn Ottosson (2020).
- The transfer curve of sRGB: IEC 61966-2-1. Relative luminance and contrast ratio: WCAG 2.2 (W3C).
- `dome_hash` in `koukan-nature` uses the mixing steps and constants of `pcg2d` (Mark Jarzynski and Marc Olano, "Hash Functions for GPU Rendering", Journal of Computer Graphics Techniques 9(3), 2020). We found no license terms for the code in the paper.
- `star_hash` in `koukan-nature` is a one-line hash (`fract(sin(dot(...)))`) in wide use; its first author is not known to us.
- `crates/koukan-nature/src/sky/stars.bin`: the Yale Bright Star Catalogue, 5th edition (Hoffleit and Warren 1991).
- Normal temperatures and dew points in `koukan-nature` (`sky/snowpack.rs`, used by `sky/normals.rs` and `season`). Source: Japan Meteorological Agency website (<https://www.jma.go.jp/>), climatological normals for Tsukuba, 1991 to 2020. The values here are edited: the temperatures are rounded, and the dew points are computed from the normal temperature and humidity.
- Autumn colour, budburst, flowering and firefly dates in `koukan-nature` (`season`). Source: Japan Meteorological Agency website (<https://www.jma.go.jp/>), phenological observations at Mito. The dates here are processed: normal dates are computed from the agency's tables, and the thresholds in the code are fitted to them.
- Colour matching functions in `koukan-nature` (`sky/atmosphere.rs`): CIE 1931 2° standard observer.
- The water height grid in `koukan-nature` (`water/grid.rs`): the scheme of Hugo Elias, "2D Water".
- Tables taken from papers name the paper next to the table.
