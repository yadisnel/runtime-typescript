//! Module hashes (006 FR-014, T015): a module's hash covers its bytes, the interface of the modules it imports and the
//! compiler options, so a change inside a function body changes the module and leaves its importers alone.

use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::hash::{interface_hash, module_hashes};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::Context;

/// The hashes of `src/main.ts` and of `src/b.ts` when `b` holds `b_text`, with the compiler options `options`.
fn hashes(b_text: &str, options: &[u8]) -> ([u8; 32], [u8; 32]) {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/main.ts", b"import { f } from \"./b\";\nconsole.log(f());\n".to_vec());
    provider.insert_file("/p/src/b.ts", b_text.as_bytes().to_vec());
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let options = options.to_vec();
    std::thread::Builder::new()
        .stack_size(rtc_syntax::parse::PARSER_STACK)
        .spawn(move || {
            let graph = build(&provider, &context, &entries(&provider, "/p"));
            assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics);
            let all = module_hashes(&graph, &options);
            let id = |path: &str| graph.modules.iter().position(|m| m.path == path).expect("a module");
            (all[id("src/main.ts")], all[id("src/b.ts")])
        })
        .expect("a thread")
        .join()
        .expect("no panic")
}

const BASE: &str = "export function f(): number { return 1; }\nconst hidden: number = 2;\nconsole.log(hidden);\nexport class C { m(): string { return \"a\"; } constructor() { console.log(1); } }\nexport const n: number = 3;\n";

#[test]
fn an_implementation_change_leaves_importers_alone() {
    let (main, b) = hashes(BASE, b"opts");
    for changed in [
        BASE.replace("return 1;", "return 2;"),
        BASE.replace("return \"a\";", "return \"b\";"),
        BASE.replace("console.log(1);", "console.log(2);"),
        BASE.replace(
            "const hidden: number = 2;\nconsole.log(hidden);",
            "const hidden: number = 5;\nconsole.log(hidden, hidden);",
        ),
        BASE.replace("= 3;", "= 4;"),
        format!("// a comment\n{BASE}"),
    ] {
        let (main2, b2) = hashes(&changed, b"opts");
        assert_eq!(main, main2, "{changed}");
        assert_ne!(b, b2, "{changed}");
    }
}

#[test]
fn an_interface_change_reaches_importers() {
    let (main, _) = hashes(BASE, b"opts");
    for changed in [
        BASE.replace("f(): number", "f(): string"),
        BASE.replace("m(): string", "m(x: number): string"),
        BASE.replace("n: number", "n: bigint"),
        BASE.replace("export function f", "export async function f"),
        format!("{BASE}export type Extra = 1;\n"),
    ] {
        assert_ne!(main, hashes(&changed, b"opts").0, "{changed}");
    }
}

#[test]
fn inferred_types_keep_what_they_are_inferred_from() {
    let inferred = "export function f() { return 1; }\nexport const n = 3;\n";
    let (main, _) = hashes(inferred, b"opts");
    assert_ne!(main, hashes(&inferred.replace("return 1;", "return \"1\";"), b"opts").0);
    assert_ne!(main, hashes(&inferred.replace("= 3;", "= \"3\";"), b"opts").0);
}

#[test]
fn compiler_options_reach_every_module() {
    let (main, b) = hashes(BASE, b"opts");
    let (main2, b2) = hashes(BASE, b"other");
    assert_ne!(main, main2);
    assert_ne!(b, b2);
}

#[test]
fn json_assets_and_declarations_have_interfaces_from_their_bytes() {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/main.ts", b"import d from \"./d.json\" with { type: \"json\" };\nimport l from \"./l.png\";\nimport type { T } from \"./t.d.ts\";\nimport \"./broken\";\nconsole.log(d, l);\n".to_vec());
    provider.insert_file("/p/src/d.json", b"{\"a\": 1}".to_vec());
    provider.insert_file("/p/src/l.png", b"png".to_vec());
    provider.insert_file("/p/src/t.d.ts", b"export type T = 1;\n".to_vec());
    provider.insert_file("/p/src/broken.ts", b"let = ;\n".to_vec());
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    std::thread::Builder::new()
        .stack_size(rtc_syntax::parse::PARSER_STACK)
        .spawn(move || {
            let graph = build(&provider, &context, &entries(&provider, "/p"));
            let by = |path: &str| &graph.modules[graph.modules.iter().position(|m| m.path == path).expect("module")];
            assert_eq!(interface_hash(by("src/l.png")), rt_blake3::hash(b"png"));
            assert_eq!(interface_hash(by("src/broken.ts")), rt_blake3::hash(b"let = ;\n"), "no tree: the bytes");
            assert_ne!(interface_hash(by("src/d.json")), interface_hash(by("src/t.d.ts")));
            assert_eq!(module_hashes(&graph, b"").len(), graph.modules.len());
        })
        .expect("a thread")
        .join()
        .expect("no panic");
}

#[test]
fn defaults_overloads_and_private_methods_reduce_too() {
    let base = "export function f(): number;\nexport function f(x?: number): number { return x ?? 1; }\nexport default class D { x = 1; #p(): number { return 1; } constructor();\nconstructor(y?: number) { console.log(y); } }\nexport interface I { a: number }\n";
    let (main, _) = hashes(base, b"o");
    for changed in [base.replace("return 1; }", "return 2; }"), base.replace("console.log(y);", "")] {
        assert_eq!(main, hashes(&changed, b"o").0, "{changed}");
    }
    let fn_default = "export function f(): number { return 1; }\nexport default function g(): number { return 1; }\n";
    let (main, _) = hashes(fn_default, b"o");
    assert_eq!(main, hashes(&fn_default.replace("{ return 1; }\n", "{ return 3; }\n"), b"o").0);
    let interface_default = "export function f(): number { return 1; }\nexport default interface I { a: number }\n";
    assert_ne!(hashes(interface_default, b"o").0, hashes(&interface_default.replace("a: number", "a: string"), b"o").0);
}
