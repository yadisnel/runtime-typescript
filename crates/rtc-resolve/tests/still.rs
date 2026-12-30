//! The pages that the build makes, as the router has them.

use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::{Router, router};
use rtc_resolve::rules::Context;

const PAGE: &str = "export default () => 1;\n";

/// The router of a project with the file `path` of `src/routes/`, whose text is `text` and a page.
fn routed(path: &str, text: &str) -> Router {
    let mut provider = MemoryProvider::default();
    provider.insert_file(&format!("/p/src/routes/{path}"), format!("{text}{PAGE}").into_bytes());
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    assert_eq!(graph.diagnostics, []);
    router(&graph, &found.routes, &found.slots).expect("a router")
}

/// What the router has against a page, with the text it is about.
fn wrong(path: &str, text: &str) -> Vec<(String, String)> {
    let found = routed(path, text).diagnostics;
    let part = |start: u32, end: u32| text[start as usize..end as usize].to_owned();
    found
        .into_iter()
        .inspect(|one| assert_eq!(one.code, "route::page"))
        .map(|one| (part(one.start, one.end), one.message))
        .collect()
}

#[test]
fn the_build_makes_a_page_with_prerender() {
    let router = routed("index.tsx", "export const prerender = true;\n");
    for part in [
        "import { segment, segments, start, still, taken } from \"rt:ui/still\";\nconst STILL_SITE = \"\";\n",
        "      return still(ctx, STILL_SITE, \"/\", values, null, page$0);\n",
        "\nfunction page$0(ctx: Ctx, values: readonly string[]): Promise<Response> {\n  return drawn(ctx, (answer) => ",
        "\nexport function start$0(): Promise<void> {\n  return start(STILL_SITE, \"/\", null, async () => [[]], page$0);\n}\n",
        "\nexport function take$0(): string {\n  return taken();\n}\n",
    ] {
        assert!(router.text.contains(part), "{part}\n{}", router.text);
    }
    let still: Vec<_> = router.still.iter().map(|one| (one.number, one.start, one.end)).collect();
    assert_eq!(still, [(0, 13, 22)]);
}

#[test]
fn the_build_makes_the_shell_of_a_partial_page() {
    let text = routed("index.tsx", "export const prerender = \"partial\";\n").text;
    for part in [
        "import { shell, startShell } from \"rt:ui/shell\";\n",
        "      return shell(ctx, STILL_SITE, \"/\", values, null, page$0);\n",
        "  return startShell(STILL_SITE, \"/\", null, async () => [[]], page$0);\n",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    assert!(!routed("index.tsx", "export const prerender = true;\n").text.contains("rt:ui/shell"));
}

#[test]
fn a_page_with_a_period_is_one_of_the_build() {
    let text = routed("index.tsx", "export const revalidate = \"10m\";\n").text;
    assert!(text.contains("import { default as PAGE$0, revalidate as REVALIDATE$0 } from \"rt:route/0\";"), "{text}");
    assert!(text.contains("still(ctx, STILL_SITE, \"/\", values, REVALIDATE$0, page$0)"), "{text}");
}

#[test]
fn a_page_with_parameters_takes_them_from_paths() {
    let paths = "export const prerender = true;\nexport async function paths() { return []; }\n";
    let text = routed("[lang]/docs/[...rest].tsx", paths).text;
    let start = "  return start(STILL_SITE, \"/:lang/docs/*rest\", null, async () => (await PATHS$0()).map((given) => [segment(given[\"lang\"]), \
                 ...segments(given[\"rest\"])]), page$0);\n";
    assert!(text.contains(start), "{text}");
}

#[test]
fn a_page_of_a_host_has_it_in_its_address() {
    let text = routed("(host=b.example)/index.tsx", "export const prerender = true;\n").text;
    assert!(text.contains("still(ctx, STILL_SITE, \"//b.example/\", values, null, "), "{text}");
}

#[test]
fn a_page_without_them_is_made_for_each_request() {
    for text in ["", "export const prerender = false;\n", "export const paths = () => [];\n"] {
        let router = routed("index.tsx", text);
        assert!(!router.text.contains("still"), "{}", router.text);
        assert_eq!((router.still, router.diagnostics), (Vec::new(), Vec::new()));
    }
}

#[test]
fn what_the_build_cannot_know_is_an_error() {
    let told = |name: &str, message: &str| vec![(name.to_owned(), message.to_owned())];
    assert_eq!(
        wrong("index.tsx", "export const prerender = 1 > 0;\n"),
        told("prerender", "`prerender` is written `true`, `false` or `\"partial\"`, for the build to know it")
    );
    assert_eq!(
        wrong("index.tsx", "export const prerender = false, revalidate = \"1s\";\n"),
        told("prerender", "a page with `revalidate` is one that the build makes")
    );
    let without = "the build makes this page for the parameters that `paths` gives, and there is no `paths`";
    assert_eq!(wrong("[id].tsx", "export const prerender = true;\n"), told("prerender", without));
    assert_eq!(wrong("[id].tsx", "export const revalidate = \"1s\";\n"), told("revalidate", without));
}
