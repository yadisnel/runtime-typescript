//! The router that the compiler writes for the files of `src/routes/` (033 FR-005, FR-006).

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
    let router = router(&graph, &found.routes);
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
    assert_eq!(routed(&[("src/routes/index.tsx", "export default () => 1;\n")]).1, None);
}

/// The router of three files.
const ROUTER: &str = r#"import { serve } from "rt:web/serve";
import { called, type Host, type Place, type Route, routed } from "rt:web/router";
import { through } from "rt:web/middleware";
import type { Ctx } from "rt:web/context";
import { GET as GET$0 } from "rt:route/0";
import { GET as GET$1 } from "rt:route/1";
import { GET as GET$2, DELETE as DELETE$2 } from "rt:route/2";

const TREE: readonly Place[] = [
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
];
const HOSTS: readonly Host[] = [
];
const ROUTES: readonly Route[] = [
  { pattern: "/", methods: ["GET"], scope: -1 },
  { pattern: "/files", methods: ["GET"], scope: -1 },
  { pattern: "/files/*path", methods: ["GET"], scope: -1 },
  { pattern: "/users/:id", methods: ["GET", "DELETE"], scope: -1 },
];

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

#[test]
fn each_part_of_the_router_says_what_it_names() {
    let (graph, router) = routed(&[("src/middleware.ts", "export default [1];\n"), ("src/routes/index.ts", GET)]);
    let router = router.expect("a router");
    let found =
        router.origins.iter().map(|origin| (part(&router.text, origin), exported(&graph, origin), origin.method));
    let expected = [
        ("M$0", "[1]", None),
        ("GET as GET$0", "GET", Some("GET")),
        ("through(ctx, M$0", "[1]", None),
        ("through(ctx, M$0", "[1]", None),
        ("called(ctx, GET$0, [], values)", "GET", Some("GET")),
    ];
    assert_eq!(found.collect::<Vec<_>>(), expected.map(|(part, name, method)| (part, name.to_owned(), method)));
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
    assert!(text.contains("const HOSTS: readonly Host[] = [\n  { name: \"api.a.test\", root: 2 },\n];\n"), "{text}");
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
