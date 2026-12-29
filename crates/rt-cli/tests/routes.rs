//! A project with files in `src/routes/`, checked with `rt:http` as it is in `std/` (033 FR-005, FR-008).

#[path = "routes/editor.rs"]
mod editor;
mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use support::{Project, Ran};

/// Checks a project with `rt` in a toolchain that has the standard library of the repository, and gives the first line
/// of each diagnostic with its place.
fn found(files: &[(&str, &str)]) -> Vec<String> {
    let project = Project::app(files);
    project.write("toolchain/bin/keep", b"");
    fs::copy(env!("CARGO_BIN_EXE_rt"), project.0.join("toolchain/bin/rt")).expect("the program");
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    let ran = project.rt("check --quiet");
    let lines: Vec<&str> = ran.err.lines().collect();
    let places = lines.windows(2).filter(|pair| pair[1].trim_start().starts_with("--> "));
    let found: Vec<String> =
        places.map(|pair| format!("{} {}", pair[0], pair[1].trim_start().trim_start_matches("--> "))).collect();
    if found.is_empty() {
        assert_eq!(ran, Ran::new(0, "", ""));
    } else {
        assert_eq!(ran.code, 1, "{}", ran.err);
    }
    found
}

/// A route file whose `GET` takes the parameters `params`.
fn route(params: &str) -> String {
    format!(
        "import type {{ Ctx }} from \"rt:http\";\nexport const GET = (ctx: Ctx<{params}>): Response => ctx.json(ctx.params);\n"
    )
}

#[test]
fn a_handler_takes_the_parameters_of_its_file() {
    let user = route("{ id: string }");
    let files = route("{ path: string[] }");
    let project = [
        ("src/routes/index.ts", "export function GET(): Response { return new Response(\"home\"); }\n"),
        ("src/routes/users/[id].ts", user.as_str()),
        ("src/routes/files/[[...path]].ts", files.as_str()),
    ];
    assert_eq!(found(&project), [""; 0]);
}

#[test]
fn other_parameters_are_errors_at_the_handler() {
    let user = route("{ user: string }");
    let files = route("{ path: string }");
    let project = [("src/routes/users/[id].ts", user.as_str()), ("src/routes/files/[...path].ts", files.as_str())];
    let expected = [
        "error[route::parameter]: `path` takes all the segments that are left, so its type is a list, such as \
         `string[]` src/routes/files/[...path].ts:2:14",
        "error[route::parameter]: the pattern of the route has no parameter `user` src/routes/users/[id].ts:2:14",
    ];
    assert_eq!(found(&project), expected);
}

#[test]
fn a_type_that_no_text_gives_is_an_error_in_a_path_and_in_a_query() {
    let user = route("{ id: { a: string } }");
    let query = "import type { Ctx } from \"rt:http\";\n\
        interface Search { q: string; page?: i32; tags: string[] }\n\
        interface Order { lines: { name: string }[] }\n\
        export const GET = (ctx: Ctx): Response => ctx.json(ctx.query<Search>());\n\
        export const PUT = (ctx: Ctx): Response => ctx.json(ctx.query<Order>());\n\
        export const POST = async (ctx: Ctx): Promise<Response> => ctx.json(await ctx.body<Order>());\n\
        export const read = <T>(ctx: Ctx): T => ctx.query<T>();\n\
        export const texts = (ctx: Ctx): string[] => ctx.query<string[]>();\n";
    let project = [("src/routes/users/[id].ts", user.as_str()), ("src/routes/index.ts", query)];
    let expected = [
        "error[route::parameter]: `lines` of the query is a `{ name: string; }`, which no text gives \
         src/routes/index.ts:5:62",
        "error[route::parameter]: the query is an object with a property for each name, and not `string[]` \
         src/routes/index.ts:8:55",
        "error[route::parameter]: `id` of the path is a `{ a: string; }`, which no text gives \
         src/routes/users/[id].ts:2:14",
    ];
    assert_eq!(found(&project), expected);
}

/// A middleware that reads the state `reads` and sets the state `sets`.
fn middleware(reads: &str, sets: &str) -> String {
    format!(
        "import {{ type Middleware, middleware }} from \"rt:http\";\n\
         const step: Middleware<{reads}, {sets}> = middleware((_, next) => next());\nexport default step;\n"
    )
}

const PANEL: &str = "import type { Ctx } from \"rt:http\";\n\
    export const GET = (ctx: Ctx<object, { user: string }>): Response => ctx.text(ctx.state.user);\n";

#[test]
fn a_handler_reads_what_the_middleware_around_it_sets() {
    let user = middleware("object", "{ user: string }");
    let roles = middleware("{ user: string }", "{ roles: string[] }");
    let list = "import { middleware } from \"rt:http\";\nexport default [middleware((_, next) => next())];\n";
    let project = [
        ("src/middleware.ts", list),
        ("src/routes/panel/middleware.ts", user.as_str()),
        ("src/routes/panel/index.ts", PANEL),
        ("src/routes/panel/(admin)/middleware.ts", roles.as_str()),
        ("src/routes/panel/(admin)/users.ts", PANEL),
    ];
    assert_eq!(found(&project), [""; 0]);
}

/// The code and the place of what [`found`] gives, without the messages.
fn codes(files: &[(&str, &str)]) -> Vec<String> {
    let short = |line: &String| {
        let code = line.split(']').next().unwrap_or_default().trim_start_matches("error[");
        format!("{code} {}", line.rsplit(' ').next().unwrap_or_default())
    };
    found(files).iter().map(short).collect()
}

#[test]
fn a_state_that_no_middleware_sets_is_an_error() {
    let roles = middleware("{ user: string }", "{ roles: string[] }");
    let outside = [("src/routes/index.ts", PANEL)];
    assert_eq!(codes(&outside), ["route::handler src/routes/index.ts:2:14"]);
    let project = [("src/middleware.ts", roles.as_str()), ("src/routes/index.ts", OUTSIDE)];
    assert_eq!(codes(&project), ["route::middleware src/middleware.ts:3:16"]);
}

/// A route that reads nothing.
const OUTSIDE: &str = "export const GET = (): Response => new Response(null);\n";

#[test]
fn a_default_export_that_is_no_middleware_is_an_error() {
    for (text, place) in [("export default 1;\n", "1:16"), ("export const step = 1;\n", "1:1")] {
        let project = [("src/routes/middleware.ts", text), ("src/routes/index.ts", OUTSIDE)];
        assert_eq!(codes(&project), [format!("route::middleware src/routes/middleware.ts:{place}")], "{text}");
    }
}
