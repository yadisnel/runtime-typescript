//! The module graph: reachability from the entry points, ECMAScript post-order, cycles
//! and `module::tdz-certain`.

use rtc_resolve::codes;
use rtc_resolve::entries::entries;
use rtc_resolve::graph::{Graph, build};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Root};

fn graph(files: &[(&str, &str)]) -> Graph {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    std::thread::Builder::new()
        .stack_size(rtc_syntax::parse::PARSER_STACK)
        .spawn(move || build(&provider, &context, &entries(&provider, "/p")))
        .expect("a thread")
        .join()
        .expect("no panic")
}

fn paths(g: &Graph, ids: &[usize]) -> Vec<String> {
    ids.iter().map(|&id| g.modules[id].path.clone()).collect()
}

#[test]
fn a_module_with_elements_imports_the_runtime_of_jsx_when_there_is_one() {
    let page = ("src/routes/index.tsx", "export default () => <p>a</p>;\n");
    let without = graph(&[page]);
    assert!(without.diagnostics.is_empty(), "{:?}", without.diagnostics);
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/routes/index.tsx", page.1.as_bytes().to_vec());
    provider.insert_file("/t/std/ui/mod.ts", b"export {};\n".to_vec());
    provider.insert_file("/t/std/ui/jsx-runtime.ts", b"export {};\n".to_vec());
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let with = build(&provider, &context, &entries(&provider, "/p"));
    assert!(with.diagnostics.is_empty(), "{:?}", with.diagnostics);
    assert!(with.modules.iter().any(|module| module.path == "ui/jsx-runtime.ts"));
}

#[test]
fn the_modules_of_rt_are_those_of_the_project_when_it_is_the_library() {
    let mut provider = MemoryProvider::default();
    for path in ["ui/mod.ts", "ui/jsx-runtime.ts"] {
        provider.insert_file(&format!("/t/std/{path}"), b"export {};\n".to_vec());
    }
    provider.insert_file("/t/std/ui/a.tsx", b"import \"./jsx-runtime.ts\";\nexport const a = <p>a</p>;\n".to_vec());
    provider.insert_file("/t/std/src/main.ts", b"import \"../ui/a.tsx\";\n".to_vec());
    let context =
        Context { project: "/t/std".to_owned(), toolchain: "/t".to_owned(), is_std: true, ..Context::default() };
    let graph = build(&provider, &context, &entries(&provider, "/t/std"));
    assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics);
    let all: Vec<usize> = (0..graph.modules.len()).collect();
    assert_eq!(paths(&graph, &all), ["src/main.ts", "ui/a.tsx", "ui/jsx-runtime.ts"]);
}

#[test]
fn an_application_imports_what_its_settings_ask_for() {
    let imported = |path: &str, text: &str, of_application: &[&'static str]| {
        let mut provider = MemoryProvider::default();
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
        for path in ["metrics/mod.ts", "trace/mod.ts", "trace/report.ts"] {
            provider.insert_file(&format!("/t/std/{path}"), b"export {};\n".to_vec());
        }
        let (project, toolchain, of_application) = ("/p".to_owned(), "/t".to_owned(), of_application.to_vec());
        let graph = build(
            &provider,
            &Context { project, toolchain, of_application, ..Context::default() },
            &entries(&provider, "/p"),
        );
        assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics);
        ["metrics/mod.ts", "trace/report.ts"].map(|path| graph.modules.iter().any(|module| module.path == path))
    };
    let all = ["rt:metrics", "rt:trace/report"];
    let served = "export default { fetch: () => new Response() };\n";
    assert_eq!(imported("src/main.ts", served, &all[..1]), [true, false]);
    assert_eq!(imported("src/main.ts", served, &all[1..]), [false, true]);
    assert_eq!(imported("src/main.ts", served, &[]), [false, false]);
    let route = "export const GET = () => new Response();\n";
    assert_eq!(imported("src/routes/index.ts", route, &all), [true, true]);
    assert_eq!(imported("src/main.ts", "console.log(1);\n", &all), [false, false]);
}

/// The modules of the library in the program that begins at `src/main.ts` with this text, which serves nothing.
fn of_the_library(main: &str) -> Vec<String> {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/main.ts", main.as_bytes().to_vec());
    for path in ["metrics/mod.ts", "http/mod.ts", "http/jobs_database.ts", "cache/mod.ts", "cache/redis.ts"] {
        provider.insert_file(&format!("/t/std/{path}"), b"export {};\n".to_vec());
    }
    let of_application = vec!["rt:metrics", "rt:cache/redis", "rt:http/jobs_database"];
    let context =
        Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), of_application, ..Context::default() };
    let graph = build(&provider, &context, &entries(&provider, "/p"));
    assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics);
    let library = graph.order.iter().map(|&at| &graph.modules[at]).filter(|module| module.root != Root::Project);
    library.map(|module| module.path.clone()).collect()
}

#[test]
fn a_module_with_scheduled_jobs_imports_who_says_which_process_does_them() {
    let scheduled = of_the_library("import { schedule } from \"rt:http\";\nconsole.log(schedule);\n");
    assert_eq!(scheduled, ["http/jobs_database.ts", "http/mod.ts"], "a script and a test have it too, before the job");
    let other = of_the_library("import { onStart } from \"rt:http\";\nconsole.log(onStart);\n");
    assert_eq!(other, ["http/mod.ts"]);
}

#[test]
fn a_module_that_changes_the_cache_imports_who_else_hears_of_it() {
    let changes = of_the_library("import { revalidateTag } from \"rt:cache\";\nconsole.log(revalidateTag);\n");
    assert_eq!(changes, ["cache/redis.ts", "cache/mod.ts"]);
    let other = of_the_library("import { cached } from \"rt:cache\";\nconsole.log(cached);\n");
    assert_eq!(other, ["cache/mod.ts"]);
}

#[test]
fn a_module_that_the_settings_ask_for_and_is_not_there_is_an_error() {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/p/src/main.ts", b"export default { fetch: () => new Response() };\n".to_vec());
    let of_application = vec!["rt:cache/other"];
    let context =
        Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), of_application, ..Context::default() };
    let graph = build(&provider, &context, &entries(&provider, "/p"));
    let codes: Vec<&str> = graph.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    assert_eq!(codes, [codes::UNKNOWN_STD]);
}

#[test]
fn only_reachable_modules_are_in_the_graph() {
    let g = graph(&[
        ("src/main.ts", "import { a } from \"./a\";\nimport type { T } from \"./types\";\nconsole.log(a);\n"),
        ("src/a.ts", "export const a = 1;\n"),
        ("src/types.ts", "export type T = number;\n"),
        ("src/unused.ts", "export const u = 2;\n"),
        ("src/routes/index.tsx", "import { a } from \"../a\";\nexport default () => a;\n"),
    ]);
    assert!(g.diagnostics.is_empty(), "{:?}", g.diagnostics);
    let mut all: Vec<&str> = g.modules.iter().map(|m| m.path.as_str()).collect();
    all.sort_unstable();
    assert_eq!(all, ["src/a.ts", "src/main.ts", "src/routes/index.tsx", "src/types.ts"]);
    assert_eq!(paths(&g, &g.order), ["src/a.ts", "src/main.ts", "src/routes/index.tsx"], "types do not run");
}

#[test]
fn modules_initialize_in_post_order_and_cycles_are_found() {
    let g = graph(&[
        ("src/main.ts", "import \"./a\";\nimport \"./c\";\n"),
        ("src/a.ts", "import \"./b\";\nexport function fa() {}\n"),
        ("src/b.ts", "import \"./a\";\nexport function fb() {}\n"),
        ("src/c.ts", "export const c = 1;\n"),
    ]);
    assert!(g.diagnostics.is_empty(), "{:?}", g.diagnostics);
    assert_eq!(paths(&g, &g.order), ["src/b.ts", "src/a.ts", "src/c.ts", "src/main.ts"]);
    assert_eq!(g.cycles.len(), 1);
    let mut cycle = paths(&g, &g.cycles[0]);
    cycle.sort();
    assert_eq!(cycle, ["src/a.ts", "src/b.ts"]);
}

#[test]
fn a_certain_read_before_initialization_is_reported() {
    let g = graph(&[
        ("src/main.ts", "import \"./a\";\n"),
        (
            "src/a.ts",
            "import { b } from \"./b\";\nexport const a = 1;\nexport function f() {}\nexport var v = 3;\nexport class A {}\nexport const usesB = () => b;\n",
        ),
        (
            "src/b.ts",
            "import { a, f, v, A } from \"./a\";\nimport * as ns from \"./a\";\nexport const b = a + 1;\nf();\nconsole.log(v, ns.a);\nif (b) { a; }\nconst later = () => a;\nconst maybe = b > 0 ? a : 0;\nclass K extends A {}\n",
        ),
    ]);
    let tdz: Vec<String> = g
        .diagnostics
        .iter()
        .filter(|d| d.code == codes::TDZ_CERTAIN)
        .map(|d| format!("{} {}", d.module, d.message.split('`').nth(1).unwrap_or_default()))
        .collect();
    // b.ts runs first in the cycle main → a → b → a, so its top level reads a.ts before a.ts has run.
    assert_eq!(tdz, ["src/b.ts a", "src/b.ts a", "src/b.ts A"], "{:?}", g.diagnostics);
}

#[test]
fn an_import_of_types_before_the_others_does_not_hide_a_certain_read() {
    let g = graph(&[
        ("src/main.ts", "import \"./a\";\n"),
        ("src/a.ts", "import { b } from \"./b\";\nexport const a = 1;\nexport const usesB = () => b;\n"),
        ("src/b.ts", "type T = import(\"./t\").T;\nimport { a } from \"./a\";\nexport const b: T = a + 1;\n"),
        ("src/t.ts", "export type T = number;\n"),
    ]);
    assert_eq!(tdz_names(&g), ["a"], "{:?}", g.diagnostics);
}

#[test]
fn syntax_and_resolution_errors_are_reported_with_their_module() {
    let g = graph(&[
        ("src/main.ts", "import { x } from \"./missing\";\nimport \"./broken\";\n"),
        ("src/broken.ts", "let = ;\n"),
    ]);
    let codes_found: Vec<(&str, &str)> = g.diagnostics.iter().map(|d| (d.code, d.module.as_str())).collect();
    assert!(codes_found.contains(&(codes::NOT_FOUND, "src/main.ts")), "{codes_found:?}");
    assert!(codes_found.iter().any(|(c, m)| c.starts_with("syntax::") && *m == "src/broken.ts"), "{codes_found:?}");
    let missing = g.diagnostics.iter().find(|d| d.code == codes::NOT_FOUND).expect("not found");
    assert_eq!((missing.start, missing.end), (18, 29), "the span of the specifier");
}

#[test]
fn json_assets_and_declarations_join_without_running() {
    let g = graph(&[
        (
            "src/main.ts",
            "import data from \"./d.json\" with { type: \"json\" };\nimport logo from \"./logo.png\";\nimport type { T } from \"./t.d.ts\";\nconsole.log(data, logo);\n",
        ),
        ("src/d.json", "{\"a\": 1}"),
        ("src/logo.png", "png"),
        ("src/t.d.ts", "export type T = 1;\n"),
    ]);
    assert!(g.diagnostics.is_empty(), "{:?}", g.diagnostics);
    assert_eq!(g.modules.len(), 4);
    assert_eq!(paths(&g, &g.order), ["src/d.json", "src/logo.png", "src/main.ts"]);
}

/// The exported names of the `module::tdz-certain` reports of a graph, in order.
fn tdz_names(g: &Graph) -> Vec<String> {
    g.diagnostics
        .iter()
        .filter(|d| d.code == codes::TDZ_CERTAIN)
        .map(|d| d.message.split('`').nth(1).unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn every_form_of_a_certain_read_is_found() {
    let a = "import \"./b\";\nexport default 1;\nexport function f() {}\nexport class A {}\nlet l = 1;\nconst c2 = 2;\nvar vv = 3;\nfunction ff() {}\nexport { l as ll, c2, vv, ff };\nexport const [d1] = [1];\nexport * from \"./other\";\n";
    let b = "import def, { A, ll, c2, vv, ff, f } from \"./a\";\nimport * as ns from \"./a\";\nconst o = { [ll]: c2, ...{ q: vv }, short: 1, def };\nclass K { static s = A; [c2] = 1; m() { return ll; } }\nconst t = `${ll}`;\ntag`${c2}`;\nnew A();\n(ll as number);\nll!;\n(c2 satisfies number);\nawait ff;\nconst z = ns.default;\nns[\"ll\"];\nconst opt = ll?.x;\nf?.();\nconst s = (c2, vv);\nexport default ll;\n";
    let g = graph(&[
        ("src/main.ts", "import \"./a\";\n"),
        ("src/a.ts", a),
        ("src/b.ts", b),
        ("src/other.ts", "export const other = 1;\n"),
    ]);
    assert_eq!(
        tdz_names(&g),
        ["ll", "c2", "default", "A", "c2", "ll", "c2", "A", "ll", "ll", "c2", "default", "ll", "c2", "ll"],
        "{:?}",
        g.diagnostics
    );
}

#[test]
fn reads_of_modules_that_already_ran_are_fine() {
    let g = graph(&[
        ("src/main.ts", "import { b } from \"./b\";\nconst x = b;\nexport default class C {}\nexport { x };\n"),
        ("src/b.ts", "export const b = 1;\nconst local = 2;\nexport { local as renamed, missing };\n"),
    ]);
    assert!(tdz_names(&g).is_empty(), "{:?}", g.diagnostics);
}

#[test]
fn an_entry_that_another_entry_imports_runs_once() {
    let g = graph(&[
        ("src/main.ts", "import \"./routes/index\";\n"),
        ("src/routes/index.tsx", "export default () => 1;\n"),
        ("src/self.server.ts", "import \"./self.server\";\nexport const s = 1;\n"),
    ]);
    assert_eq!(g.entries.len(), 3);
    assert_eq!(paths(&g, &g.order), ["src/routes/index.tsx", "src/main.ts", "src/self.server.ts"]);
    assert_eq!(paths(&g, &g.cycles[0]), ["src/self.server.ts"], "a module that imports itself");
}

#[test]
fn defaults_wrappers_and_failed_imports_are_read_as_they_run() {
    let a = "import \"./b\";\nexport class A {}\nlet l = 1;\nconst c2 = 2;\nfunction ff() {}\nexport { l as ll, c2, ff };\nexport { other } from \"./other\";\n";
    let b = "import { A, ll, c2, ff } from \"./a\";\nimport { gone } from \"./missing\";\nimport { s } from \"./b\";\nimport df from \"./df\";\nimport dc from \"./dc\";\nexport { x } from \"./other\";\nexport const s = 1;\nexport default class DK extends A {}\nfunction g() {}\nconst om = { m() {}, get x() { return 1; } };\nconst u = -ll;\nlet x2;\nconst asg = (x2 = c2);\nconst cnd = c2 ? 1 : 2;\nconst oc = ff?.();\nconst k2 = c2 as const;\nconst k3 = <number>ll;\nconst k4 = A<number>;\nconst mm = (om as any)[ll];\n(om as any).y;\nconst lz = ll && c2;\nimport(\"./other\");\nclass S { static s2; }\ngone;\ns;\ndf;\ndc;\n";
    let g = graph(&[
        ("src/main.ts", "import \"./a\";\n"),
        ("src/a.ts", a),
        ("src/b.ts", b),
        ("src/other.ts", "export const other = 1;\nexport const x = 2;\n"),
        ("src/df.ts", "import \"./b\";\nexport default function () {}\n"),
        ("src/dc.ts", "import \"./b\";\nexport default class {}\n"),
    ]);
    // df.ts and dc.ts import b.ts inside the cycle, so they run before it and its reads of them are fine.
    assert_eq!(tdz_names(&g), ["A", "ll", "c2", "c2", "c2", "ll", "A", "ll", "ll"], "{:?}", g.diagnostics);
}

#[test]
fn reads_of_types_and_of_names_nobody_exports_are_not_reported() {
    let g = graph(&[
        ("src/main.ts", "import \"./a\";\n"),
        ("src/a.ts", "import \"./b\";\nexport type TT = number;\nexport const real = 1;\nexport { notDeclared };\n"),
        (
            "src/b.ts",
            "import type { TT } from \"./a\";\nimport { notDeclared, real } from \"./a\";\nimport type { Only } from \"./types-only\";\nTT;\nnotDeclared;\nOnly;\nreal;\n",
        ),
        ("src/types-only.ts", "export type Only = 1;\n"),
    ]);
    assert_eq!(tdz_names(&g), ["real"], "{:?}", g.diagnostics);
}

#[test]
fn a_call_of_asset_is_an_import_of_the_file_in_the_folder_of_the_assets() {
    let main = "import { asset as at } from \"rt:ui\";\nexport const all = [at(\"robots.txt\"), at(\n  `docs/a.json`,\n), $0];\n\
        const $0 = 1;\nexport const after = 2;\n";
    let g = graph(&[("src/main.ts", main), ("assets/robots.txt", "all"), ("assets/docs/a.json", "{}")]);
    let found: Vec<&str> =
        g.diagnostics.iter().map(|one| one.code).filter(|code| *code != codes::UNKNOWN_STD).collect();
    assert!(found.is_empty(), "{:?}", g.diagnostics);
    let targets: Vec<(&str, u32)> = g.modules[0]
        .imports
        .iter()
        .filter_map(|edge| Some((g.modules[edge.target?].path.as_str(), edge.start)))
        .collect();
    let place = |text: &str| u32::try_from(main.find(text).expect("it is there")).expect("a short text");
    assert_eq!(targets, [("assets/./robots.txt", place("\"robots")), ("assets/./docs/a.json", place("`docs"))]);
    assert!(rtc_resolve::assets::is_named(targets[0].0) && !rtc_resolve::assets::is_named("assets/robots.txt"));
    assert_eq!(g.modules[0].text(), main);
}

#[test]
fn a_call_of_asset_names_a_file_that_the_build_can_find() {
    let of_call = |call: &str| {
        let main = format!("import {{ asset }} from \"rt:ui\";\nconst name = \"a.txt\";\nexport const one = {call};\n");
        let g = graph(&[("src/main.ts", &main), ("assets/a.txt", ""), ("assets/b/c.txt", ""), ("secret.txt", "")]);
        let found = g.diagnostics.iter().find(|one| one.code != codes::UNKNOWN_STD);
        found.map(|one| (one.code, main[one.start as usize..one.end as usize].to_owned()))
    };
    assert_eq!(of_call("asset(\"a.txt\")"), None);
    assert_eq!(of_call("asset(\"b/c.txt\")"), None);
    for given in ["name", "`${name}`", "\"../secret.txt\"", "\"/a.txt\"", "\"\"", "\"./a.txt\"", "\"b//c.txt\""] {
        assert_eq!(of_call(&format!("asset({given})")), Some((codes::ASSET_PATH, given.to_owned())), "{given}");
    }
    for given in ["\"none.txt\"", "\"b\"", "\"A.txt\""] {
        assert_eq!(of_call(&format!("asset({given})")), Some((codes::NOT_FOUND, given.to_owned())), "{given}");
    }
    let other = graph(&[("src/main.ts", "import file from \"asset:a.txt\";\n"), ("assets/a.txt", "")]);
    assert_eq!(other.diagnostics[0].code, codes::UNSUPPORTED_SCHEME);
}

#[test]
fn a_file_of_asset_is_not_a_link_out_of_the_project() {
    let of_link = |target: &str| {
        let main = "import { asset } from \"rt:ui\";\nexport const one = asset(\"a.txt\");\n";
        let mut provider = MemoryProvider::default();
        provider.insert_file("/p/src/main.ts", main.as_bytes().to_vec());
        provider.insert_file("/p/texts/a.txt", b"inside".to_vec());
        provider.insert_file("/home/key.txt", b"outside".to_vec());
        provider.insert_link("/p/assets/a.txt", target);
        let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
        let graph = build(&provider, &context, &entries(&provider, "/p"));
        graph.diagnostics.iter().map(|one| one.code).find(|code| *code != codes::UNKNOWN_STD)
    };
    assert_eq!(of_link("../texts/a.txt"), None);
    assert_eq!(of_link("/home/key.txt"), Some(codes::OUTSIDE_PROJECT));
}
