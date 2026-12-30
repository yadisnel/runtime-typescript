//! The router of a site that is only files.

use rtc_resolve::codes::{BUILD_STATIC, ROUTE_PAGE};
use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::{Given, Router, styled_router};
use rtc_resolve::rules::Context;

const PAGE: &str = "export default () => 1;\n";

/// The router of a project with `files`, by their paths in `src/`.
fn routed(files: &[(&str, &str)]) -> Router {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/src/{path}"), text.as_bytes().to_vec());
    }
    let context =
        Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), is_static: true, ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    let given = Given { styles: &|_| None, site: "https://shop.example", is_static: true };
    styled_router(&graph, &found.routes, &found.slots, given).expect("a router")
}

/// What needs a server in a project with `files`.
fn refused(files: &[(&str, &str)]) -> Vec<String> {
    let found = routed(files).diagnostics;
    found.into_iter().inspect(|one| assert_eq!(one.code, BUILD_STATIC)).map(|one| one.message).collect()
}

#[test]
fn the_build_makes_every_page_whole() {
    let partial = format!("export const prerender = \"partial\";\n{PAGE}");
    let router = routed(&[("routes/index.tsx", PAGE), ("routes/news.tsx", &partial)]);
    assert_eq!(router.diagnostics, []);
    for part in [
        "  return start(STILL_SITE, \"/\", null, async () => [[]], page$0);\n",
        "  return start(STILL_SITE, \"/news\", null, async () => [[]], page$1);\n",
    ] {
        assert!(router.text.contains(part), "{part}\n{}", router.text);
    }
    assert!(!router.text.contains("rt:ui/shell"), "{}", router.text);
    assert_eq!(router.still.len(), 2);
}

#[test]
fn a_page_that_asks_for_nothing_has_its_parameters_from_paths() {
    let paths = format!("export async function paths() {{ return []; }}\n{PAGE}");
    let router = routed(&[("routes/posts/[slug].tsx", &paths)]);
    assert_eq!(router.diagnostics, []);
    for part in
        ["paths as PATHS$0", "async () => (await PATHS$0()).map((given) => [segment(given[\"slug\"])]), page$0);\n"]
    {
        assert!(router.text.contains(part), "{part}\n{}", router.text);
    }
    let found = routed(&[("routes/posts/[slug].tsx", PAGE)]).diagnostics;
    let found: Vec<(&str, &str)> = found.iter().map(|one| (one.code, one.message.as_str())).collect();
    let message = "the build makes this page for the parameters that `paths` gives, and there is no `paths`";
    assert_eq!(found, [(ROUTE_PAGE, message)]);
}

#[test]
fn the_build_makes_the_answers_of_the_site_files() {
    let router = routed(&[("routes/robots.ts", PAGE), ("routes/sitemap.ts", PAGE), ("routes/terms.md.tsx", PAGE)]);
    assert_eq!(router.diagnostics, []);
    for part in [
        "import { sitemapParts } from \"rt:http/site_files\";\n",
        "  return start(STILL_SITE, \"/robots.txt\", null, async () => [[]], (ctx) => GET$0(ctx));\n",
        "  return start(STILL_SITE, \"/sitemap.xml\", null, async () => [[]], (ctx) => GET$1(ctx));\n",
        "  return start(STILL_SITE, \"/:part\", null, () => sitemapParts(STILL_SITE, SITE$1, [{ path: \"/terms\" }]), (ctx) => GET$1(ctx));\n",
    ] {
        assert!(router.text.contains(part), "{part}\n{}", router.text);
    }
    assert_eq!(router.still.len(), 4);
}

#[test]
fn what_runs_at_each_request_is_refused() {
    let each = format!("export const prerender = false;\n{PAGE}");
    let posted = format!("export function POST() {{}}\n{PAGE}");
    for (path, text, message) in [
        ("routes/books.ts", "export function GET() {}\n", "`GET` answers each request"),
        ("routes/buy.tsx", posted.as_str(), "`POST` answers each request"),
        ("routes/now.tsx", each.as_str(), "`prerender = false` asks for a page of each request"),
        (
            "routes/opengraph-image.tsx",
            PAGE,
            "a server draws the social image, and a site of files has the PNG in `public/`",
        ),
        ("middleware.ts", PAGE, "a middleware runs at each request"),
    ] {
        assert_eq!(refused(&[("routes/index.tsx", PAGE), (path, text)]), [message], "{path}");
    }
}
