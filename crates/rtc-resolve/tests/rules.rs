//! The messages, rewrites and edge cases of the rules of `contracts/resolution.md` (006 FR-005 to FR-009).

use std::collections::BTreeMap;

use rtc_resolve::codes;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Dependency, ModuleRef, ResolveError, Root, Target, TargetKind, resolve};

fn setup() -> (MemoryProvider, Context) {
    let mut p = MemoryProvider::default();
    for file in [
        "/t/std/sql/mod.ts",
        "/t/std/sql/pool.ts",
        "/t/std/sql/native.ts",
        "/t/std/sql/parts/row.ts",
        "/t/std/sql/README.md",
        "/t/std/lang/array.ts",
        "/t/std/http/mod.ts",
        "/t/std/rtx/ai/mod.ts",
    ] {
        p.insert_file(file, Vec::new());
    }
    p.insert_dir("/t/std/empty");
    for file in [
        "/p/src/main.ts",
        "/p/src/util.ts",
        "/p/src/Deep/x.ts",
        "/p/src/folder.ts/inner.ts",
        "/d/pagos/types/index.d.ts",
        "/d/pagos/src/mod.ts",
    ] {
        p.insert_file(file, Vec::new());
    }
    let exports = BTreeMap::from([
        (".".to_owned(), "./src/mod.ts".to_owned()),
        ("./types".to_owned(), "types/index.d.ts".to_owned()),
        ("./gone".to_owned(), "src/gone.ts".to_owned()),
    ]);
    let mut context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let pagos = Dependency { folder: "/d/pagos".to_owned(), exports, ..Dependency::default() };
    context.dependencies.insert("pagos".to_owned(), pagos);
    context.crates.insert("miniaturas".to_owned());
    (p, context)
}

fn main_module() -> ModuleRef {
    ModuleRef { root: Root::Project, path: "src/main.ts".to_owned() }
}

fn err(specifier: &str) -> ResolveError {
    let (p, c) = setup();
    resolve(&p, &c, &main_module(), specifier, false).expect_err(specifier)
}

fn ok(specifier: &str) -> Target {
    let (p, c) = setup();
    resolve(&p, &c, &main_module(), specifier, false).expect(specifier)
}

#[test]
fn std_errors_list_what_exists() {
    let e = err("rt:nope");
    assert_eq!(e.code, codes::UNKNOWN_STD);
    assert!(e.message.contains("there are http, sql"), "{}", e.message);
    let bare = Context { toolchain: "/none".to_owned(), ..setup().1 };
    let e = resolve(&setup().0, &bare, &main_module(), "rt:sql", false).expect_err("an empty toolchain");
    assert!(e.message.ends_with("; there are none"), "{}", e.message);
    let e = err("rt:sql/nope");
    assert!(e.message.contains("there are pool"), "{}", e.message);
    assert_eq!(err("rt:empty").code, codes::UNKNOWN_STD, "a folder without mod.ts");
    assert_eq!(err("rt:rtx").code, codes::UNKNOWN_STD, "rtx is not a module of rt:");
    assert_eq!(ok("rt:sql/pool").path, "sql/pool.ts");
}

#[test]
fn the_library_as_a_project_imports_its_own_modules() {
    let (p, mut c) = setup();
    let from = ModuleRef { root: Root::Project, path: "http/mod.ts".to_owned() };
    let root = |c: &Context| resolve(&p, c, &from, "rt:sql/pool", false).expect("a submodule").root;
    assert_eq!(root(&c), Root::Std);
    c.project = "/t/std".to_owned();
    assert_eq!(root(&c), Root::Project);
}

#[test]
fn what_a_module_keeps_for_itself_is_no_submodule() {
    for own in ["rt:sql/native", "rt:sql/parts/row", "rt:sql/parts", "rt:sql/mod"] {
        let e = err(own);
        assert_eq!(e.code, codes::UNKNOWN_STD, "{own}");
        assert!(e.message.ends_with("there are pool"), "{}", e.message);
    }
    assert_eq!(err("rt:lang/array").code, codes::UNKNOWN_STD, "the language core is no module");
    let (p, c) = setup();
    let from = ModuleRef { root: Root::Std, path: "sql/mod.ts".to_owned() };
    for (specifier, path) in [("./native.ts", "sql/native.ts"), ("./parts/row.ts", "sql/parts/row.ts")] {
        assert_eq!(resolve(&p, &c, &from, specifier, false).expect(specifier).path, path);
    }
}

#[test]
fn rtx_modules_need_the_feature_and_have_no_submodules() {
    let (p, mut c) = setup();
    let e = resolve(&p, &c, &main_module(), "rtx:ai", false).expect_err("disabled");
    assert_eq!(e.code, codes::RTX_DISABLED);
    assert!(e.message.contains("[features] rtx = true"));
    c.rtx = true;
    let t = resolve(&p, &c, &main_module(), "rtx:ai", false).expect("enabled");
    assert_eq!((t.root, t.path.as_str()), (Root::Std, "rtx/ai/mod.ts"));
    assert_eq!(resolve(&p, &c, &main_module(), "rtx:ai/x", false).expect_err("sub").code, codes::UNKNOWN_STD);
}

#[test]
fn crates_need_rt_toml_and_their_declarations() {
    let e = err("crate:otra");
    assert_eq!((e.code, e.rewrite.as_deref()), (codes::NOT_DECLARED, Some("rt add --crate otra")));
    let e = err("crate:miniaturas");
    assert_eq!(e.code, codes::NOT_FOUND);
    assert!(e.message.contains("rt check"), "{}", e.message);
}

#[test]
fn packages_name_their_exports_and_rewrites() {
    let e = err("fechas");
    assert_eq!((e.code, e.rewrite.as_deref()), (codes::NOT_DECLARED, Some("rt add fechas")));
    let e = err("pagos/client");
    assert_eq!(e.code, codes::NOT_EXPORTED);
    assert_eq!(e.message, "`pagos/client` is not an export of `pagos`, which exports `.`, `./gone`, `./types`");
    assert!(err("pagos/typos").message.ends_with("; did you mean `pagos/types`?"));
    let t = ok("pagos/types");
    assert_eq!((t.kind, t.path.as_str()), (TargetKind::Declaration, "types/index.d.ts"));
    assert_eq!(ok("pagos").path, "src/mod.ts");
    assert_eq!(err("pagos/gone").code, codes::NOT_FOUND, "an export whose file is missing");
    for bad in ["/abs/x.ts", "@", "@scope", "@/x", "a//b"] {
        let e = err(bad);
        assert!(e.code == codes::NOT_FOUND || e.code == codes::NOT_DECLARED, "{bad}: {e:?}");
    }
    assert_eq!(err("/abs/x.ts").code, codes::NOT_FOUND);
}

#[test]
fn a_package_imports_only_what_its_own_manifest_names() {
    let (p, mut c) = setup();
    let zonas = Dependency { folder: "/d/pagos".to_owned(), ..Dependency::default() };
    c.dependencies.insert("zonas".to_owned(), zonas);
    c.hidden.insert("zonas".to_owned());
    let e = resolve(&p, &c, &main_module(), "zonas", false).expect_err("only pagos needs it");
    assert_eq!((e.code, e.message.as_str()), (codes::NOT_DECLARED, "`zonas` is not a dependency of rt.toml"));
    let from = ModuleRef { root: Root::Dependency("pagos".to_owned()), path: "src/mod.ts".to_owned() };
    let e = resolve(&p, &c, &from, "zonas", false).expect_err("pagos does not say it");
    assert_eq!(e.message, "`zonas` is not a dependency of the rt.toml of `pagos`");
    c.dependencies.get_mut("pagos").expect("pagos").needs.insert("zonas".to_owned());
    assert_eq!(resolve(&p, &c, &from, "zonas", false).expect("named").root, Root::Dependency("zonas".to_owned()));
}

#[test]
fn a_package_that_nobody_has_downloaded_says_so() {
    let (p, mut c) = setup();
    c.missing.insert("fechas".to_owned());
    let e = resolve(&p, &c, &main_module(), "fechas", false).expect_err("not here");
    assert_eq!(e.code, codes::NOT_FOUND);
    assert_eq!(e.message, "`fechas` is in rt.toml, and this machine does not have it: `rt check` downloads it");
}

#[test]
fn a_package_that_needs_the_project_gets_its_modules() {
    let (p, mut c) = setup();
    let exports = BTreeMap::from([(".".to_owned(), "src/util.ts".to_owned())]);
    let app = Dependency { folder: "/p".to_owned(), exports, ..Dependency::default() };
    c.dependencies.insert("app".to_owned(), app);
    c.dependencies.get_mut("pagos").expect("pagos").needs.insert("app".to_owned());
    let from = ModuleRef { root: Root::Dependency("pagos".to_owned()), path: "src/mod.ts".to_owned() };
    let t = resolve(&p, &c, &from, "app", false).expect("the project");
    assert_eq!((t.root, t.path.as_str()), (Root::Project, "src/util.ts"));
}

#[test]
fn relative_errors_name_the_files() {
    let e = err("./nope");
    assert!(
        e.message.contains("none of src/nope.ts, src/nope.tsx, src/nope/index.ts, src/nope/index.tsx exists"),
        "{}",
        e.message
    );
    let e = err("./deep/x");
    assert_eq!(e.code, codes::CASE_MISMATCH);
    assert!(e.message.contains("src/Deep/x.ts"), "{}", e.message);
    assert_eq!(err("./util.ts/x").code, codes::NOT_FOUND, "a file used as a folder");
    assert_eq!(err("./folder.ts").code, codes::NOT_FOUND, "a folder named like a file");
    let e = err("../SRC/util");
    assert_eq!(e.code, codes::CASE_MISMATCH);
    assert!(e.message.contains("file src/util.ts"), "{}", e.message);
    assert_eq!(err("../../up").code, codes::OUTSIDE_PROJECT);
    let e = err("./a.cjs");
    assert_eq!(e.code, codes::UNSUPPORTED_EXTENSION);
    assert!(e.message.contains("JavaScript"));
}

#[test]
fn a_module_of_an_unknown_root_is_not_declared() {
    let (p, c) = setup();
    let from = ModuleRef { root: Root::Dependency("ghost".to_owned()), path: "src/mod.ts".to_owned() };
    assert_eq!(resolve(&p, &c, &from, "./x", false).expect_err("ghost").code, codes::NOT_DECLARED);
}

#[test]
fn a_root_folder_that_does_not_exist_resolves_nothing() {
    let (p, mut c) = setup();
    c.project = "/missing".to_owned();
    assert_eq!(resolve(&p, &c, &main_module(), "./util", false).expect_err("missing").code, codes::NOT_FOUND);
}
