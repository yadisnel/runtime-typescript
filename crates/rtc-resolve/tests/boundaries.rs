//! The boundaries of the packages on the module graph (059 FR-012 to FR-014): `module::boundary`,
//! `module::package-cycle` and `module::internal`.

use std::collections::{BTreeMap, BTreeSet};

use rtc_resolve::boundaries::{Boundaries, Layer, List, Package, Rule, between_layers, between_packages, check};
use rtc_resolve::codes;
use rtc_resolve::entries::entries;
use rtc_resolve::graph::{Graph, build};
use rtc_resolve::internal::internal;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Dependency, Root};

/// The graph of the project `/w/shop`, whose packages are the folders of `/w`, and each needs all the others.
fn graph(files: &[(&str, &str)]) -> Graph {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/w/{path}"), text.as_bytes().to_vec());
    }
    for module in ["sql", "num"] {
        let text = "/** @internal */\nexport const hidden = 1;\nexport const shown = 1;\n";
        provider.insert_file(&format!("/t/std/{module}/mod.ts"), text.as_bytes().to_vec());
    }
    let folders: BTreeSet<String> =
        files.iter().filter_map(|(path, _)| path.split_once('/')).map(|(folder, _)| folder.to_owned()).collect();
    let dependency = |folder: &String| Dependency {
        folder: format!("/w/{folder}"),
        exports: BTreeMap::new(),
        needs: folders.clone(),
    };
    let dependencies = folders.iter().map(|folder| (folder.clone(), dependency(folder))).collect();
    let (project, toolchain) = ("/w/shop".to_owned(), "/t".to_owned());
    let context = Context { project, toolchain, dependencies, ..Context::default() };
    let thread = std::thread::Builder::new().stack_size(rtc_syntax::parse::PARSER_STACK);
    let built = thread.spawn(move || build(&provider, &context, &entries(&provider, "/w/shop")));
    let graph = built.expect("a thread").join().expect("no panic");
    assert!(graph.diagnostics.is_empty(), "{:?}", graph.diagnostics);
    graph
}

fn texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

fn allow(from: &str, patterns: &[&str]) -> Rule {
    Rule { from: from.to_owned(), list: List::Allow(texts(patterns)), place: "rt.toml:9".to_owned() }
}

fn deny(from: &str, patterns: &[&str]) -> Rule {
    Rule { list: List::Deny(texts(patterns)), ..allow(from, &[]) }
}

/// A package of the workspace with the layers `domain` and `infra` and these rules.
fn package(name: &str, rules: Vec<Rule>) -> (Root, Package) {
    let layer = |name: &str| Layer { name: name.to_owned(), path: format!("src/{name}/**") };
    let root = if name == "shop" { Root::Project } else { Root::Dependency(name.to_owned()) };
    let layers = vec![layer("domain"), layer("infra")];
    (root, Package { name: name.to_owned(), path: Some(format!("modules/{name}")), layers, rules })
}

fn told(graph: &Graph, boundaries: &Boundaries) -> Vec<String> {
    let one = |v: rtc_resolve::boundaries::Violation| {
        let module = &graph.modules[v.index];
        let at = &module.text()[v.start as usize..v.end as usize];
        format!("{} {} {at}: {} [{}]", v.code, module.path, v.message, v.notes.join("; "))
    };
    check(graph, boundaries).into_iter().map(one).collect()
}

const DOMAIN: (&str, &str) =
    ("shop/src/domain/product.ts", "import { shown } from \"rt:sql\";\nexport const p = shown;\n");

#[test]
fn a_layer_imports_what_its_rules_allow() {
    let graph = graph(&[
        ("shop/src/main.ts", "import \"./domain/product\";\nimport \"./domain/price\";\nimport \"./infra/db\";\n"),
        DOMAIN,
        (
            "shop/src/domain/price.ts",
            "import \"rt:num\";\nimport \"./product\";\nimport \"../infra/db\";\nimport \"../loose\";\n",
        ),
        ("shop/src/infra/db.ts", "import \"rt:sql\";\n"),
        ("shop/src/loose.ts", "export {};\n"),
    ]);
    let rules = vec![allow("domain", &["domain", "rt:num"]), deny("*", &["rt:s*"])];
    let boundaries = Boundaries { packages: BTreeMap::from([package("shop", rules)]), ..Boundaries::default() };
    let (only, none) =
        ("[rt.toml:9: `domain` may import only `domain`, `rt:num`]", "[rt.toml:9: `*` may not import `rt:s*`]");
    let mut found = told(&graph, &boundaries);
    found.sort();
    let mut wanted = [
        format!("module::boundary src/domain/price.ts \"../infra/db\": `domain` may not import `infra` {only}"),
        format!("module::boundary src/domain/price.ts \"../loose\": `domain` may not import `src/loose.ts` {only}"),
        format!("module::boundary src/domain/product.ts \"rt:sql\": `domain` may not import `rt:sql` {none}"),
        format!("module::boundary src/domain/product.ts \"rt:sql\": `domain` may not import `rt:sql` {only}"),
        format!("module::boundary src/infra/db.ts \"rt:sql\": `infra` may not import `rt:sql` {none}"),
    ];
    wanted.sort();
    assert_eq!(found, wanted);

    let edges = between_layers(&graph, &boundaries, &Root::Project);
    let edges: Vec<(&str, &str, usize)> = edges.iter().map(|((a, b), n)| (a.as_str(), b.as_str(), *n)).collect();
    let wanted =
        [("domain", "infra", 1), ("domain", "rt:num", 1), ("domain", "rt:sql", 1), ("domain", "src/loose.ts", 1)];
    assert_eq!((&edges[..4], edges[4]), (&wanted[..], ("infra", "rt:sql", 1)));
}

#[test]
fn the_first_layer_that_takes_a_file_has_it() {
    let layer = |name: &str, path: &str| Layer { name: name.to_owned(), path: path.to_owned() };
    let layers = vec![layer("a", "src/a/**"), layer("all", "src/**")];
    let package = Package { layers, ..Package::default() };
    let name = |path| package.layer(path).map(|layer| layer.name.as_str());
    assert_eq!((name("src/a/x.ts"), name("src/x.ts"), name("test/x.ts")), (Some("a"), Some("all"), None));
    assert_eq!(allow("a", &[]).list, List::Allow(Vec::new()));
}

#[test]
fn a_package_of_the_workspace_has_its_rules_by_its_name_or_its_path() {
    let graph = graph(&[
        ("shop/src/main.ts", "import \"catalog\";\nimport \"orders\";\n"),
        ("catalog/src/mod.ts", "import \"orders\";\nimport \"rt:sql\";\n"),
        ("orders/src/mod.ts", "import \"./domain/a\";\n"),
        ("orders/src/domain/a.ts", "import \"rt:sql\";\n"),
    ]);
    let packages =
        [package("shop", vec![]), package("catalog", vec![]), package("orders", vec![deny("domain", &["rt:sql"])])];
    let rules = vec![deny("catalog", &["orders"]), deny("modules/o*", &["rt:*"]), allow("shop", &["modules/*"])];
    let boundaries = Boundaries { packages: packages.into(), rules, ..Boundaries::default() };
    let mut found = told(&graph, &boundaries);
    found.sort();
    assert_eq!(
        found,
        [
            "module::boundary src/domain/a.ts \"rt:sql\": `domain` may not import `rt:sql` [rt.toml:9: `domain` may not import `rt:sql`]",
            "module::boundary src/domain/a.ts \"rt:sql\": `orders` may not import `rt:sql` [rt.toml:9: `modules/o*` may not import `rt:*`]",
            "module::boundary src/mod.ts \"orders\": `catalog` may not import `orders` [rt.toml:9: `catalog` may not import `orders`]",
        ]
    );
    let edges = between_packages(&graph, &boundaries);
    let edges: Vec<(&str, &str)> = edges.keys().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(edges, [("catalog", "orders"), ("shop", "catalog"), ("shop", "orders")]);
}

#[test]
fn packages_that_import_each_other_are_told_once() {
    let graph = graph(&[
        ("shop/src/main.ts", "import \"catalog\";\n"),
        ("shop/src/mod.ts", "export const s = 1;\n"),
        ("catalog/src/mod.ts", "import \"./one\";\n"),
        ("catalog/src/one.ts", "\nimport type { O } from \"orders\";\nexport type C = O;\n"),
        ("orders/src/mod.ts", "import \"shop\";\nexport type O = 1;\n"),
    ]);
    let packages = [package("shop", vec![]), package("catalog", vec![]), package("orders", vec![])];
    let mut boundaries = Boundaries { packages: packages.into(), ..Boundaries::default() };
    let wanted = "module::package-cycle src/one.ts \"orders\": the packages import each other: `catalog` → `orders` → \
                  `shop` → `catalog` [`catalog` imports `orders` in modules/catalog/src/one.ts:2; `orders` imports \
                  `shop` in modules/orders/src/mod.ts:1; `shop` imports `catalog` in modules/shop/src/main.ts:1]";
    assert_eq!(told(&graph, &boundaries), [wanted]);
    boundaries.allows_cycles = true;
    assert_eq!(told(&graph, &boundaries), Vec::<String>::new());
}

const CATALOG: (&str, &str) = (
    "catalog/src/mod.ts",
    "export { hidden as renamed, open, type Inner } from \"./own\";\nexport * from \"./more\";\n/** @internal */\nexport { late } from \"./own\";\n\
     import { hidden } from \"./own\";\nexport { hidden as again };\n/**\n * What.\n * @internal\n */\nexport default function f() {}\n",
);
const OWN: (&str, &str) = (
    "catalog/src/own.ts",
    "/** @internal */\nexport const hidden = 1;\nexport const open = 1;\nexport const late = 1;\n/** @internal */\nexport interface Inner { a: number }\n",
);
const MORE: (&str, &str) =
    ("catalog/src/more.ts", "/** @internal */ function local() {}\nexport { local };\nexport class Shown {}\n");

fn internals(main: &str) -> Vec<String> {
    let graph =
        graph(&[("shop/src/main.ts", main), ("shop/src/all.ts", "export * from \"catalog\";\n"), CATALOG, OWN, MORE]);
    let one = |found: rtc_resolve::graph::GraphDiagnostic| {
        assert_eq!(found.code, codes::INTERNAL);
        let at = &graph.modules[found.index].text()[found.start as usize..found.end as usize];
        format!("{at}: {}", found.message)
    };
    internal(&graph).into_iter().map(one).collect()
}

fn mark(at: &str, name: &str) -> String {
    format!("{at}: `{name}` is marked `@internal`: only `catalog` uses it")
}

#[test]
fn an_internal_export_is_of_its_package() {
    let found =
        internals("import f, { renamed, open, again as x, late, local, Shown, type Inner } from \"catalog\";\n");
    let wanted = [
        mark("f", "default"),
        mark("renamed", "renamed"),
        mark("again as x", "again"),
        mark("late", "late"),
        mark("local", "local"),
        mark("type Inner", "Inner"),
    ];
    assert_eq!(found, wanted);
    assert_eq!(
        internals("import { open, Shown } from \"catalog\";\nexport { open } from \"catalog\";\n"),
        Vec::<String>::new()
    );
}

#[test]
fn an_internal_export_is_found_through_other_forms() {
    let through = "import * as c from \"catalog\";\nexport const a = c.local;\nexport type B = c.Inner;\nexport const d = c.open;\n";
    assert_eq!(internals(through), [mark("local", "local"), mark("Inner", "Inner")]);
    assert_eq!(internals("export { renamed as r } from \"catalog\";\n"), [mark("renamed as r", "renamed")]);
    assert_eq!(internals("import { renamed } from \"./all\";\n"), [mark("renamed", "renamed")]);
    assert_eq!(internals("export type T = import(\"catalog\").Inner;\n"), [mark("Inner", "Inner")]);
    let standard = internals("import { hidden, shown } from \"rt:sql\";\n");
    assert_eq!(standard, ["hidden: `hidden` is marked `@internal`: only the standard library uses it"]);
}
