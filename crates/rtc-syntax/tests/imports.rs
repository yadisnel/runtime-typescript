//! The imports of a module (data model `imports`): static imports and re-exports with their specifier, its
//! span, the kind `value` or `type`, and whether they carry `with { type: "json" }`.

use rtc_swc::ast::Module;
use rtc_syntax::imports::ImportKind::{Lazy, Type, Value};
use rtc_syntax::imports::{Import, ImportKind, changes_cache, imports, schedules_jobs, starts_servers};
use rtc_syntax::parse::{FileKind, PARSER_STACK, parse_file};

fn of(src: &'static str) -> Vec<Import> {
    read(src, imports)
}

fn starts(src: &'static str) -> bool {
    read(src, starts_servers)
}

fn read<T: Send + 'static>(src: &'static str, what: fn(&Module) -> T) -> T {
    std::thread::Builder::new()
        .stack_size(PARSER_STACK)
        .spawn(move || {
            let parsed = parse_file(src.as_bytes(), FileKind::Ts);
            assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
            what(&parsed.program.expect("a module"))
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
fn an_import_type_is_of_kind_type_and_keeps_its_place() {
    let src = "let a: import(\"./a\").A;\nexport { b } from \"./b\";\nfunction f(): import(\"./c\").C<import(\"./d\").D> { return a; }\n";
    let found = of(src);
    let listed: Vec<(&str, ImportKind)> = found.iter().map(|i| (i.specifier.as_str(), i.kind)).collect();
    assert_eq!(listed, [("./a", Type), ("./b", Value), ("./c", Type), ("./d", Type)]);
}

#[test]
fn an_import_type_is_found_wherever_a_type_is_written() {
    let places = [
        "type A<T extends HERE> = T;",
        "type A<T = HERE> = T;",
        "type A = `a${HERE}`;",
        "type A<T> = T extends (infer U extends HERE)[] ? U : 0;",
        "type A = <T extends HERE>(value: T) => void;",
        "type A = new <T extends HERE>(value: T) => object;",
        "type A = typeof HERE;",
        "type A = { [K in keyof HERE]: 1 };",
        "interface A<T extends HERE> { a: T }",
        "interface A extends Array<HERE> {}",
        "interface A { m<T extends HERE>(value: T): void }",
        "interface A { <T extends HERE>(value: T): void }",
        "interface A { new <T extends HERE>(value: T): void }",
        "export default interface A<T extends HERE> { a: T }",
        "function f<T extends HERE>(): void {}",
        "function f(this: HERE): void {}",
        "function f(value: unknown): value is HERE { return true; }",
        "const f = <T extends HERE>(value: T): void => {};",
        "class A<T extends HERE> {}",
        "class A extends B<HERE> {}",
        "class A implements B<HERE> {}",
        "class A { m<T extends HERE>(): void {} }",
        "let a = f<HERE>();",
        "let a = new B<HERE>();",
    ];
    for place in places {
        let src: &'static str = place.replace("HERE", "import(\"./a\").A").leak();
        let found = of(src);
        assert_eq!(found.len(), 1, "{place}");
        assert_eq!((found[0].specifier.as_str(), found[0].kind), ("./a", Type), "{place}");
    }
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

#[test]
fn a_call_of_import_is_found_wherever_it_is_and_only_with_a_text() {
    let src = "import a from \"./a\";\nconst f = async (path: string) => {\n  await import((\"./b\"));\n  \
               await import(path);\n  return import(\"./c.json\", { with: { type: \"json\" } });\n};\n";
    let found = of(src);
    let listed: Vec<_> = found.iter().map(|i| (i.specifier.as_str(), i.kind, i.json)).collect();
    assert_eq!(listed, [("./a", Value, false), ("./b", Lazy, false), ("./c.json", Lazy, true)]);
}

#[test]
fn a_module_that_brings_schedule_may_schedule_jobs() {
    let schedules = |src| read(src, schedules_jobs);
    assert!(schedules("import { onStart, schedule as every } from \"rt:http\";\n"));
    assert!(schedules("import * as http from \"rt:http\";\n"));
    assert!(!schedules("import { serve, type schedule } from \"rt:http\";\n"));
    assert!(!starts("import { schedule } from \"rt:http\";\n"));
}

#[test]
fn a_module_that_brings_what_makes_a_result_old_may_change_the_cache() {
    let changes = |src| read(src, changes_cache);
    assert!(changes("import { cached, revalidateTag } from \"rt:cache\";\n"));
    assert!(changes("import { updateTag as update } from \"rt:cache\";\n"));
    assert!(changes("import { revalidatePath } from \"rt:cache\";\n"));
    assert!(!changes("import { cached, cacheTag } from \"rt:cache\";\n"));
    assert!(!changes("import { revalidateTag } from \"rt:http\";\n"));
}

#[test]
fn a_module_that_brings_serve_may_start_servers() {
    for src in [
        "import { serve } from \"rt:http\";\n",
        "import { serve as start } from \"rt:http\";\n",
        "import { \"serve\" as start } from \"rt:http\";\n",
        "import * as http from \"rt:http\";\n",
        "export { router, serve } from \"rt:http\";\n",
        "export { serve as start } from \"rt:http\";\n",
        "export * from \"rt:http\";\n",
        "export * as http from \"rt:http\";\n",
        "const http = () => import(\"rt:http\");\n",
    ] {
        assert!(starts(src), "{src}");
    }
    for src in [
        "import { router as serve } from \"rt:http\";\n",
        "import { type serve } from \"rt:http\";\n",
        "import type * as http from \"rt:http\";\n",
        "import { serve } from \"./serve.ts\";\n",
        "import \"rt:http\";\n",
        "export { router as serve } from \"rt:http\";\n",
        "export { type serve } from \"rt:http\";\n",
        "export type * from \"rt:http\";\n",
        "export * from \"./serve.ts\";\n",
        "const serve = 1;\nexport { serve };\n",
    ] {
        assert!(!starts(src), "{src}");
    }
}
