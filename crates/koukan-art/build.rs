//! Builds the shader modules under `shaders/wesl` into a WESL package, when the feature `wesl` is on. A user adds this crate
//! to build-dependencies, adds `koukan_art::koukan_art::PACKAGE` to the WESL resolver in its build.rs, and reads the modules
//! with `import koukan_art::color::oklab;`.

use koukan_color::wgsl::{FROM_OKLAB, LUMA, OKLAB};

/// The WESL modules that `koukan_art::wgsl` also gives as plain WGSL: the same text without `import` lines and `public`.
const PLAIN: [&str; 4] = ["brush", "color", "marks", "pigment_mix"];

/// The line of `color.wgsl` that stands for the functions of `koukan-color`. Their text takes its place here, so a caller
/// needs no second package, and the names in a linked shader stay those of `koukan_art`.
const COLOR: &str = "public import koukan_color::color::{oklab, from_oklab, luma};\n";

fn with_color(wesl: &str) -> String {
    let functions = [OKLAB, FROM_OKLAB, LUMA].map(|function| format!("public {function}"));
    let wesl = wesl.replace(COLOR, &functions.join("\n"));
    assert!(!wesl.contains("import koukan_color::"), "an import of koukan_color differs from COLOR");
    wesl
}

fn main() {
    println!("cargo::rerun-if-changed=shaders/wesl");
    let out = std::env::var("OUT_DIR").expect("cargo gives OUT_DIR to build.rs");
    for name in PLAIN {
        let wesl = std::fs::read_to_string(format!("shaders/wesl/{name}.wgsl")).expect("the module can be read");
        let mut plain = String::new();
        for line in with_color(&wesl).lines().filter(|line| !line.starts_with("import ")) {
            plain += line.strip_prefix("public ").unwrap_or(line);
            plain += "\n";
        }
        std::fs::write(format!("{out}/{name}.wgsl"), plain).expect("OUT_DIR can be written");
    }
    #[cfg(feature = "wesl")]
    {
        let mut package = wesl::package::PackageBuilder::new("koukan_art")
            .scan_root("shaders/wesl")
            .expect("the WESL files under shaders/wesl can be read");
        for module in &mut package.root.submodules {
            module.source = with_color(&module.source);
        }
        package.build_artifact().expect("OUT_DIR can be written");
    }
}
