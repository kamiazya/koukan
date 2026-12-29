//! Every shader file links with the modules it imports and passes naga's validation (syntax, names and types; not
//! the values it computes).

use std::borrow::Cow;
use std::path::Path;

use naga::valid::{Capabilities, ValidationFlags, Validator};
use wesl::resolver::VirtualResolver;
use wesl::{CompileOptions, Compiler, ManglerKind};

fn validate(name: &str, wgsl: &str) {
    let module = naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(wgsl)));
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(wgsl)));
}

/// The WGSL files directly in `folder`: module name and text.
fn files(folder: &str) -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut found: Vec<(String, String)> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            assert_eq!(path.extension().unwrap(), "wgsl", "{}", path.display());
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    found.sort();
    found
}

/// Links each module of the package in `folder` as the root, keeping what nothing calls.
fn package(folder: &str, count: usize) {
    let modules = files(folder);
    assert_eq!(modules.len(), count, "{folder}");
    for (root, _) in &modules {
        let mut resolver = VirtualResolver::new();
        for (name, text) in &modules {
            resolver.add_module(
                format!("package::{name}").parse().unwrap(),
                Cow::Borrowed(text.as_str()),
            );
        }
        let options = CompileOptions {
            mangler: ManglerKind::Escape,
            strip: false,
            ..CompileOptions::default()
        };
        let wgsl = Compiler::new(options)
            .with_resolver(resolver)
            .compile(root)
            .unwrap_or_else(|e| panic!("{folder}/{root}: {e}"))
            .syntax
            .to_string();
        validate(&format!("{folder}/{root}"), &wgsl);
    }
}

/// The package that users get holds every file of its folder, and nothing else.
#[cfg(all(feature = "wesl", feature = "sky", feature = "water"))]
#[test]
fn the_packages_hold_every_file() {
    for (package, folder) in [
        (&koukan_nature::koukan_sky::PACKAGE, "shaders/sky"),
        (&koukan_nature::koukan_water::PACKAGE, "shaders/water"),
    ] {
        let mut held: Vec<(String, String)> = package
            .root
            .submodules
            .iter()
            .map(|module| (module.name.to_string(), module.source.to_string()))
            .collect();
        held.sort();
        assert!(held == files(folder), "{folder}");
    }
}

#[test]
fn every_sky_module_links_and_validates() {
    package("shaders/sky", 19);
}

#[test]
fn every_water_module_links_and_validates() {
    package("shaders/water", 1);
}

#[test]
fn every_plain_module_validates() {
    let modules = files("shaders/plain");
    assert_eq!(modules.len(), 2);
    for (name, wgsl) in modules {
        validate(&name, &wgsl);
    }
}

#[cfg(feature = "gpu")]
#[test]
fn the_shaders_of_the_gpu_grid_validate() {
    use koukan_nature::water::gpu;
    validate("water", gpu::SHADER);
    validate("floor_light", gpu::floor_light::SHADER);
    validate("sea_light", gpu::sea_light::SHADER);
}
