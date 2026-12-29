//! The numbers of colour that this workspace still writes twice have the same digits. A shader cannot call Rust, and some
//! formulas must keep their recorded bits, so they keep the matrices and the weights as numbers. The digits expected here come
//! from the functions of koukan-color or from the standards, never from a source file. This compares only the digits: not
//! signs, nor how a formula uses them.

use koukan_color::f64::{LinearRgb, Oklab, linear_to_srgb, srgb_to_linear};
use std::{
    fs,
    path::{Path, PathBuf},
};

type Matrix = [[f64; 3]; 3];

/// The numbers of a source file that have a decimal point, in their order, without the `_` that Rust allows in them and
/// without zeros at the end.
fn numbers(text: &str) -> Vec<String> {
    let code = text.lines().map(|line| line.split("//").next().unwrap());
    code.flat_map(|line| line.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '_'))
        .map(|n| n.trim_start_matches('_').replace('_', ""))
        .filter(|n| n.contains('.') && n.starts_with(|c: char| c.is_ascii_digit()))
        .map(|n| n.trim_end_matches('0').to_owned())
        .collect()
}

/// Every Rust file and shader under `dir`.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs" || e == "wgsl") {
            found.push(path);
        }
    }
}

/// `values` rounded to `places`, as [`numbers`] gives them.
fn digits(values: &[f64], places: usize) -> Vec<String> {
    let text = values.iter().map(|v| format!("{:.places$}", v.abs()));
    text.map(|n| n.trim_end_matches('0').to_owned()).collect()
}

fn mul(m: &Matrix, v: [f64; 3]) -> [f64; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn inverse(m: &Matrix) -> Matrix {
    let at = |r: usize, c: usize| m[r % 3][c % 3];
    let cofactor = |r: usize, c: usize| at(r + 1, c + 1) * at(r + 2, c + 2) - at(r + 1, c + 2) * at(r + 2, c + 1);
    let det: f64 = (0..3).map(|c| at(0, c) * cofactor(0, c)).sum();
    [0, 1, 2].map(|r| [0, 1, 2].map(|c| cofactor(c, r) / det))
}

fn rounded(m: &Matrix, scale: f64) -> Matrix {
    m.map(|row| row.map(|v| (v * scale).round() / scale))
}

/// Linear RGB with the primaries of ITU-R BT.709 to XYZ, from their chromaticities and the XYZ of white.
fn rgb_to_xyz(white: [f64; 3]) -> Matrix {
    let primaries = [[0.64, 0.30, 0.15], [0.33, 0.60, 0.06], [0.03, 0.10, 0.79]]; // x, y and z of red, green and blue
    let amounts = mul(&inverse(&primaries), white);
    primaries.map(|row| [0, 1, 2].map(|c| row[c] * amounts[c]))
}

/// The digits of `OKLab`, there and back, as published by Björn Ottosson (2020). They cannot be read off the functions of
/// koukan-color, which are not linear, so this checks that those functions compute with exactly these: one more or less in the
/// last digit of any of them moves a value by more than 1e-11, and the rounding is below 1e-14.
fn oklab() -> [Vec<String>; 2] {
    let near = |got: [f64; 3], want: [f64; 3]| {
        assert!((0..3).all(|i| (got[i] - want[i]).abs() < 1e-12), "{got:?} {want:?}");
    };
    let rgb_to_lms = [
        [0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9],
        [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
        [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
    ];
    let lms_to_lab = [
        [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
        [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
        [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
    ];
    let lab_to_lms = [
        [1.0, 0.396_337_777_4, 0.215_803_757_3],
        [1.0, -0.105_561_345_8, -0.063_854_172_8],
        [1.0, -0.089_484_177_5, -1.291_485_548_0],
    ];
    let lms_to_rgb = [
        [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
        [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
        [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701_0],
    ];
    for [r, g, b] in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
        let lab = Oklab::from(LinearRgb { r, g, b });
        let want = mul(&lms_to_lab, mul(&rgb_to_lms, [r, g, b]).map(f64::cbrt));
        near([lab.l, lab.a, lab.b], want);
    }
    for [l, a, b] in [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 1.0]] {
        let rgb = LinearRgb::from(Oklab { l, a, b });
        let want = mul(&lms_to_rgb, mul(&lab_to_lms, [l, a, b]).map(|v| v.powi(3)));
        near([rgb.r, rgb.g, rgb.b], want);
    }
    // 1.0 is in the matrices of Rust only
    let lab_to_lms = lab_to_lms.map(|row| [row[1], row[2]]);
    [
        digits(&[rgb_to_lms, lms_to_lab].concat().concat(), 10),
        [digits(&lab_to_lms.concat(), 10), digits(&lms_to_rgb.concat(), 10)].concat(),
    ]
}

/// The digits of the curve of sRGB: the slope of the straight part, the offset of the curve, and the two ends of the straight
/// part. Not 1.055 and 2.4, which other tables have too.
fn curve() -> Vec<String> {
    let slope = -1.0 / srgb_to_linear(-1.0);
    // Without its power, the curve is (v + offset) / (1 + offset)
    let offset = 0.5 / (1.0 - srgb_to_linear(0.5).powf(1.0 / 2.4)) - 1.0;
    // The straight part and the curve do not quite meet, so the last value of the straight part shows
    let [end, linear_end] = [0.04045_f64, 0.003_130_8];
    let straight = |v: f64| (srgb_to_linear(v) - v / slope).abs() < 1e-12;
    assert!(straight(end) && !straight(end.next_up()));
    let straight = |v: f64| (linear_to_srgb(v) - v * slope).abs() < 1e-12;
    assert!(straight(linear_end) && !straight(linear_end.next_up()));
    digits(&[slope, offset, end, linear_end], 10)
}

#[test]
fn every_copy_of_a_formula_has_the_same_digits() {
    let [to_lab, from_lab] = oklab();
    let weights =
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|[r, g, b]| LinearRgb { r, g, b }.luminance().0);
    let luminance = digits(&weights, 10);

    // IEC 61966-2-1 rounds the matrix to XYZ to 4 places, inverts that, and rounds again
    let srgb_to_xyz = rounded(&rgb_to_xyz([0.3127 / 0.3290, 1.0, 0.3583 / 0.3290]), 1e4);
    assert_eq!(digits(&srgb_to_xyz[1], 10), luminance);
    let xyz_to_srgb = digits(&inverse(&srgb_to_xyz).concat(), 4);

    let all = [&to_lab[..], &from_lab, &luminance, &xyz_to_srgb, &curve()].concat();
    // A formula with colour belongs in koukan-color (AGENTS.md). A new copy needs a reason, and a line here
    let copies = [
        (
            "koukan-art/shaders/wesl/color.wgsl",
            [&to_lab[..], &from_lab, &luminance].concat(),
        ),
        ("koukan-art/src/color.rs", to_lab),
        ("koukan-nature/shaders/sky/adapt.wgsl", luminance.clone()),
        ("koukan-nature/shaders/sky/clear.wgsl", xyz_to_srgb.clone()),
        ("koukan-nature/shaders/sky/moon_sky.wgsl", luminance),
    ];
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for name in ["koukan-art", "koukan-nature", "koukan-util"] {
        for part in ["src", "shaders"].map(|part| crates.join(name).join(part)) {
            if part.exists() {
                sources(&part, &mut files);
            }
        }
    }
    for (copy, _) in &copies {
        assert!(files.contains(&crates.join(copy)), "{copy} is gone");
    }
    // The colour of a spectrum in the Rust of koukan-nature, in whichever file it is: written once
    let mut spectra = 0;
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        let mut found: Vec<_> = numbers(&text).into_iter().filter(|n| all.contains(n)).collect();
        if file.starts_with(crates.join("koukan-nature/src")) {
            let matrices: Vec<_> = found.extract_if(.., |n| xyz_to_srgb.contains(n)).collect();
            for matrix in matrices.chunks(9) {
                assert_eq!(matrix, xyz_to_srgb, "{}", file.display());
                spectra += 1;
            }
        }
        let copy = copies.iter().find(|(copy, _)| crates.join(copy) == file);
        assert_eq!(found, copy.map_or(&[][..], |(_, digits)| digits), "{}", file.display());
    }
    assert_eq!(spectra, 1, "{spectra} copies for a spectrum");
}
