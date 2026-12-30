//! Where a `Script` with `beforeInteractive` can be (068 FR-007).

use rtc_resolve::codes;
use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::Context;
use rtc_resolve::scripts::misplaced;

/// The texts that are reported in a project whose only file is `path`, with `source` in it.
fn reported(path: &str, source: &str) -> Vec<String> {
    let mut provider = MemoryProvider::default();
    provider.insert_file("/t/std/ui/mod.ts", b"export const Script = 1;\n".to_vec());
    provider.insert_file(&format!("/p/{path}"), source.as_bytes().to_vec());
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let thread = std::thread::Builder::new().stack_size(rtc_syntax::parse::PARSER_STACK);
    let built = thread.spawn(move || build(&provider, &context, &entries(&provider, "/p")));
    let graph = built.expect("a thread").join().expect("no panic");
    let found = misplaced(&graph);
    assert!(found.iter().all(|one| one.code == codes::UI_SCRIPT_PLACE && one.module == path), "{found:?}");
    found.iter().map(|one| source[one.start as usize..one.end as usize].to_owned()).collect()
}

const FIRST: &str =
    "import { Script } from \"rt:ui\";\nexport default () => <Script strategy=\"beforeInteractive\" />;\n";

#[test]
fn only_the_first_layout_of_a_host_has_a_script_that_goes_first() {
    for path in ["src/routes/_layout.tsx", "src/routes/(shop)/_layout.tsx"] {
        assert!(reported(path, FIRST).is_empty(), "{path}");
    }
    for path in ["src/routes/index.tsx", "src/routes/admin/_layout.tsx", "src/routes/_error.tsx"] {
        assert_eq!(reported(path, FIRST), ["\"beforeInteractive\""], "{path}");
    }
}

#[test]
fn the_component_is_known_by_its_import() {
    let page = |import: &str, element: &str| {
        reported(
            "src/routes/index.tsx",
            &format!("import {import} from \"rt:ui\";\nexport default (a: boolean) => {element};\n"),
        )
    };
    let renamed = page("{ Script as Tag }", "<div><Tag strategy={a ? 'beforeInteractive' : \"idle\"} /></div>");
    assert_eq!(renamed, ["'beforeInteractive'"]);
    assert_eq!(page("* as ui", "<ui.Script src=\"/a.js\" strategy=\"beforeInteractive\" />").len(), 1);
    for element in [
        "<Script strategy=\"idle\" title=\"beforeInteractive\" />",
        "<Script strategy={/* beforeInteractive */} />",
        "<Script strategy />",
        "<Script {...{ strategy: \"beforeInteractive\" }} />",
        "<Other strategy=\"beforeInteractive\" />",
        "<a.Script strategy=\"beforeInteractive\" />",
        "<a.b.Script strategy=\"beforeInteractive\" />",
        "<a:Script strategy=\"beforeInteractive\" />",
    ] {
        assert!(page("{ Script }", element).is_empty(), "{element}");
    }
    let other =
        "import { Script } from \"./other.tsx\";\nexport default () => <Script strategy=\"beforeInteractive\" />;\n";
    assert!(reported("src/routes/index.tsx", other).is_empty());
}
