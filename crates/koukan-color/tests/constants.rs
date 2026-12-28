//! The formulas that this workspace still writes twice have the same digits. A shader cannot call Rust, and the `OKLab` of
//! koukan-art follows its shader, so they keep the matrices and the weights as numbers. This compares only the digits: not
//! signs, nor how a formula uses them.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The numbers of a source file that have a decimal point, in their order, without the `_` that Rust allows in them.
fn numbers(text: &str) -> Vec<String> {
    let code = text.lines().map(|line| line.split("//").next().unwrap());
    code.flat_map(|line| line.split(|c: char| !c.is_ascii_digit() && c != '.' && c != '_'))
        .map(|n| n.trim_start_matches('_').replace('_', ""))
        .filter(|n| n.contains('.') && n.starts_with(|c: char| c.is_ascii_digit()))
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

#[test]
fn every_copy_of_a_formula_has_the_same_digits() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let own = include_str!("../src/lib.rs");
    let between = |from: &str, to: &str| {
        let start = own.find(from).unwrap();
        // 1.0 is in the matrices of Rust only
        let numbers = numbers(&own[start..start + own[start..].find(to).unwrap()]).into_iter();
        numbers.filter(|n| n != "1.0").collect::<Vec<_>>()
    };
    let to_lab = between("const RGB_TO_LMS", "const LAB_TO_LMS");
    let from_lab = between("const LAB_TO_LMS", "fn mul");
    let luminance = between("Luminance(0", "}");
    assert_eq!([to_lab.len(), from_lab.len(), luminance.len()], [18, 15, 3]);
    let all = [&to_lab[..], &from_lab, &luminance].concat();

    // A formula with colour belongs in koukan-color (AGENTS.md). A new copy needs a reason, and a line here
    let copies = [
        ("koukan-art/shaders/wesl/color.wgsl", all.clone()),
        ("koukan-art/shaders/wesl/wet.wgsl", luminance.clone()),
        ("koukan-art/src/color.rs", to_lab),
        ("koukan-nature/shaders/sky/adapt.wgsl", luminance.clone()),
        ("koukan-nature/shaders/sky/moon_sky.wgsl", luminance),
    ];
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
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        let found: Vec<_> = numbers(&text).into_iter().filter(|n| all.contains(n)).collect();
        let copy = copies.iter().find(|(copy, _)| crates.join(copy) == file);
        assert_eq!(found, copy.map_or(&[][..], |(_, digits)| digits), "{}", file.display());
    }
}
