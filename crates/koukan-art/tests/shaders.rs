//! Every WESL module links with the modules it imports and passes naga's validation (syntax, names and types; not the values
//! it computes).

use std::borrow::Cow;

use naga::valid::{Capabilities, ValidationFlags, Validator};
use wesl::resolver::VirtualResolver;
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
