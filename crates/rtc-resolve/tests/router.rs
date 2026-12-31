//! The router that the compiler writes for the files of `src/routes/`.

mod marked;

use marked::lettered;
use rtc_resolve::entries::entries;
use rtc_resolve::graph::{Graph, build};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::{Origin, Router, router};
use rtc_resolve::rules::Context;

/// The graph of a project and its router.
fn routed(files: &[(&str, &str)]) -> (Graph, Option<Router>) {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    assert_eq!(graph.diagnostics, []);
    let router = router(&graph, &found);
    (graph, router)
}

fn text_of(files: &[(&str, &str)]) -> String {
    routed(files).1.expect("a router").text
}

/// The methods that the router finds in a route with the text `route`.
fn methods(route: &str) -> Vec<String> {
    let other = "export function PUT() {}\nexport const other = 1;\n";
    let (graph, router) = routed(&[("src/routes/index.ts", route), ("src/other.ts", other)]);
    let router = router.expect("a router");
    let calls = router.origins.iter().filter(|origin| part(&router.text, origin).starts_with("called"));
    calls.map(|origin| exported(&graph, origin)).collect()
}

/// The part of the text of a router that `origin` is about.
fn part<'t>(text: &'t str, origin: &Origin) -> &'t str {
    &text[origin.call.start as usize..origin.call.end as usize]
}

/// The export that `origin` is about.
fn exported(graph: &Graph, origin: &Origin) -> String {
    let text = String::from_utf8(graph.modules[origin.module].source.clone()).expect("a text");
    text[origin.start as usize..origin.end as usize].to_owned()
}

#[test]
fn a_project_without_endpoints_has_no_router() {
    assert_eq!(routed(&[("src/main.ts", "export {};\n")]).1, None);
}

/// The router of three files.
const ROUTER: &str = r#"import { serve } from "rt:web/serve";
import { called, type Host, type Place, type Route, routed } from "rt:web/router";
import { through } from "rt:web/middleware";
import type { Ctx } from "rt:web/context";
import { GET as GET$0 } from "rt:route/0";
import { GET as GET$1 } from "rt:route/1";
import { GET as GET$2, DELETE as DELETE$2 } from "rt:route/2";

const TREE = comptime((): readonly Place[] => [
  {
    route: 0, fixed: ["files", "users"], after: [1, 2],
    parameter: -1, rest: -1, scope: -1,
  },
  {
    route: 1, fixed: [], after: [],
    parameter: -1, rest: 2, scope: -1,
  },
  {
    route: -1, fixed: [], after: [],
    parameter: 3, rest: -1, scope: -1,
  },
  {
    route: 3, fixed: [], after: [],
    parameter: -1, rest: -1, scope: -1,
  },
]);
const HOSTS = comptime((): readonly Host[] => [
]);
const ROUTES = comptime((): readonly Route[] => [
  { pattern: "/", methods: ["GET"], scope: -1 },
  { pattern: "/files", methods: ["GET"], scope: -1 },
  { pattern: "/files/*path", methods: ["GET"], scope: -1 },
  { pattern: "/users/:id", methods: ["GET", "DELETE"], scope: -1 },
]);

function within(ctx: Ctx, scope: number, inner: () => Promise<Response>): Promise<Response> {
  switch (scope) {
    default:
      return inner();
  }
}

function answer(ctx: Ctx, route: number, method: string, values: readonly string[]): Promise<Response> {
  switch (route) {
    case 0:
      return called(ctx, GET$0, [], values);
    case 1:
      return called(ctx, GET$1, [], values);
    case 2:
      return called(ctx, GET$1, ["*path"], values);
    default:
      if (method === "GET") {
        return called(ctx, GET$2, ["id"], values);
      }
      return called(ctx, DELETE$2, ["id"], values);
  }
}

const APPLICATION = routed({ hosts: HOSTS, tree: TREE, routes: ROUTES }, answer, within);

export function handle(): Promise<void> {
  return serve(APPLICATION);
}
"#;

#[test]
fn each_route_calls_its_methods() {
    let text = text_of(&[
        ("src/routes/index.ts", "export function GET() {}\n"),
        ("src/routes/users/[id].ts", "export function DELETE() {}\nexport function GET() {}\nexport const x = 1;\n"),
        ("src/routes/files/[[...path]].ts", "export function GET() {}\n"),
    ]);
    assert_eq!(text, ROUTER);
}

#[test]
fn a_method_may_be_exported_in_any_form() {
    assert_eq!(methods("export function GET() {}\nexport async function POST() {}\n"), ["GET", "POST"]);
    assert_eq!(methods("export const PATCH = () => 1, OPTIONS = PATCH;\n"), ["PATCH", "OPTIONS"]);
    assert_eq!(methods("function a() {}\nexport { a as GET, a as get };\n"), ["a as GET"]);
    assert_eq!(methods("const HEAD = () => 1;\nexport { HEAD };\n"), ["HEAD"]);
    assert_eq!(methods("export { PUT } from \"../other\";\n"), ["PUT"]);
    assert_eq!(methods("export * from \"../other\";\nexport const GET = 1;\n"), ["GET", "PUT"]);
    let all = "const all = { GET: () => 1, put: () => 1 };\n";
    assert_eq!(methods(&format!("{all}export const {{ GET, put: PUT }} = all;\n")), ["GET", "PUT"]);
    assert_eq!(
        methods("export type GET = 1;\ntype POST = 1;\nexport type { POST };\nexport class HEAD {}\n"),
        ["HEAD"]
    );
}

#[test]
fn a_route_without_a_method_is_an_error() {
    let (_, router) = routed(&[("src/routes/a.ts", "export const get = 1;\nexport default get;\n")]);
    let found = router.expect("a router").diagnostics;
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].code, found[0].module.as_str(), found[0].start), ("route::empty", "src/routes/a.ts", 0));
}

const GET: &str = "export function GET() {}\n";

/// The lines of the text of a router that call something inside a middleware, or that say which one a path has.
fn around(files: &[(&str, &str)]) -> Vec<String> {
    let text = text_of(files);
    let is_about = |line: &&str| line.contains("through(") || line.contains("scope: ") && !line.contains("function");
    text.lines().filter(is_about).map(|line| line.trim().to_owned()).collect()
}

#[test]
fn the_middleware_of_a_folder_goes_around_its_routes() {
    let found = around(&[
        ("src/middleware.ts", "export default 1;\n"),
        ("src/routes/index.ts", GET),
        ("src/routes/api/middleware.ts", "const steps = 1;\nexport { steps as default };\n"),
        ("src/routes/api/users.ts", GET),
        ("src/routes/api/v2/last.ts", GET),
    ]);
    let expected = [
        "parameter: -1, rest: -1, scope: 0,",
        "parameter: -1, rest: -1, scope: 1,",
        "parameter: -1, rest: -1, scope: 1,",
        "parameter: -1, rest: -1, scope: 1,",
        "parameter: -1, rest: -1, scope: 1,",
        "{ pattern: \"/\", methods: [\"GET\"], scope: 0 },",
        "{ pattern: \"/api/users\", methods: [\"GET\"], scope: 1 },",
        "{ pattern: \"/api/v2/last\", methods: [\"GET\"], scope: 1 },",
        "return through(ctx, M$0, inner);",
        "return through(ctx, M$0, (ctx) => through(ctx, M$1, inner));",
        "return through(ctx, M$0, (ctx) => called(ctx, GET$0, [], values));",
        "return through(ctx, M$0, (ctx) => through(ctx, M$1, (ctx) => called(ctx, GET$1, [], values)));",
        "return through(ctx, M$0, (ctx) => through(ctx, M$1, (ctx) => called(ctx, GET$2, [], values)));",
    ];
    assert_eq!(found, expected);
}

#[test]
fn the_middleware_of_a_group_is_only_for_its_routes() {
    let found = around(&[
        ("src/routes/(admin)/middleware.ts", "export default 1;\n"),
        ("src/routes/(admin)/panel.ts", GET),
        ("src/routes/index.ts", GET),
        ("src/routes/[lang]/middleware.ts", "export default 1;\n"),
    ]);
    let expected = [
        "parameter: 2, rest: -1, scope: -1,",
        "parameter: -1, rest: -1, scope: -1,",
        "parameter: -1, rest: -1, scope: 1,",
        "{ pattern: \"/\", methods: [\"GET\"], scope: -1 },",
        "{ pattern: \"/panel\", methods: [\"GET\"], scope: 0 },",
        "return through(ctx, M$0, inner);",
        "return through(ctx, M$1, inner);",
        "return through(ctx, M$0, (ctx) => called(ctx, GET$1, [], values));",
    ];
    assert_eq!(found, expected);
}

const NO_MIDDLEWARE: &str = "the default export is no middleware of this folder";
const NO_HANDLER: &str = "`GET` is no handler of a route";

#[test]
fn each_part_of_the_router_says_what_it_names() {
    let (graph, router) = routed(&[("src/middleware.ts", "export default [1];\n"), ("src/routes/index.ts", GET)]);
    let router = router.expect("a router");
    let found = router
        .origins
        .iter()
        .map(|origin| (part(&router.text, origin), exported(&graph, origin), origin.what.as_str()));
    let expected = [
        ("M$0", "[1]", NO_MIDDLEWARE),
        ("GET as GET$0", "GET", NO_HANDLER),
        ("through(ctx, M$0", "[1]", NO_MIDDLEWARE),
        ("through(ctx, M$0", "[1]", NO_MIDDLEWARE),
        ("called(ctx, GET$0, [], values)", "GET", NO_HANDLER),
    ];
    assert_eq!(found.collect::<Vec<_>>(), expected.map(|(part, name, what)| (part, name.to_owned(), what)));
}

#[test]
fn a_middleware_file_without_an_export_by_default_is_an_error() {
    let other = ("src/other.ts", "export default 1;\n");
    for text in ["export const step = 1;\n", "export * from \"./other\";\n"] {
        let (_, router) = routed(&[("src/middleware.ts", text), other, ("src/routes/index.ts", GET)]);
        let found = router.expect("a router").diagnostics;
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!((found[0].code, found[0].module.as_str()), ("route::middleware", "src/middleware.ts"));
    }
}

#[test]
fn the_routes_of_a_host_have_a_root_of_their_own() {
    let files = [
        ("src/middleware.ts", "export default 1;\n"),
        ("src/routes/a.ts", GET),
        ("src/routes/(host=api.a.test)/a.ts", GET),
        ("src/routes/(host=api.a.test)/v1/middleware.ts", "export default 1;\n"),
    ];
    let text = text_of(&files);
    assert!(
        text.contains("const HOSTS = comptime((): readonly Host[] => [\n  { name: \"api.a.test\", root: 2 },\n]);\n"),
        "{text}"
    );
    let places: Vec<&str> = text.lines().map(str::trim).filter(|line| line.starts_with("route: ")).collect();
    let expected = [
        "route: -1, fixed: [\"a\"], after: [1],",
        "route: 0, fixed: [], after: [],",
        "route: -1, fixed: [\"a\", \"v1\"], after: [3, 4],",
        "route: 1, fixed: [], after: [],",
        "route: -1, fixed: [], after: [],",
    ];
    assert_eq!(places, expected);
    let scopes: Vec<String> = around(&files).into_iter().filter(|line| line.starts_with("parameter")).collect();
    let scopes: Vec<&str> = scopes.iter().filter_map(|line| line.split("scope: ").nth(1)).collect();
    assert_eq!(scopes, ["0,", "0,", "0,", "0,", "1,"]);
}

const PAGE: &str = "export default () => 1;\n";

/// What `answer` calls for each method of the routes of `files`, and what the router imports from them.
fn pages(files: &[(&str, &str)]) -> Vec<String> {
    let text = text_of(files);
    let is_about = |line: &&str| {
        line.contains("rt:route/") || line.contains("rt:cover/") || line.contains("paged(") || line.contains("drawn(")
    };
    lettered(&text).lines().filter(is_about).map(|line| line.trim().to_owned()).collect()
}

#[test]
fn a_page_answers_a_get() {
    let found = pages(&[("src/routes/users/[id].tsx", PAGE)]);
    let expected = [
        "import { default as PAGE$0 } from \"rt:route/0\";",
        "return drawn(ctx, (answer) => <Loaded from={() => seen(ctx, PAGE$0, [\"id\"], values)}>{(ctx) => \
         <Shown component={PAGE$0} props={{ ctx }} />}</Loaded>, []);",
    ];
    assert_eq!(found, expected);
}

#[test]
fn a_page_goes_inside_the_layouts_and_the_error_pages_of_its_folders() {
    let loader = "export const loader = () => 1;\nexport const metadata = {};\nexport default () => 1;\n";
    let layout = "export const generateMetadata = () => 1;\nexport default () => 1;\n";
    let found = pages(&[
        ("src/routes/_error.tsx", PAGE),
        ("src/routes/_layout.tsx", layout),
        ("src/routes/shop/_layout.tsx", PAGE),
        ("src/routes/shop/index.tsx", loader),
        ("src/routes/other/_layout.tsx", PAGE),
    ]);
    let expected = [
        "import { default as COVER$0, generateMetadata as COVER_GENERATE$0 } from \"rt:cover/0\";",
        "import { default as COVER$1 } from \"rt:cover/1\";",
        "import { default as COVER$2 } from \"rt:cover/2\";",
        "import { default as COVER$3 } from \"rt:cover/3\";",
        "import { default as PAGE$0, loader as LOADER$0, metadata as METADATA$0 } from \"rt:route/0\";",
        "return paged(ctx, () => loaded(ctx, LOADER$0, [], values), (from, answer) => among(answer, [[\"A\", \
         0], [\"B\", 0]], 2, values, <Layered answer={answer} at={0} layout={(children) => <Shown \
         component={COVER$0} props={{ ctx, children }} />}><Failing component={COVER$1} answer={answer} \
         within={1}><Layered answer={answer} at={1} layout={(children) => <Shown component={COVER$3} \
         props={{ ctx, children }} />}><Loaded from={from}>{(data) => <Shown component={PAGE$0} props={{ \
         ctx: seen(ctx, PAGE$0, [], values), data }} />}</Loaded></Layered></Failing></Layered>), [(parent) \
         => generated(ctx, COVER_GENERATE$0, [], values, parent), () => METADATA$0, ]);",
    ];
    assert_eq!(found, expected);
}

#[test]
fn a_page_may_answer_other_methods() {
    let text = text_of(&[("src/routes/index.tsx", "export function POST() {}\nexport default () => 1;\n")]);
    assert!(text.contains("import { default as PAGE$0, POST as POST$0 } from \"rt:route/0\";"), "{text}");
    assert!(text.contains("{ pattern: \"/\", methods: [\"GET\", \"POST\"], scope: -1 }"), "{text}");
    assert!(text.contains("return called(ctx, POST$0, [], values);"), "{text}");
}

#[test]
fn pages_and_layouts_have_a_component_and_no_other_get() {
    let nothing = "export const loader = () => 1;\n";
    let both = "export function GET() {}\nexport default () => 1;\n";
    let found = |files: &[(&str, &str)]| -> Vec<(String, u32, &'static str)> {
        let found = routed(files).1.expect("a router").diagnostics;
        found.into_iter().map(|one| (one.module, one.start, one.code)).collect()
    };
    assert_eq!(found(&[("src/routes/a.tsx", nothing)]), [("src/routes/a.tsx".to_owned(), 0, "route::page")]);
    assert_eq!(found(&[("src/routes/a.tsx", both)]), [("src/routes/a.tsx".to_owned(), 16, "route::page")]);
    let covers = [("src/routes/_error.tsx", nothing), ("src/routes/_layout.tsx", nothing), ("src/routes/a.tsx", PAGE)];
    let expected = ["src/routes/_error.tsx", "src/routes/_layout.tsx"].map(|file| (file.to_owned(), 0, "route::page"));
    assert_eq!(found(&covers), expected);
}

#[test]
fn the_files_of_a_site_answer_with_their_default_export() {
    let text = text_of(&[("src/routes/robots.ts", PAGE), ("src/routes/(host=b.example)/sitemap.ts", PAGE)]);
    let own = [
        "import { manifest, robots, sitemap } from \"rt:http/site_files\";",
        "const GET$0 =\n  robots(SITE$0);",
        "const GET$1 =\n  sitemap(SITE$1);",
        "{ pattern: \"/robots.txt\", methods: [\"GET\"], scope: -1 }",
        "{ pattern: \"/sitemap-*.xml\", methods: [\"GET\"], scope: -1 }",
        "return called(ctx, GET$0, [], values);",
    ];
    for part in own {
        assert!(text.contains(part), "{part}: {text}");
    }
    let nothing = routed(&[("src/routes/manifest.ts", "export const GET = 1;\n")]).1.expect("a router").diagnostics;
    let nothing: Vec<_> = nothing.iter().map(|one| (one.code, one.message.as_str())).collect();
    assert_eq!(nothing, [("route::site-file", "the file exports no manifest by default")]);
}
