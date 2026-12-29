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

/// The functions of `koukan-color`: each alone as plain WGSL, and imported from the package by a shader that also takes one
/// from `koukan_art`.
#[test]
fn the_functions_of_koukan_color_validate() {
    use koukan_color::wgsl::{FROM_OKLAB, LINEAR_TO_SRGB, LUMA, OKLAB, SRGB_TO_LINEAR};
    for text in [OKLAB, FROM_OKLAB, LUMA, SRGB_TO_LINEAR, LINEAR_TO_SRGB] {
        validate(text, text);
    }
    let mut local = VirtualResolver::new();
    let main = "import koukan_color::color::{oklab, from_oklab, srgb_to_linear, linear_to_srgb};
import koukan_art::color::luma;
@fragment fn fs(@location(0) c: vec3<f32>) -> @location(0) vec4<f32> {
    let v = srgb_to_linear(c);
    return vec4(linear_to_srgb(from_oklab(oklab(v))), luma(v));
}";
    local.add_module("package::main".parse().unwrap(), main.into());
    let mut packages = PackageResolver::new();
    packages.add_package(&koukan_color::koukan_color::PACKAGE);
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
