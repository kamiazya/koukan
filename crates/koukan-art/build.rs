//! Builds the shader modules under `shaders/wesl` into a WESL package, when the feature `wesl` is on. A user adds this crate
//! to build-dependencies, adds `koukan_art::koukan_art::PACKAGE` to the WESL resolver in its build.rs, and reads the modules
//! with `import koukan_art::color::oklab;`.

/// The WESL modules that `koukan_art::wgsl` also gives as plain WGSL: the same text without `import` lines and `public`.
const PLAIN: [&str; 4] = ["brush", "color", "marks", "pigment_mix"];

fn main() {
    println!("cargo::rerun-if-changed=shaders/wesl");
    let out = std::env::var("OUT_DIR").expect("cargo gives OUT_DIR to build.rs");
    for name in PLAIN {
        let wesl = std::fs::read_to_string(format!("shaders/wesl/{name}.wgsl")).expect("the module can be read");
        let mut plain = String::new();
        for line in wesl.lines().filter(|line| !line.starts_with("import ")) {
            plain += line.strip_prefix("public ").unwrap_or(line);
            plain += "\n";
        }
        std::fs::write(format!("{out}/{name}.wgsl"), plain).expect("OUT_DIR can be written");
    }
    #[cfg(feature = "wesl")]
    wesl::package::PackageBuilder::new("koukan_art")
        .scan_root("shaders/wesl")
        .expect("the WESL files under shaders/wesl can be read")
        .build_artifact()
        .expect("OUT_DIR can be written");
}
