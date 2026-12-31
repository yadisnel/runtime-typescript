//! The service worker of a site: the rules of its first layout and what the router has for them.

use rtc_resolve::codes::ROUTE_PAGE;
use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::{Router, router};
use rtc_resolve::rules::Context;
use rtc_resolve::worker::{Precache, Worker};

const PAGE: &str = "export default () => 1;\n";
const LAYOUT: &str = "routes/_layout.tsx";

/// The router of a project with `files`, by their paths in `src/`.
fn routed(files: &[(&str, &str)]) -> Router {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/src/{path}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    router(&graph, &found).expect("a router")
}

/// The router of a site with a page, the one for a browser without a network and a layout with the rules `rules`.
fn of_rules(rules: &str) -> Router {
    let layout = format!("export const serviceWorker = {rules};\n{PAGE}");
    let made = format!("export const prerender = true;\n{PAGE}");
    routed(&[(LAYOUT, &layout), ("routes/index.tsx", PAGE), ("routes/offline.tsx", &made)])
}

fn messages(router: &Router) -> Vec<&str> {
    router.diagnostics.iter().inspect(|one| assert_eq!(one.code, ROUTE_PAGE)).map(|one| one.message.as_str()).collect()
}

#[test]
fn the_router_has_the_worker_of_the_first_layout() {
    for (rules, precache, offline) in [
        ("{ precache: \"assets\" }", Precache::Assets, None),
        ("{ precache: \"pages\", offline: \"/offline\" }", Precache::Pages, Some("/offline")),
        ("{ precache: \"none\", offline: \"/offline\" }", Precache::Nothing, Some("/offline")),
    ] {
        let router = of_rules(rules);
        assert_eq!(router.diagnostics, [], "{rules}");
        assert_eq!(router.worker, Some(Worker { precache, offline: offline.map(str::to_owned) }));
        for part in [
            "import { worker } from \"rt:ui/worker\";\n",
            &format!("const GET$2 =\n  worker({rules});\n"),
            "  { pattern: \"/sw.js\", methods: [\"GET\"], scope: -1 },\n",
            "    default:\n      return called(ctx, GET$2, [], values);\n",
        ] {
            assert!(router.text.contains(part), "{part}\n{}", router.text);
        }
    }
}

#[test]
fn a_site_without_rules_has_no_worker() {
    let router = routed(&[(LAYOUT, PAGE), ("routes/index.tsx", PAGE)]);
    assert_eq!((router.worker, router.text.contains("sw.js")), (None, false));
}

#[test]
fn the_rules_may_say_their_type() {
    for rules in ["{ precache: \"assets\" } as const", "({ precache: \"assets\" }) satisfies Rules"] {
        assert_eq!(of_rules(rules).worker, Some(Worker { precache: Precache::Assets, offline: None }), "{rules}");
    }
}

#[test]
fn the_build_reads_the_rules() {
    let written = "`serviceWorker` is written with literals, as `{ precache: \"assets\", offline: \"/offline\" }`, for the build to know it";
    for rules in ["rules()", "{ precache }", "{ precache: \"all\" }", "{ offline: \"/offline\" }", "{ ...rules }"] {
        let router = of_rules(rules);
        assert_eq!(messages(&router), [written], "{rules}");
        assert_eq!(router.worker, None);
    }
}

#[test]
fn the_page_without_a_network_is_one_of_the_build() {
    for page in ["/", "/other"] {
        let router = of_rules(&format!("{{ precache: \"assets\", offline: {page:?} }}"));
        let message =
            format!("the build makes no page `{page}` for `offline`: a page asks for it with `prerender = true`");
        assert_eq!(messages(&router), [message]);
    }
}

#[test]
fn a_site_has_one_worker_at_its_own_address() {
    let layout = format!("export const serviceWorker = {{ precache: \"assets\" }};\n{PAGE}");
    let below = routed(&[("routes/shop/_layout.tsx", &layout), ("routes/shop/index.tsx", PAGE)]);
    assert_eq!(messages(&below), ["`serviceWorker` goes in `src/routes/_layout.tsx`: a site has one service worker"]);
    let taken = routed(&[(LAYOUT, &layout), ("routes/sw.js.ts", "export function GET() {}\n")]);
    assert_eq!(messages(&taken), ["the service worker of the site is at `/sw.js`"]);
}
