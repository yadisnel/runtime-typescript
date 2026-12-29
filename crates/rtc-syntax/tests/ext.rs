//! The extensions of 006 FR-001, FR-002 and FR-009.

use rtc_syntax::ext::{ModuleKind, UNSUPPORTED_EXTENSION, check_import, classify};
use rtc_syntax::parse::FileKind;

#[test]
fn every_extension_has_its_kind() {
    let cases = [
        ("src/a.ts", ModuleKind::Source(FileKind::Ts)),
        ("src/a.mts", ModuleKind::Source(FileKind::Ts)),
        ("src/A.TS", ModuleKind::Source(FileKind::Ts)),
        ("src/a.tsx", ModuleKind::Source(FileKind::Tsx)),
        ("types/a.d.ts", ModuleKind::Source(FileKind::Dts)),
        ("types/a.d.mts", ModuleKind::Source(FileKind::Dts)),
        ("data/a.json", ModuleKind::Json),
        ("a.png", ModuleKind::Asset),
        ("a.module.css", ModuleKind::Asset),
        ("fonts/a.woff2", ModuleKind::Asset),
        ("fonts/a.woff", ModuleKind::Asset),
        ("a.md", ModuleKind::Asset),
        ("a.js", ModuleKind::Unsupported),
        ("a.jsx", ModuleKind::Unsupported),
        ("a.cjs", ModuleKind::Unsupported),
        ("a.mjs", ModuleKind::Unsupported),
        ("Makefile", ModuleKind::Unsupported),
        ("a.exe", ModuleKind::Unsupported),
    ];
    for (path, kind) in cases {
        assert_eq!(classify(path), kind, "{path}");
    }
}

#[test]
fn imports_of_javascript_and_of_json_without_the_attribute_are_refused() {
    assert_eq!(check_import("./a.ts", false), Ok(ModuleKind::Source(FileKind::Ts)));
    assert_eq!(check_import("./logo.svg", false), Ok(ModuleKind::Asset));
    assert_eq!(check_import("./data.json", true), Ok(ModuleKind::Json));
    for (path, json, why) in [
        ("./a.js", false, "JavaScript"),
        ("./a.mjs", false, "JavaScript"),
        ("./data.json", false, "with { type: \"json\" }"),
        ("./a.ts", true, "only a .json file"),
        ("./a.exe", false, "cannot be imported"),
    ] {
        let error = check_import(path, json).expect_err(path);
        assert_eq!(error.code, UNSUPPORTED_EXTENSION);
        assert!(error.message.contains(why), "{path}: {}", error.message);
    }
}
