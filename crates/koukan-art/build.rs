//! Writes the shader modules that need a change before `koukan_art` can hold them: `color`, with the functions of `kasane`
//! in it (`$OUT_DIR/wesl/color.wgsl`), and the plain WGSL of `koukan_art::wgsl` (`$OUT_DIR/<module>.wgsl`).

use kasane::wgsl::{FROM_OKLAB, LUMA, OKLAB};

/// The WESL modules that `koukan_art::wgsl` also gives as plain WGSL: the same text without `import` lines and `public`.
const PLAIN: [&str; 4] = ["brush", "color", "marks", "pigment_mix"];

/// The line of `color.wgsl` that stands for the functions of `kasane`. Their text takes its place here, so a caller
/// needs no second package, and the names in a linked shader stay those of `koukan_art`.
const COLOR: &str = "public import kasane::color::{oklab, from_oklab, luma};\n";

fn with_color(wesl: &str) -> String {
    let functions = [OKLAB, FROM_OKLAB, LUMA].map(|function| format!("public {function}"));
    let wesl = wesl.replace(COLOR, &functions.join("\n"));
    assert!(
        !wesl.contains("import kasane::"),
        "an import of kasane differs from COLOR"
    );
    wesl
}

fn main() {
    println!("cargo::rerun-if-changed=shaders/wesl");
    let out = std::env::var("OUT_DIR").expect("cargo gives OUT_DIR to build.rs");
    std::fs::create_dir_all(format!("{out}/wesl")).expect("OUT_DIR can be written");
    for name in PLAIN {
        let mut wesl = std::fs::read_to_string(format!("shaders/wesl/{name}.wgsl")).expect("the module can be read");
        if name == "color" {
            wesl = with_color(&wesl);
            std::fs::write(format!("{out}/wesl/color.wgsl"), &wesl).expect("OUT_DIR can be written");
        }
        let mut plain = String::new();
        for line in wesl.lines().filter(|line| !line.starts_with("import ")) {
            plain += line.strip_prefix("public ").unwrap_or(line);
            plain += "\n";
        }
        std::fs::write(format!("{out}/{name}.wgsl"), plain).expect("OUT_DIR can be written");
    }
}
