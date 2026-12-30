//! With the feature `gpu`, joins the crate's own shader for light at the bottom of water (`sea_light`) with the table
//! of wavelets, and writes `$OUT_DIR/sea_light.wgsl`. With `sky` and `wesl`, writes the modules of the package
//! `koukan_sky` to `$OUT_DIR/sky`, with the luminance of `kasane` in them.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(feature = "gpu")]
    sea_light();
    #[cfg(all(feature = "sky", feature = "wesl"))]
    sky();
}

/// Copies the shaders of the sky, with the function of `kasane` in place of its import, so that a program can link
/// `koukan_sky` without a second package. Each shader gives the function a name of its own, so that the names do not
/// meet in a program that is linked without changing them.
#[cfg(all(feature = "sky", feature = "wesl"))]
fn sky() {
    /// The start of the one line that stands for a function of `kasane`. The name and `};` follow.
    const IMPORT: &str = "import kasane::color::{luma as ";
    println!("cargo::rerun-if-changed=shaders/sky");
    let out = std::env::var("OUT_DIR").expect("cargo passes OUT_DIR to build.rs") + "/sky";
    std::fs::create_dir_all(&out).expect("OUT_DIR can be written");
    for file in std::fs::read_dir("shaders/sky").expect("shaders/sky can be read") {
        let file = file.expect("shaders/sky can be read");
        let mut shader = std::fs::read_to_string(file.path()).expect("the shader can be read");
        if let Some((before, rest)) = shader.split_once(IMPORT) {
            let (name, after) = rest
                .split_once("};\n")
                .expect("a line starts with IMPORT and ends with `};`");
            let luma = kasane::wgsl::LUMA
                .strip_prefix("fn luma(")
                .expect("LUMA is the function `luma`");
            // At the end, because WESL wants the other imports first
            shader = format!("{before}{after}\nfn {name}({luma}");
        }
        assert!(
            !shader.contains("import kasane::"),
            "an import of kasane differs from IMPORT"
        );
        std::fs::write(format!("{out}/{}", file.file_name().display()), shader).expect("OUT_DIR can be written");
    }
}

/// Appends the table of wavelets, as plain WGSL, in place of the import. WGSL does not need a declaration before its
/// use, and the names stay, so that constants can be read by name.
#[cfg(feature = "gpu")]
fn sea_light() {
    /// The one import of the shader: both constants of the table.
    const IMPORT: &str = "import package::caustic_waves::{CAUSTIC_TILE, CAUSTIC_WAVES};\n";
    let read = |path: &str| {
        println!("cargo::rerun-if-changed={path}");
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
    };
    let shader = read("src/water/gpu/sea_light.wgsl");
    let shader = shader
        .strip_prefix(IMPORT)
        .expect("sea_light.wgsl starts with its import");
    let waves = read("shaders/water/caustic_waves.wgsl").replace("public ", "");
    let out = std::env::var("OUT_DIR").expect("cargo passes OUT_DIR to build.rs");
    std::fs::write(format!("{out}/sea_light.wgsl"), format!("{shader}\n{waves}")).expect("OUT_DIR can be written");
}
