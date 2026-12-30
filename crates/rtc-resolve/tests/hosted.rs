//! The module that gives the application of a project to its tests (055 FR-005).

use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::hosted::hosted;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::Context;

fn text_of(files: &[(&str, &str)]) -> Result<Option<String>, String> {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    hosted(&graph, (&found.routes, &found.slots), "../../")
        .map_err(|wrong| format!("{}: {}", wrong.module, wrong.message))
}

/// The application of a route inside a middleware, with a server function.
const ROUTES: &str = r#"import {
  called,
  type Candidate,
  type Ctx,
  type Host,
  host,
  type Place,
  type Route,
  routed,
  served,
  through,
} from "rt:test/hosted";
import { list as F$0 } from "../../src/people.server.ts";
import M$0 from "../../src/middleware.ts";
import { GET as GET$0 } from "../../src/routes/users/[id].ts";

const TREE: readonly Place[] = [
  {
    route: -1, fixed: ["users"], after: [1],
    parameter: -1, rest: -1, scope: 0,
  },
  {
    route: -1, fixed: [], after: [],
    parameter: 2, rest: -1, scope: 0,
  },
  {
    route: 0, fixed: [], after: [],
    parameter: -1, rest: -1, scope: 0,
  },
];
"#;
const ROUTES_END: &str = r#"
const FILES: readonly string[] = [
  "src/routes/users/[id].ts",
];

const FUNCTIONS: readonly Candidate[] = [
  { name: "NAME", label: "src/people.server.ts#list", of: F$0 },
];

host(
  (folder) => routed({ hosts: HOSTS, tree: served(TREE, FILES, folder), routes: ROUTES }, answer, within),
  FUNCTIONS,
);
"#;

#[test]
fn the_routes_are_given_with_their_files() {
    let functions = "import { query } from \"./made.ts\";\nexport const list = query(() => 1);\n\
                     export const LIMIT = 10;\nexport function other() {}\nexport type Person = string;\n";
    let text = text_of(&[
        ("src/made.ts", "export function query(f: () => number) { return f; }\n"),
        ("src/middleware.ts", "export default 1;\n"),
        ("src/people.server.ts", functions),
        ("src/routes/users/[id].ts", "export function GET() {}\n"),
    ]);
    let text = text.expect("right files").expect("an application");
    assert!(text.starts_with(ROUTES), "{text}");
    let (before, after) = text.split_once("{ name: \"").expect("a function");
    let (name, after) = after.split_once('"').expect("its name");
    assert!(name.len() == 16 && name.bytes().all(|byte| byte.is_ascii_hexdigit()), "{name}");
    let text = format!("{before}{{ name: \"NAME\"{after}");
    assert!(text.ends_with(ROUTES_END), "{text}");
    assert!(!text.contains("rt:route/") && !text.contains("rt:web/") && !text.contains("export"), "{text}");
}

/// The pages, the site files and the page of an error are in the application of the tests too.
#[test]
fn the_pages_are_given_with_the_others() {
    let text = text_of(&[
        ("src/routes/_layout.tsx", "export default function Layout() { return 1; }\n"),
        ("src/routes/_not-found.tsx", "export default function Missing() { return 1; }\n"),
        ("src/routes/index.tsx", "export default function Home() { return 1; }\n"),
        ("src/routes/robots.ts", "export default function robots() { return {}; }\n"),
        ("src/routes/users.ts", "export function GET() {}\n"),
    ]);
    let text = text.expect("right files").expect("an application");
    for own in ["\"src/routes/index.tsx\",", "\"src/routes/robots.ts\",", "\"src/routes/users.ts\","] {
        assert!(text.contains(own), "{own}: {text}");
    }
    assert!(text.contains(", answer, within, REFUSALS),\n") && !text.contains("{refusals}"), "{text}");
    assert!(!text.contains("rt:route/") && !text.contains("rt:web/") && !text.contains("export"), "{text}");
}

#[test]
fn the_main_module_is_given_when_it_exports_an_application() {
    let text = text_of(&[("src/main.ts", "export default { fetch() {} };\n")]).expect("right files");
    let expected = "import { type Candidate, host, whole } from \"rt:test/hosted\";\n\
                    import application from \"../../src/main.ts\";\n\nconst FUNCTIONS: readonly Candidate[] = [\n];\n\n\
                    host((folder) => whole(application, folder), FUNCTIONS);\n";
    assert_eq!(text.as_deref(), Some(expected));
}

#[test]
fn a_project_without_an_application_gives_none() {
    assert_eq!(text_of(&[("src/main.ts", "export const one = 1;\n")]), Ok(None));
}

#[test]
fn a_route_file_with_nothing_to_call_is_told() {
    let wrong = text_of(&[("src/routes/a.ts", "export const one = 1;\n")]).expect_err("no handler");
    assert!(wrong.starts_with("src/routes/a.ts: the route exports no function for a method"), "{wrong}");
}
