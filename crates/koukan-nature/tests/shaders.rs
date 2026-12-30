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

/// The modules of a package: name and text.
#[cfg(all(feature = "wesl", feature = "sky"))]
fn held(package: &wesl_core::StaticPackage) -> Vec<(String, String)> {
    let modules = package.root.submodules.iter();
    let mut held: Vec<_> = modules
        .map(|module| (module.name.to_string(), module.source.to_string()))
        .collect();
    held.sort();
    held
}

/// Links each module of the package `folder` as the root, keeping what nothing calls.
fn package(folder: &str, modules: &[(String, String)], count: usize) {
    assert_eq!(modules.len(), count, "{folder}");
    for (root, _) in modules {
        let mut resolver = VirtualResolver::new();
        for (name, text) in modules {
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

/// The package that users get holds every file of its folder, and nothing else. In the sky, the function of `kasane`
/// takes the place of its import, with the name that the import gives it.
#[cfg(all(feature = "wesl", feature = "sky", feature = "water"))]
#[test]
fn the_packages_hold_every_file() {
    let mut sky = files("shaders/sky");
    for (module, text) in &mut sky {
        let import = format!("import kasane::color::{{luma as {module}_luma}};\n");
        if text.contains(&import) {
            let luma = kasane::wgsl::LUMA.replace("fn luma(", &format!("fn {module}_luma("));
            *text = text.replace(&import, "") + "\n" + &luma;
        }
    }
    for (package, files) in [
        (&koukan_nature::koukan_sky::PACKAGE, sky),
        (&koukan_nature::koukan_water::PACKAGE, files("shaders/water")),
    ] {
        assert!(held(package) == files, "{}", package.root.name);
    }
}

/// Without the package of `kasane`.
#[cfg(all(feature = "wesl", feature = "sky"))]
#[test]
fn every_sky_module_links_and_validates() {
    package("sky", &held(&koukan_nature::koukan_sky::PACKAGE), 19);
}

/// The two modules with a function of `kasane` link next to a `luma` of the program, also with the names left as they are.
#[cfg(all(feature = "wesl", feature = "sky"))]
#[test]
fn the_luminance_has_a_name_of_its_own_in_each_module() {
    let main = "import package::adapt::{adapted};
import package::moon_sky::{moon_sky};
fn luma(c: vec3<f32>) -> f32 { return c.y; }
fn both(c: vec3<f32>) -> f32 { return luma(adapted(c) + moon_sky(c, c, 2.0, 1.0)); }";
    for mangler in [ManglerKind::None, ManglerKind::Escape] {
        let mut resolver = VirtualResolver::new();
        resolver.add_module("package::main".parse().unwrap(), main.into());
        for (name, text) in held(&koukan_nature::koukan_sky::PACKAGE) {
            resolver.add_module(format!("package::{name}").parse().unwrap(), text.into());
        }
        let options = CompileOptions {
            mangler,
            strip: false,
            ..CompileOptions::default()
        };
        let linked = Compiler::new(options).with_resolver(resolver).compile("main");
        validate("main", &linked.unwrap_or_else(|e| panic!("{e}")).syntax.to_string());
    }
}

#[test]
fn every_water_module_links_and_validates() {
    package("water", &files("shaders/water"), 1);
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
