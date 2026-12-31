//! A project with files in `src/routes/`, checked with `rt:http` as it is in `std/`.

#[path = "routes/editor.rs"]
mod editor;
#[path = "routes/links.rs"]
mod links;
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
fn a_layout_does_without_the_parameters_that_some_page_lacks() {
    let layout = |params: &str| {
        format!(
            "import type {{ Ctx, Metadata }} from \"rt:http\";\nimport type {{ JSX }} from \"rt:ui\";\n\
             export function generateMetadata(ctx: Ctx<{params}>): Metadata {{\n  \
             return {{ title: ctx.params.id ?? \"none\" }};\n}}\n\
             export default ({{ children }}: {{ children: JSX.Element }}): JSX.Element => <main>{{children}}</main>;\n"
        )
    };
    let page = "import type { JSX } from \"rt:ui\";\nexport default (): JSX.Element => <p>Text</p>;\n";
    let of = |params: &str, other: &str| {
        let layout = layout(params);
        found(&[("src/routes/_layout.tsx", layout.as_str()), ("src/routes/[id].tsx", page), (other, page)])
    };
    assert_eq!(of("{ id?: string }", "src/routes/a/b.tsx"), [""; 0]);
    assert_eq!(of("{ id: string }", "src/routes/a/[id].tsx"), [""; 0]);
    let expected = "error[route::parameter]: not every route that it is for has the parameter `id`, so it is optional, \
                    such as `id?: string` src/routes/_layout.tsx:3:17";
    assert_eq!(of("{ id: string }", "src/routes/a/b.tsx"), [expected]);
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

#[test]
fn a_project_turns_on_the_images_of_the_runtime() {
    let route = "import { imageRoute, storage } from \"rt:storage\";\n\n\
                 export const GET = imageRoute({ source: storage.local(\"images\"), widths: [64] });\n";
    assert_eq!(found(&[("src/routes/_rt/img.ts", route)]), Vec::<String>::new());
    let own = [("src/routes/_rt/img.ts", OUTSIDE)];
    assert_eq!(codes(&own), ["route::reserved src/routes/_rt/img.ts:1:1"]);
}

/// A page that shows a book, whose props are `props`.
fn page(loader: &str, props: &str) -> String {
    format!(
        "import {{ type Ctx, HttpError, type Metadata }} from \"rt:http\";\n\
         import type {{ JSX }} from \"rt:ui\";\n\
         export const known = new HttpError(404).status;\n\
         {loader}\
         export const metadata: Metadata = {{ title: \"Book\" }};\n\
         export default function Book({props}): JSX.Element {{\n  return <p>{{String(known)}}</p>;\n}}\n"
    )
}

const LOADER: &str = "export async function loader(ctx: Ctx<{ id: i64 }>): Promise<{ title: string } | Response> {\n  \
    return ctx.params.id === 1 ? { title: \"Kindred\" } : ctx.redirect(\"/\");\n}\n";

const LAYOUT: &str = "import type { ErrorPageProps, JSX } from \"rt:ui\";\nimport type { Ctx } from \"rt:http\";\n\
    export default function Around(props: { children: JSX.Element; ctx: Ctx }): JSX.Element {\n  \
    return <main>{props.children}</main>;\n}\n\
    export const none = (props: ErrorPageProps): string => props.error.message;\n";

const ERROR: &str = "import type { ErrorPageProps, JSX } from \"rt:ui\";\n\
    export default function Wrong({ error, status }: ErrorPageProps): JSX.Element {\n  \
    return <p>{status} {error.message}</p>;\n}\n";

#[test]
fn a_page_gets_what_its_loader_gives() {
    let props = [
        "{ data, ctx }: { data: { title: string }; ctx: Ctx<{ id: string }> }",
        "{ data }: { data: { title: string } }",
        "_props: { ctx: Ctx }",
        "",
    ];
    for props in props {
        let book = page(LOADER, props);
        let project = [
            ("src/routes/_layout.tsx", LAYOUT),
            ("src/routes/_error.tsx", ERROR),
            ("src/routes/books/[id].tsx", book.as_str()),
        ];
        assert_eq!(found(&project), [""; 0], "{props}");
    }
}

#[test]
fn a_page_that_wants_something_else_is_an_error() {
    let wrong = [
        (LOADER, "_: { data: { author: string } }"),
        ("", "_: { data: { title: string } }"),
        (LOADER, "_: { title: string }"),
        (LOADER, "_: { ctx: Ctx<object, { user: string }> }"),
    ];
    for (loader, props) in wrong {
        let book = page(loader, props);
        let line = 6 + loader.lines().count() - 1;
        let place = format!("route::page src/routes/books/[id].tsx:{line}:");
        let found = codes(&[("src/routes/books/[id].tsx", book.as_str())]);
        assert!(found.len() == 1 && found[0].starts_with(&place), "{props}: {found:?}");
    }
    let named = page(&LOADER.replace("id", "book"), "");
    let expected = ["route::parameter src/routes/books/[id].tsx:4:23"];
    assert_eq!(codes(&[("src/routes/books/[id].tsx", named.as_str())]), expected);
}

#[test]
fn a_layout_and_an_error_page_get_their_own_props() {
    let book = page("", "");
    for (file, text) in [("_layout.tsx", ERROR), ("_error.tsx", LAYOUT)] {
        let path = format!("src/routes/{file}");
        let found = codes(&[(path.as_str(), text), ("src/routes/index.tsx", book.as_str())]);
        assert!(found.len() == 1 && found[0].starts_with(&format!("route::page {path}:")), "{file}: {found:?}");
    }
}

#[test]
fn the_files_of_a_site_give_what_their_address_needs() {
    let header = "import type { RobotsRules, SitemapEntry, WebAppManifest } from \"rt:http\";\n";
    let right = [
        (
            "sitemap",
            "export default async function sitemap(): Promise<SitemapEntry[]> {\n  return [{ url: \"/\" }];\n}\n",
        ),
        ("robots", "export default (): RobotsRules => ({ rules: { disallow: \"/admin\" } });\n"),
        ("manifest", "export default function manifest(): WebAppManifest {\n  return { name: \"A\" };\n}\n"),
    ];
    for (name, text) in right {
        let path = format!("src/routes/{name}.ts");
        assert_eq!(found(&[(path.as_str(), format!("{header}{text}").as_str())]), [""; 0], "{name}");
        let wrong = codes(&[(path.as_str(), "export default (): string => \"/\";\n")]);
        assert_eq!(wrong, [format!("route::site-file {path}:1:16")], "{name}");
    }
}

#[test]
fn a_layout_declares_the_props_of_its_slots() {
    let layout = |props: &str| {
        let own = "import type { JSX } from \"rt:ui\";\nexport default function Dash(props: { children: JSX.Element; ";
        format!("{own}{props} }}): JSX.Element {{\n  return <main>{{props.children}}</main>;\n}}\n")
    };
    let book = page(LOADER, "");
    let plain = page("", "");
    let check = |props: &str| {
        let layout = layout(props);
        codes(&[
            ("src/routes/_layout.tsx", layout.as_str()),
            ("src/routes/_default.tsx", plain.as_str()),
            ("src/routes/_not-found.tsx", ERROR),
            ("src/routes/index.tsx", plain.as_str()),
            ("src/routes/@team/[id].tsx", book.as_str()),
            ("src/routes/@team/_default.tsx", plain.as_str()),
        ])
    };
    assert_eq!(check("team: JSX.Element"), [""; 0]);
    let found = check("team: JSX.Element; notes: JSX.Element");
    assert!(
        !found.is_empty() && found.iter().all(|one| one.starts_with("route::page src/routes/_layout.tsx:")),
        "{found:?}"
    );
}
