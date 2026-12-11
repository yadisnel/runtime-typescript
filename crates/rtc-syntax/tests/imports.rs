//! The imports of a module (006 FR-002, data model `imports`): static imports and re-exports with their specifier, its
//! span, the kind `value` or `type`, and whether they carry `with { type: "json" }`.

use rtc_syntax::imports::ImportKind::{Type, Value};
use rtc_syntax::imports::{Import, ImportKind, imports};
use rtc_syntax::parse::{FileKind, PARSER_STACK, parse_file};

fn of(src: &'static str) -> Vec<Import> {
    std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || {
            let parsed = parse_file(src.as_bytes(), FileKind::Ts);
            assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
            imports(&parsed.program.expect("a module"))
        })
        .expect("a thread")
        .join()
        .expect("no panic")
}

#[test]
fn every_static_import_and_re_export_is_listed_in_order() {
    let src = "import a from \"./a\";\nimport \"./side\";\nexport * from \"./all\";\nexport { b } from \"./b\";\nexport { c };\nconst c = 1;\n";
    let found = of(src);
    let specifiers: Vec<&str> = found.iter().map(|i| i.specifier.as_str()).collect();
    assert_eq!(specifiers, ["./a", "./side", "./all", "./b"]);
    assert_eq!((found[0].start, found[0].end), (14, 19), "the span of the specifier with its quotes");
    assert!(found.iter().all(|i| i.kind == Value && !i.json));
}

#[test]
fn type_only_imports_are_of_kind_type() {
    let src = "import type { A } from \"./a\";\nimport { type B, type C } from \"./b\";\nimport { type D, e } from \"./d\";\nexport type { F } from \"./f\";\nexport type * from \"./g\";\nimport {} from \"./h\";\n";
    let kinds: Vec<ImportKind> = of(src).iter().map(|i| i.kind).collect();
    assert_eq!(kinds, [Type, Type, Value, Type, Type, Value]);
}

#[test]
fn the_json_attribute_is_recognized() {
    let src = "import data from \"./d.json\" with { type: \"json\" };\nimport more from \"./m.json\" with { \"type\": \"json\" };\nimport css from \"./s.css\" with { type: \"css\" };\nexport { x } from \"./x.json\" with { type: \"json\" };\nexport * from \"./y.json\" with { kind: \"json\" };\n";
    let json: Vec<bool> = of(src).iter().map(|i| i.json).collect();
    assert_eq!(json, [true, true, false, true, false]);
}

#[test]
fn attributes_that_are_not_a_type_pair_are_not_json() {
    let src = "import a from \"./a.json\" with { type };\nimport b from \"./b.json\" with { [\"type\"]: \"json\" };\nimport c from \"./c.json\" with { type: json };\n";
    let found = std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || {
            let parsed = parse_file(src.as_bytes(), FileKind::Ts);
            parsed.program.map(|module| imports(&module))
        })
        .expect("a thread")
        .join()
        .expect("no panic");
    let found = found.expect("the attributes parse");
    assert_eq!(found.len(), 3);
    assert!(found.iter().all(|i| !i.json), "{found:?}");
}
