//! Builds the shaders of each field (under `shaders/<field>/`) into WESL packages, when the feature
//! `wesl` and the field's own feature are on. A user adds this crate to build-dependencies, adds
//! `koukan_nature::koukan_sky::PACKAGE` to the WESL resolver in its build.rs, and reads the shaders
//! with `import koukan_sky::clear::dome_clear;` (`koukan_water` for water).
//!
//! With the feature `gpu`, it also joins the crate's own shader for light at the bottom of water
//! (`sea_light`) with the table of wavelets, and writes `$OUT_DIR/sea_light.wgsl`.

fn main() {
    println!("cargo::rerun-if-changed=shaders");
    #[cfg(feature = "gpu")]
    sea_light();
    #[cfg(feature = "wesl")]
    for (feature, package, root) in [
        ("SKY", "koukan_sky", "shaders/sky"),
        ("WATER", "koukan_water", "shaders/water"),
    ] {
        if std::env::var_os(format!("CARGO_FEATURE_{feature}")).is_some() {
            wesl::package::PackageBuilder::new(package)
                .scan_root(root)
                .expect("the WESL files under shaders/ can be read")
                .build_artifact()
                .expect("OUT_DIR can be written");
        }
    }
}

/// Joins the shader for light at the bottom of water with the table of wavelets
/// (`package::caustic_waves`) into one WGSL file. Names are kept and unused declarations are not
/// removed, so that constants can be read by name.
#[cfg(feature = "gpu")]
fn sea_light() {
    use std::borrow::Cow;
    use wesl::resolver::VirtualResolver;
    use wesl::{CompileOptions, Compiler, ManglerKind};

    let read = |path: &str| {
        println!("cargo::rerun-if-changed={path}");
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
    };
    let mut resolver = VirtualResolver::new();
    for (module, path) in [
        ("package::main", "src/water/gpu/sea_light.wgsl"),
        ("package::caustic_waves", "shaders/water/caustic_waves.wgsl"),
    ] {
        resolver.add_module(module.parse().expect("a module path"), Cow::Owned(read(path)));
    }
    let options = CompileOptions {
        mangler: ManglerKind::None,
        strip: false,
        validate: false,
        ..CompileOptions::default()
    };
    let wgsl = Compiler::new(options)
        .with_resolver(resolver)
        .compile("main")
        .unwrap_or_else(|e| panic!("cannot build sea_light with WESL:\n{e}"))
        .syntax
        .to_string();
    let out = std::env::var("OUT_DIR").expect("cargo passes OUT_DIR to build.rs");
    std::fs::write(std::path::Path::new(&out).join("sea_light.wgsl"), wgsl).expect("OUT_DIR can be written");
}
