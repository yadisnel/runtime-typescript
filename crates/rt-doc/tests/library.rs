//! The documentation of the standard library: what a program can name, and nothing else (062 FR-002, FR-007).

use std::path::Path;

use rt_doc::package::{Item, ModuleDoc, Package};
use rt_doc::shown::Shown;
use rt_project::project::Project;

fn library() -> Package {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    Package::of(&Project::find(&folder, None).expect("the project of the library"), false)
}

fn module<'p>(package: &'p Package, name: &str) -> Option<&'p ModuleDoc> {
    package.modules.iter().find(|module| module.name == name)
}

fn item<'m>(module: &'m ModuleDoc, name: &str) -> Option<&'m Item> {
    module.items.iter().find(|item| item.name == name)
}

/// The values that a module of the library has without an example.
fn without_example(module: &ModuleDoc) -> Vec<String> {
    let is_bare = |item: &&Item| {
        let is_value = !["interface ", "type ", "export "].iter().any(|kind| item.signature.starts_with(kind));
        item.from.is_none() && is_value && item.comment.examples.is_empty()
    };
    module.items.iter().filter(is_bare).map(|item| format!("{} {}", module.name, item.name)).collect()
}

#[test]
fn the_library_shows_what_a_program_can_name() {
    let package = library();
    for name in ["rt:web/native", "rt:web/texts", "rt:ui/page", "rt:test/runner", "rt:ffi"] {
        assert!(module(&package, name).is_none(), "{name} is only for the library");
    }
    let headers = module(&package, "rt:web/headers").expect("the headers");
    let names: Vec<&str> = headers.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["Headers"]);
    assert!(headers.items[0].members.iter().any(|member| member.own_name() == "append"));
    let http = module(&package, "rt:http").expect("rt:http");
    let context = item(http, "Ctx").expect("the context");
    assert_eq!(context.from, None, "no program imports the module that declares it");
    let own = |item: &Item| item.own_name().ends_with('$');
    let kept = package.modules.iter().flat_map(|module| &module.items).find(|item| item.members.iter().any(own));
    assert!(kept.is_none(), "{:?} shows what the library keeps for itself", kept.map(|item| &item.name));
}

#[test]
fn every_symbol_of_the_library_says_what_it_is() {
    let wrong = library().warnings;
    assert!(wrong.is_empty(), "{} comments to write:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_module_of_the_library_says_what_it_has() {
    let package = library();
    let is_wrong = |module: &&ModuleDoc| {
        let cites = module.text.contains(" (0");
        cites || module.text.is_empty() || module.text.starts_with(&format!("`{}`", module.name))
    };
    let wrong: Vec<&str> = package.modules.iter().filter(is_wrong).map(|module| module.name.as_str()).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn every_value_of_the_library_has_an_example() {
    let bare: Vec<String> = library().modules.iter().flat_map(without_example).collect();
    assert!(bare.is_empty(), "{} values have no example:\n{}", bare.len(), bare.join("\n"));
}

#[test]
fn every_type_of_the_library_is_in_an_example() {
    let package = library();
    let shown = Shown::of(&package);
    let mut bare = Vec::new();
    for module in &package.modules {
        let own = module.items.iter().filter(|item| item.from.is_none() && item.comment.examples.is_empty());
        let unseen = own.filter(|item| shown.example_of(module, item).is_none());
        bare.extend(unseen.map(|item| format!("{} {}", module.name, item.name)));
    }
    assert!(bare.is_empty(), "{} types are in no example:\n{}", bare.len(), bare.join("\n"));
}
