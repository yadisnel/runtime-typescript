//! The messages of `rt:i18n` in the islands: each one gets the texts that its code uses, in the language of its page.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rt_project::analysis::Analysis;
use rtc_diag::Code;
use rtc_resolve::provider::MemoryProvider;
use xtask::strict_suite::node_of_tests;

use crate::{built_with, found, module, root};

const SETTINGS: &str = "[i18n]\nlocales = [\"en\", \"es\", \"fr\"]\ndefault = \"en\"\n";
const TEXTS: &str = "import { defineMessages } from \"rt:i18n\";\n\
    const es = { cart: { items: \"{n, plural, one {# cosa} other {# cosas}}\" }, buy: \"Comprar\",\n\
    \x20 day: \"El {at, date, long}\" };\n\
    export const texts = defineMessages(\n\
    \x20 { cart: { items: \"{n, plural, one {# thing} other {# things}}\" }, buy: \"Buy\",\n\
    \x20   day: \"On {at, date, long}\", page: \"Only the server says it\" },\n\
    \x20 { es, fr: { buy: \"Acheter\" } },\n);\n";
const IMPORTS: &str = "import { useT } from \"rt:i18n\";\nimport { island, type JSX } from \"rt:ui\";\n\
    import { texts } from \"./texts.ts\";\n";
/// Loads the islands of a page, whose elements have only what `hydrate` asks for, and says what they print.
const RUNNER: &str = "const [runtime, ...islands] = process.argv.slice(2);\n\
    const nodes = islands.map((island) => {\n\
    \x20 const [file, name, texts] = island.split('#');\n\
    \x20 const has = { 'data-i': `./${file}#${name}`, 'data-t': texts };\n\
    \x20 return Object.assign(new EventTarget(), {\n\
    \x20   firstChild: null, getAttribute: (key) => has[key] ?? null, setAttribute() {}, querySelectorAll: () => [],\n\
    \x20 });\n});\n\
    globalThis.document = Object.assign(new EventTarget(), {\n\
    \x20 readyState: 'complete', querySelectorAll: (all) => all === 'rt-island' ? nodes : [],\n});\n\
    globalThis.reportError = (error) => console.log(String(error));\n\
    await import(`./${runtime}`);\n";

/// The project whose `src/page.tsx`, after the imports, is `text`, with the messages of `src/texts.ts`.
fn project(texts: &str, text: &str, is_release: bool) -> Analysis {
    let mut provider = MemoryProvider::default();
    let main = b"import \"./page.tsx\";\nexport default { fetch: () => new Response(\"\") };\n".to_vec();
    provider.insert_file("/p/src/main.ts", main);
    provider.insert_file("/p/src/texts.ts", texts.as_bytes().to_vec());
    provider.insert_file("/p/src/page.tsx", format!("{IMPORTS}{text}").into_bytes());
    built_with(SETTINGS, provider, is_release)
}

fn errors(analysis: &Analysis) -> Vec<(&str, &str)> {
    found(analysis).into_iter().filter(|(code, _)| *code != Code::I18nMissingKey.name()).collect()
}

/// What the call of the island `name` says of where its code and its texts are, without the runtime.
fn places(analysis: &Analysis, name: &str) -> Vec<String> {
    let modules = &analysis.checked.program.modules;
    let page = modules.iter().find(|module| module.name.ends_with("page.tsx")).expect("the page");
    let written = page.ast.body.iter().map(|item| format!("{item:?}"));
    let end = format!("#{name}");
    let texts = written.flat_map(|item| item.split('"').map(str::to_owned).collect::<Vec<_>>());
    let is_its = |text: &String| text.starts_with("/_a/") && format!("{text}#").contains(&format!("{end}#"));
    let place = texts.into_iter().find(is_its);
    place.expect("the place of the island").split('#').skip(1).map(str::to_owned).collect()
}

/// The files with the texts of the island `name` by their language, and what each one has.
fn texts(analysis: &Analysis, name: &str) -> BTreeMap<String, String> {
    let places = places(analysis, name);
    let [_, _, base, others @ ..] = places.as_slice() else { return BTreeMap::new() };
    let others = others.chunks(2).map(|pair| (pair[0].clone(), &pair[1]));
    let read = |address: &String| {
        let output = analysis.assets.outputs.iter().find(|output| Some(&*output.name) == address.strip_prefix("/_a/"));
        output.map_or_else(String::new, |output| String::from_utf8(output.plain.clone()).expect("a text"))
    };
    [(String::new(), base)].into_iter().chain(others).map(|(locale, address)| (locale, read(address))).collect()
}

const ISLANDS: &str = "function Cart(props: { n: number }): JSX.Element {\n\
    \x20 const t = useT(texts);\n  return <p>{t(\"cart.items\", { n: props.n })}</p>;\n}\n\
    export const LiveCart = island(Cart);\n\
    export const LiveBuy = island(() => <p>{useT(texts)(\"buy\")}</p>);\n\
    export const Page = (): JSX.Element => <main title={useT(texts)(\"page\")}><LiveCart n={1} /><LiveBuy /></main>;\n";

#[test]
fn an_island_has_only_the_texts_that_it_uses_in_each_language() {
    let analysis = project(TEXTS, ISLANDS, true);
    assert_eq!(errors(&analysis), []);
    let (cart, buy) = (texts(&analysis, "LiveCart"), texts(&analysis, "LiveBuy"));
    assert_eq!(cart.keys().chain(buy.keys()).collect::<Vec<_>>(), ["", "es", "fr", "", "es", "fr"]);
    let shown = |island: &BTreeMap<String, String>, locale: &str, has: &[&str], lacks: &[&str]| {
        let text = &island[locale];
        assert!(has.iter().all(|part| text.contains(part)), "{text}");
        assert!(lacks.iter().all(|part| !text.contains(part)), "{text}");
    };
    shown(&cart, "", &["things"], &["cosas", "Buy", "On {", "Only"]);
    shown(&cart, "es", &["cosas"], &["things", "Comprar"]);
    shown(&cart, "fr", &["things"], &["cosas", "Acheter"]);
    shown(&buy, "", &["Buy"], &["things", "Comprar"]);
    shown(&buy, "es", &["Comprar"], &["Buy", "cosas"]);
    shown(&buy, "fr", &["Acheter"], &["Buy"]);
    for name in ["page.", "texts."] {
        let mut all = analysis.assets.outputs.iter().filter(|output| output.name.starts_with(name));
        let code = all.find(|output| output.name.split('.').count() == 3).expect("the code");
        let code = String::from_utf8_lossy(&code.plain);
        assert!(!["things", "cosas", "Comprar", "\"Buy\"", "Only"].iter().any(|text| code.contains(text)), "{code}");
    }
}

#[test]
fn messages_that_go_where_nobody_sees_have_every_text() {
    let any = "function said(t: (key: \"buy\" | \"page\") => string): string { return t(\"buy\"); }\n\
        export const Passed = island(() => { const t = useT(texts); return <p>{said(t)}</p>; });\n\
        export const Every = island(() => <p>{[texts].map((one) => one.t(\"buy\", {}, \"es\")).join()}</p>);\n\
        export const Asks = island(() => <p>{texts.has(\"cart.items\", \"fr\") ? \"a\" : \"b\"}</p>);\n\
        export const Plain = island(() => <p>nothing</p>);\n";
    let analysis = project(TEXTS, any, true);
    assert_eq!(errors(&analysis), []);
    let passed = &texts(&analysis, "Passed")["es"];
    let has = |island: &str, texts: &[&str]| texts.iter().all(|text| island.contains(text));
    assert!(has(passed, &["Comprar", "cosas", "Only"]) && !passed.contains("Buy"), "{passed}");
    let every = &texts(&analysis, "Every")[""];
    assert!(has(every, &["Comprar", "Acheter", "Buy", "Only"]), "{every}");
    let asks = &texts(&analysis, "Asks")["es"];
    assert!(has(asks, &["fr:{}", "cosas", "things"]), "{asks}");
    assert_eq!(texts(&analysis, "Plain"), BTreeMap::new());
}

#[test]
fn a_tree_that_only_the_program_knows_goes_in_its_module() {
    let open = "import { defineMessages } from \"rt:i18n\";\nconst more = (): { buy: string } => ({ buy: \"Buy\" });\n\
        export const texts = defineMessages({ ...more(), day: \"Day\" }, { es: { buy: \"Comprar\" } });\n";
    let analysis = project(open, "export const A = island(() => <p>{useT(texts)(\"buy\")}</p>);\n", true);
    assert_eq!(errors(&analysis), []);
    let code = module(&analysis, "texts.");
    assert!(code.contains("Buy") && code.contains("Comprar"), "{code}");
    assert_eq!(places(&analysis, "A").last().map(String::as_str), Some(""), "it asks for the language of the page");
}

#[test]
fn what_the_browser_does_not_have_is_an_error_where_it_is_imported() {
    let text = "import type { Ctx } from \"rt:http\";\nimport { setLocale } from \"rt:i18n\";\n\
        import * as ui from \"rt:ui\";\n\
        export const A = island(() => {\n  void ui.renderToString(<p />);\n\
        \x20 const all = [(ctx: Ctx): void => setLocale(ctx, \"es\")];\n  return <p>{all.length}</p>;\n});\n";
    let analysis = project(TEXTS, text, true);
    let expected = ["renderToString", "setLocale"].map(|name| {
        let message = format!("An island cannot use `{name}`, which has no code for the browser.");
        (Code::UiNotInBrowser.name().to_owned(), message)
    });
    let mut all: Vec<(String, String)> =
        errors(&analysis).into_iter().map(|(code, message)| (code.to_owned(), message.to_owned())).collect();
    all.sort_unstable();
    assert_eq!(all, expected);
}

#[test]
fn an_island_writes_its_texts_in_the_language_of_its_page() {
    let text = "export const Says = island(() => {\n  const t = useT(texts);\n\
        \x20 console.log(t(\"cart.items\", { n: 1 }), t(\"cart.items\", { n: 2500 }),\n\
        \x20   t(\"day\", { at: new Date(0) }));\n\
        \x20 console.log(texts.t(\"buy\"), texts.t(\"buy\", {}, \"fr-CA\"), texts.has(\"page\", \"es\"));\n\
        \x20 return null;\n});\n";
    for is_release in [false, true] {
        let analysis = project(TEXTS, text, is_release);
        assert_eq!(errors(&analysis), []);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("islands-messages-{is_release}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("a folder");
        for output in &analysis.assets.outputs {
            fs::write(folder.join(&output.name), &output.plain).expect("a file");
        }
        fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
        fs::write(folder.join("run.mjs"), RUNNER).expect("the runner");
        let places = places(&analysis, "Says");
        let file = |address: &str| address.trim_start_matches("/_a/").to_owned();
        let island = |language: &str, address: &str| {
            format!("{}#{}#{language} ./{}", file(&places[0]), places[1], file(address))
        };
        let runtime = analysis.assets.outputs.iter().find(|output| output.name.starts_with("rt."));
        let runtime = &runtime.expect("the runtime").name;
        let mut run = Command::new(node_of_tests(&root()).expect("Node.js"));
        let spanish = places.iter().position(|place| place == "es").map(|at| &places[at + 1]).expect("its file");
        run.arg(folder.join("run.mjs")).arg(runtime).env("TZ", "UTC");
        let ran = run.arg(island("es-MX", spanish)).arg(island("en-US", &places[2])).output().expect("Node.js runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
        let lines = [
            "1 cosa 2,500 cosas El 1 de enero de 1970",
            "Buy Acheter false",
            "1 thing 2,500 things On January 1, 1970",
            "Buy Acheter false",
        ];
        assert_eq!(String::from_utf8_lossy(&ran.stdout).lines().collect::<Vec<_>>(), lines);
    }
}
