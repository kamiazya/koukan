//! With the feature `gpu`, joins the crate's own shader for light at the bottom of water (`sea_light`) with the table
//! of wavelets, and writes `$OUT_DIR/sea_light.wgsl`.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(feature = "gpu")]
    sea_light();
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
