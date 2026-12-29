//! Every WESL module links with the modules it imports and passes naga's validation (syntax, names and types; not the values
//! it computes).

use std::borrow::Cow;

use naga::valid::{Capabilities, ValidationFlags, Validator};
use wesl::resolver::{PackageResolver, Router, VirtualResolver};
use wesl::{CompileOptions, Compiler, ManglerKind};

fn validate(name: &str, wgsl: &str) {
    let module = naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(wgsl)));
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(wgsl)));
}

/// The modules of the package: name and text.
fn modules() -> Vec<(&'static str, &'static str)> {
    let found: Vec<_> = koukan_art::koukan_art::PACKAGE
        .root
        .submodules
        .iter()
        .map(|module| (module.name, module.source))
        .collect();
    let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/wesl")).unwrap();
    assert_eq!(found.len(), files.count());
    found
}

/// Each module has the text of its own file, and none imports from `kasane`: `color` holds those functions itself.
#[test]
fn every_module_has_the_text_of_its_file() {
    for (name, text) in modules() {
        assert!(!text.contains("import kasane::"), "{name}");
        if name != "color" {
            let file = format!("{}/shaders/wesl/{name}.wgsl", env!("CARGO_MANIFEST_DIR"));
            assert!(text == std::fs::read_to_string(file).unwrap(), "{name}");
        }
    }
}

/// A shader can import from the package of `kasane` and also from `koukan_art`, which has some of the same functions.
#[test]
fn a_shader_can_take_kasane_and_koukan_art() {
    let mut local = VirtualResolver::new();
    let main = "import kasane::color::{oklab, from_oklab, srgb_to_linear, linear_to_srgb};
import koukan_art::color::luma;
@fragment fn fs(@location(0) c: vec3<f32>) -> @location(0) vec4<f32> {
    let v = srgb_to_linear(c);
    return vec4(linear_to_srgb(from_oklab(oklab(v))), luma(v));
}";
    local.add_module("package::main".parse().unwrap(), main.into());
    let mut packages = PackageResolver::new();
    packages.add_package(&kasane::kasane::PACKAGE);
    packages.add_package(&koukan_art::koukan_art::PACKAGE);
    let mut resolver = Router::new();
    resolver.mount_fallback_resolver(packages);
    resolver.mount_resolver("package".parse().unwrap(), local);
    let linked = Compiler::new(CompileOptions::default())
        .with_resolver(resolver)
        .compile_module(&"package::main".parse().unwrap())
        .unwrap_or_else(|e| panic!("{e}"));
    validate("main", &linked.syntax.to_string());
}

/// Links each module as the root, keeping what nothing calls.
#[test]
fn every_module_links_and_validates() {
    let modules = modules();
    for (root, _) in &modules {
        let mut resolver = VirtualResolver::new();
        for (name, text) in &modules {
            resolver.add_module(format!("package::{name}").parse().unwrap(), Cow::Borrowed(*text));
        }
        let options = CompileOptions {
            mangler: ManglerKind::Escape,
            strip: false,
            ..CompileOptions::default()
        };
        let wgsl = Compiler::new(options)
            .with_resolver(resolver)
            .compile(root)
            .unwrap_or_else(|e| panic!("{root}: {e}"))
            .syntax
            .to_string();
        validate(root, &wgsl);
    }
}
