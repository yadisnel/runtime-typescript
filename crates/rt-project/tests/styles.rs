//! The style sheets that the router gives to the page of each route, with the standard library of the
//! repository.

use std::fs;
use std::path::{Path, PathBuf};

use rt_project::analysis::{Analysis, analyse_script, analyse_with};
use rt_project::assets::Making;
use rt_project::hosted::hosted;
use rt_project::pool::{Threads, deep};
use rt_project::{manifest, project};
use rtc_assets::image::Kept;
use rtc_resolve::provider::MemoryProvider;
use rtc_swc::ast::{Expr, Lit, Pat, VarDeclarator};
use rtc_syntax::walk::{Visit, walk_decl, walk_expr, walk_module};
use rtc_types::{APPLICATION, Library};

const MANIFEST: &str = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";
const GLOBAL: &str = "h1 { top: 1px } h2 { top: 2px } .btn-big { top: 3px } .btn { top: 4px } .late { top: 5px }";
const CARD: &str = ".card { top: 6px } .other { top: 7px } .card p { top: 8px }";

/// No build came before.
struct Nothing;

impl Kept for Nothing {
    fn read(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&self, _: &str, _: &[u8]) {}
}

/// Adds the files of `folder` to `provider`, in the folder `at`.
fn add_files(provider: &mut MemoryProvider, folder: &Path, at: &Path) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let entry = entry.expect("an entry");
        let (path, at) = (entry.path(), at.join(entry.file_name()));
        if path.is_dir() {
            add_files(provider, &path, &at);
        } else {
            provider.insert_file(&at.to_string_lossy(), fs::read(&path).expect("a file"));
        }
    }
}

/// The project of `files` and what reads them.
fn project_of(files: &[(&str, impl AsRef<[u8]>)]) -> (project::Project, MemoryProvider) {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_ref().to_vec());
    }
    let std = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    add_files(&mut provider, &std, &project::toolchain().join("std"));
    let manifest = manifest::read(MANIFEST, 0).expect("a manifest");
    (project::Project { folder: PathBuf::from("/p"), manifest }, provider)
}

/// The project of `files`, made as `making` says.
fn built(files: &[(&str, impl AsRef<[u8]>)], making: Making<'_>) -> Analysis {
    let (project, provider) = project_of(files);
    let analysis = deep(|| analyse_with(&project, &[], (Threads(2), making), &provider).expect("the modules"));
    let found: Vec<&str> = analysis.found.iter().map(|one| one.message.as_str()).collect();
    assert_eq!(found, Vec::<&str>::new());
    analysis
}

/// The texts of each list of style sheets that the router has.
#[derive(Default)]
struct Lists(Vec<Vec<String>>);

impl<'a> Visit<'a> for Lists {
    fn decl(&mut self, decl: &'a rtc_swc::ast::Decl) {
        let rtc_swc::ast::Decl::Var(var) = decl else { return walk_decl(self, decl) };
        let is_own = |one: &&VarDeclarator| matches!(&one.name, Pat::Ident(name) if name.id.sym.starts_with("STYLES$"));
        for value in var.decls.iter().filter(is_own).filter_map(|one| one.init.as_ref()) {
            self.0.push(Vec::new());
            self.expr(value);
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let (Expr::Lit(Lit::Str(text)), Some(list)) = (expr, self.0.last_mut()) {
            list.push(text.value.to_string_lossy().into_owned());
        }
        walk_expr(self, expr);
    }
}

/// Those of the pages of `files`. What the names of the classes and of the files end with is left out.
fn lists(files: &[(&str, impl AsRef<[u8]>)], making: Making<'_>) -> Vec<Vec<String>> {
    lists_of(&built(files, making))
}

fn lists_of(analysis: &Analysis) -> Vec<Vec<String>> {
    let is_router = |name: &str| name == APPLICATION || name.ends_with("/application.tsx");
    let router = analysis.checked.program.modules.iter().find(|module| is_router(&module.name)).expect("a router");
    let mut lists = Lists::default();
    walk_module(&mut lists, &router.ast);
    let sheets = analysis.assets.sheets.values();
    let names: Vec<(String, String)> = sheets
        .flat_map(|sheet| {
            let name = sheet.address.trim_start_matches("/_a/");
            let own = (name.to_owned(), name.split('.').next().unwrap_or_default().to_owned());
            sheet.classes.iter().map(|(own, long)| (long.clone(), own.clone())).chain([own])
        })
        .chain(analysis.assets.fonts.values().map(|address| {
            let name = address.trim_start_matches("/_a/");
            (name.to_owned(), name.split('.').next().unwrap_or_default().to_owned())
        }))
        .collect();
    let plain = |text: String| names.iter().fold(text, |text, (long, own)| text.replace(long, own));
    lists.0.into_iter().map(|list| list.into_iter().map(plain).collect()).collect()
}

const FILES: Making<'static> = Making::Files { kept: &Nothing, cdn: None, is_static: false, is_release: false };

fn link(name: &str) -> String {
    format!("<link rel=\"stylesheet\" href=\"/_a/{name}\">")
}

/// The address of the only module of the browser of `analysis` whose name starts with `stem`.
fn module_of(analysis: &Analysis, stem: &str) -> String {
    let mut all = analysis.assets.outputs.iter().filter(|output| output.name.starts_with(stem));
    let (Some(only), None) = (all.next(), all.next()) else { panic!("one module {stem}") };
    format!("/_a/{}", only.name)
}

/// What a client is told of the modules `stems` before each page of `files`, and what the router says.
fn told_of_modules(files: &[(&str, &str)], stems: &[&str]) -> (String, Vec<Vec<String>>) {
    let analysis = built(files, FILES);
    let told: Vec<String> =
        stems.iter().map(|stem| format!("<{}>; rel=modulepreload", module_of(&analysis, stem))).collect();
    (told.join(", "), lists_of(&analysis))
}

/// What a client is told of the sheet `name` before the page.
fn hint(name: &str) -> String {
    format!("</_a/{name}>; rel=preload; as=style")
}

#[test]
fn a_client_hears_of_the_fonts_of_a_page() {
    let page = "import inter from \"./inter.ttf\";\nimport { Font } from \"rt:ui\";\n\
                export default () => <h1><Font font={inter} />a</h1>;\n";
    let font = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rt-font/tests/fonts/positions.ttf");
    let font = fs::read(font).expect("a font");
    let files: [(&str, &[u8]); 3] = [
        ("src/routes/index.tsx", page.as_bytes()),
        ("src/routes/inter.ttf", &font),
        ("src/routes/plain.tsx", b"export default () => <h2>a</h2>;\n"),
    ];
    let told = "</_a/inter>; rel=preload; as=font; crossorigin".to_owned();
    assert_eq!(lists(&files, FILES), [[told, String::new(), String::new()]]);
}

const COUNTER: &str = "import { island, signal } from \"rt:ui\";\nfunction Counter() {\n  const [n, setN] = signal(0);\n  \
                       return <button type=\"button\" onClick={() => setN(n() + 1)}>{n()}</button>;\n}\n";

#[test]
fn a_client_hears_of_the_modules_of_the_islands_that_load_with_the_page() {
    let now = format!("{COUNTER}export const Now = island(Counter);\n");
    let named = format!("{COUNTER}export const Named = island(Counter, {{ name: \"a\", load: \"load\" }});\n");
    let later = format!("{COUNTER}export const Later = island(Counter, {{ load: \"visible\" }});\n");
    let index = "import { Now } from \"../ui/now.tsx\";\nimport { Named } from \"../ui/named.tsx\";\n\
                 import { Later } from \"../ui/later.tsx\";\n\
                 export default () => <main><Now /><Named /><Later /></main>;\n";
    let files = [
        ("src/routes/index.tsx", index),
        (
            "src/routes/later.tsx",
            "import { Later } from \"../ui/later.tsx\";\nexport default () => <main><Later /></main>;\n",
        ),
        ("src/routes/plain.tsx", "export default () => <h2>a</h2>;\n"),
        ("src/ui/now.tsx", &now),
        ("src/ui/named.tsx", &named),
        ("src/ui/later.tsx", &later),
    ];
    let (told, lists) = told_of_modules(&files, &["rt.", "now.", "named."]);
    assert_eq!(lists, [[told, String::new(), String::new()]]);
}

#[test]
fn a_client_hears_of_the_sheets_before_the_modules() {
    let page =
        format!("{COUNTER}import \"./a.css\";\nexport const Now = island(Counter);\nexport default () => <Now />;\n");
    let files = [("src/routes/index.tsx", &*page), ("src/routes/a.css", "button { top: 0 }")];
    let (told, lists) = told_of_modules(&files, &["rt.", "index."]);
    assert_eq!(lists, [[hint("a"), told, "button{top:0}".to_owned(), String::new(), link("a")]]);
}

#[test]
fn a_client_does_not_hear_of_an_island_that_is_a_part_of_another() {
    let inner = format!("{COUNTER}export const Inner = island(Counter);\n");
    let outer = "import { island } from \"rt:ui\";\nimport { Inner } from \"./inner.tsx\";\n\
                 const Box = () => <div><Inner /></div>;\nexport const Outer = island(Box);\n";
    let page = "import { Outer } from \"../ui/outer.tsx\";\nexport default () => <Outer />;\n";
    let files = [("src/routes/index.tsx", page), ("src/ui/outer.tsx", outer), ("src/ui/inner.tsx", &inner)];
    let (told, lists) = told_of_modules(&files, &["rt.", "outer."]);
    assert_eq!(lists, [[told, String::new(), String::new()]]);
}

#[test]
fn a_page_has_the_rules_that_its_components_can_match() {
    let page = "import styles from \"./card.module.css\";\nimport \"./global.css\";\nimport { Title } from \"../ui/title.tsx\";\n\
                export default function Page({ ctx }: { ctx: { url: URL } }) {\n  \
                const size = ctx.url.pathname;\n  \
                return <main class={`x btn-${size}`}><Title /><p class={styles.card}>a</p></main>;\n}\n";
    let lists = lists(
        &[
            ("src/routes/index.tsx", page),
            ("src/ui/title.tsx", "export const Title = () => <h1 class=\"late\">a</h1>;\n"),
            ("src/routes/global.css", GLOBAL),
            ("src/routes/card.module.css", CARD),
        ],
        FILES,
    );
    let card = ".card{top:6px}.card p{top:8px}".to_owned();
    let global = "h1{top:1px}.btn-big{top:3px}.late{top:5px}".to_owned();
    assert_eq!(lists, [[hint("card"), hint("global"), card, global, String::new(), link("card") + &link("global")]]);
}

#[test]
fn the_sheets_of_the_layout_go_first_and_each_page_has_its_own() {
    let layout = "import type { JSX } from \"rt:ui\";\nimport \"./a.css\";\n\
                  export default ({ children }: { children: JSX.Element }) => <html><body>{children}</body></html>;\n";
    let page = "import \"./b.css\";\nexport default () => <h1>a</h1>;\n";
    let lists = lists(
        &[
            ("src/routes/_layout.tsx", layout),
            ("src/routes/a.css", "body { top: 0 } h1 { top: 1px }"),
            ("src/routes/b.css", "h1 { top: 2px } h2 { top: 3px }"),
            ("src/routes/index.tsx", page),
            ("src/routes/plain.tsx", "export default () => <h2>a</h2>;\n"),
            ("src/routes/same.tsx", "export default () => <h2>b</h2>;\n"),
        ],
        FILES,
    );
    let [first, second] = &lists[..] else { panic!("{lists:?}") };
    let links = link("a") + &link("b");
    let of_index = [&*hint("a"), &hint("b"), "body{top:0}h1{top:1px}", "h1{top:2px}", "", &links].map(str::to_owned);
    let of_others = [&*hint("a"), "body{top:0}", "", &link("a")].map(str::to_owned);
    assert!((*first == of_index && *second == of_others) || (*first == of_others && *second == of_index), "{lists:?}");
}

#[test]
fn a_page_with_any_html_waits_for_its_sheets() {
    let page = "import { unsafeHTML } from \"rt:ui\";\nimport \"./a.css\";\n\
                export default ({ ctx }: { ctx: { url: URL } }) => <p>{unsafeHTML(ctx.url.search)}</p>;\n";
    let files = [("src/routes/index.tsx", page), ("src/routes/a.css", "h1 { top: 0 }")];
    assert_eq!(lists(&files, FILES), [[hint("a"), link("a"), String::new()]]);
}

/// The browser that a test opens asks for the files that the server gives, by the same addresses.
#[test]
fn the_pages_of_the_tests_have_the_sheets_that_they_have_in_the_server() {
    const MAIN: &str = ".rt/test/main.ts";
    let layout = "import type { JSX } from \"rt:ui\";\nimport \"./a.css\";\n\
                  export default ({ children }: { children: JSX.Element }) => <html><body>{children}</body></html>;\n";
    let now = format!("{COUNTER}import \"./b.css\";\nexport const Now = island(Counter);\n");
    let page = "import { Now } from \"../ui/now.tsx\";\nexport default () => <Now />;\n";
    let files = [
        ("src/routes/_layout.tsx", layout),
        ("src/routes/a.css", "body { top: 0 } h1 { top: 1px }"),
        ("src/routes/index.tsx", page),
        ("src/routes/plain.tsx", "export default () => <h1>a</h1>;\n"),
        ("src/ui/b.css", "button { top: 2px } h2 { top: 3px }"),
        ("src/ui/now.tsx", &now),
    ];
    let (project, mut provider) = project_of(&files);
    let application = hosted(&project, "../../", Threads(2), &provider).expect("a project").expect("an application");
    provider.insert_file("/p/.rt/test/application.tsx", application.into_bytes());
    provider.insert_file(&format!("/p/{MAIN}"), b"import \"./application.tsx\";\n".to_vec());
    let making = (Threads(2), FILES);
    let of_tests = deep(|| analyse_script(&project, MAIN.to_owned(), making, &provider).expect("a project"));
    assert!(of_tests.found.is_empty(), "{:?}", of_tests.found);
    let lists = lists_of(&built(&files, FILES));
    assert!(lists.len() > 1 && lists.iter().flatten().any(|text| text.contains("modulepreload")), "{lists:?}");
    assert_eq!(lists_of(&of_tests), lists);
}

#[test]
fn a_page_waits_for_its_sheets_under_rt_dev() {
    let page = "import \"./a.css\";\nexport default () => <h1>a</h1>;\n";
    let files = [("src/routes/index.tsx", page), ("src/routes/a.css", "h1 { top: 0 }")];
    assert_eq!(
        lists(&files, Making::Whole { kept: &Nothing, library: &Library::default() }),
        [[hint("a"), link("a"), String::new()]]
    );
    assert_eq!(lists(&files, Making::Types), Vec::<Vec<String>>::new());
}

#[test]
fn a_sheet_whose_names_go_elsewhere_has_all_of_them() {
    let rest = "export const own = 1;\n";
    let uses = [
        (
            "import styles from \"./card.module.css\";\nconst all = { styles };\n\
          export default () => <b class={all.styles.card}>a</b>;\n",
            rest,
        ),
        (
            "import { styles } from \"../ui/rest.ts\";\nexport default () => <b class={styles.card}>a</b>;\n",
            "import styles from \"../routes/card.module.css\";\nexport { styles };\n",
        ),
        (
            "import { styles } from \"../ui/rest.ts\";\nexport default () => <b class={styles.card}>a</b>;\n",
            "export { default as styles } from \"../routes/card.module.css\";\n",
        ),
    ];
    for (page, rest) in uses {
        let files = [("src/routes/index.tsx", page), ("src/ui/rest.ts", rest), ("src/routes/card.module.css", CARD)];
        let lists = lists(&files, FILES);
        assert_eq!(lists[0][1], ".card{top:6px}.other{top:7px}", "{page}");
    }
}

#[test]
fn a_text_of_a_sheet_does_not_end_the_style() {
    let page = "import \"./a.css\";\nexport default () => <p>{\"some <i>text</i>\"}</p>;\n";
    let files =
        [("src/routes/index.tsx", page), ("src/routes/a.css", "p::before { content: \"</style>\" } i { top: 0 }")];
    assert_eq!(lists(&files, FILES)[0][1], "p::before{content:\"<\\/style>\"}i{top:0}");
}
