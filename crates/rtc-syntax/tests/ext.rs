//! The extensions of 006 FR-001, FR-002 and FR-009.

use rtc_syntax::ext::{ModuleKind, classify};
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
