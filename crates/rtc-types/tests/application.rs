//! The application of a program: the default export of `src/main.ts` with a `fetch`, or the router of its
//! files of `src/routes/`.

use std::collections::HashMap;

use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{APPLICATION, Checked, File, Linked, Origin, Router, check, check_linked, check_routed};

fn check_main(text: &str) -> Checked {
    check(&[File { name: "main.ts", text }])
}

/// Whether the program serves, which has to be right.
fn serves(files: &[File<'_>]) -> bool {
    let checked = check(files);
    assert_eq!(checked.diagnostics, [], "{}", files[0].text);
    checked.link().program.modules.iter().any(|module| module.name == APPLICATION)
}

fn main_serves(text: &str) -> bool {
    serves(&[File { name: "main.ts", text }])
}

#[test]
fn a_default_export_with_a_fetch_is_an_application() {
    for text in [
        "export default { fetch: (req: Request) => new Response(req.url) };",
        "export default { async fetch(req: Request): Promise<Response> { return new Response(req.url); } };",
        "export default { fetch(): Response { return new Response(null); } };",
        "const app = { fetch: (_: Request) => Response.json(1) };\nexport default app;",
        "const app = { fetch: (_: Request) => Response.json(1) };\nexport { app as default };",
        "class App { fetch(_: Request): Response { return new Response(\"\"); } }\nexport default new App();",
    ] {
        assert!(main_serves(text), "{text}");
    }
}

#[test]
fn the_application_may_be_of_another_module() {
    let app = "export const app = { fetch: (req: Request) => new Response(req.method) };";
    let main = "import { app } from \"./app.ts\";\nexport default app;";
    assert!(serves(&[File { name: "main.ts", text: main }, File { name: "app.ts", text: app }]));
}

#[test]
fn other_programs_serve_nothing() {
    for text in [
        "export default { get: (req: Request) => new Response(req.url) };",
        "export const app = { fetch: (req: Request) => new Response(req.url) };",
        "export default 1;",
        "export default { fetch: () => 1 };",
        "console.log(new Response(\"\").status);",
    ] {
        assert!(!main_serves(text), "{text}");
    }
    let app = "export default { fetch: (req: Request) => new Response(req.url) };";
    let main = "import app from \"./app.ts\";\nconsole.log(typeof app);";
    assert!(!serves(&[File { name: "main.ts", text: main }, File { name: "app.ts", text: app }]));
}

#[test]
fn a_fetch_that_the_server_cannot_call_is_an_error_at_the_export() {
    for fetch in [
        "(req: Request) => req.url",
        "(req: Request, other: number) => new Response(req.url + other)",
        "(url: string) => new Response(url)",
        "1",
    ] {
        let object = format!("{{ fetch: {fetch} }}");
        let text = format!("const other = new Response(\"\");\nexport default {object};\nconsole.log(other.status);");
        let found = check_main(&text).diagnostics;
        let start = text.find(&object).expect("the object");
        assert_eq!(found.len(), 1, "{fetch}: {found:?}");
        assert_eq!(
            (found[0].code, found[0].file, found[0].start as usize, found[0].end as usize),
            ("type::not-assignable", 0, start, start + object.len()),
            "{fetch}: {}",
            found[0].message
        );
    }
}

const CALL: &str = "called(GET$0)";

/// A program with `route`, a file that exports `GET`, and `main`, checked with a router that calls it.
fn check_route(route: &str, main: &str) -> Checked {
    check_pattern(route, main, &[])
}

/// The same for a route whose pattern has `parameters`.
fn check_pattern(route: &str, main: &str, parameters: &[&str]) -> Checked {
    let text = format!(
        "import {{ serve }} from \"rt:web/serve\";
import {{ GET as GET$0 }} from \"rt:route/0\";
function called<P extends object>(handler: (params: P) => Response): Response {{
  return new Response(typeof handler);
}}
const APP = {{ fetch: (_: Request) => {CALL} }};
export function handle(): Promise<void> {{ return serve(APP); }}
"
    );
    let call = u32::try_from(text.rfind(CALL).expect("the call")).expect("a short text");
    let name = u32::try_from(route.find("GET").expect("the export")).expect("a short text");
    let call = call..call + u32::try_from(CALL.len()).expect("a short text");
    let parameters = Some(parameters.iter().map(|name| (*name).to_owned()).collect());
    let what = "`GET` is no handler of a route".to_owned();
    let origins = vec![Origin { call, code: "route::handler", what, file: 0, start: name, end: name + 3, parameters }];
    let router = Router { text, modules: HashMap::from([("rt:route/0".to_owned(), 0)]), origins };
    let linked = |(name, text)| Linked {
        file: File { name, text },
        module: parse_file(str::as_bytes(text), FileKind::Ts).program,
        imports: HashMap::new(),
    };
    let program = [("routes/index.ts", route), ("main.ts", main)].map(linked);
    check_routed(program.into(), "", Some(&router))
}

#[test]
fn a_router_is_the_application() {
    for route in ["export function GET() { return new Response(null); }", "export const GET = () => Response.json(1);"]
    {
        let checked = check_route(route, "export default 1;");
        assert_eq!(checked.diagnostics, [], "{route}");
        let program = checked.link().program;
        assert!(program.modules.iter().any(|module| module.name == APPLICATION), "{route}");
        assert_eq!(program.application, None, "{route}");
        assert!(program.router.is_some_and(|text| text.contains(CALL)), "{route}");
    }
}

#[test]
fn an_export_that_the_router_cannot_call_is_an_error_at_its_name() {
    for route in ["export const GET = 1;", "export function GET(): number { return 1; }", "export class GET {}"] {
        let found = check_route(route, "export {};").diagnostics;
        assert_eq!(found.len(), 1, "{route}: {found:?}");
        let start = route.find("GET").expect("the export");
        let at = (found[0].file, found[0].start as usize, found[0].end as usize);
        assert_eq!((found[0].code, at), ("route::handler", (0, start, start + 3)), "{route}");
        assert!(found[0].message.starts_with("`GET` is no handler of a route: "), "{}", found[0].message);
    }
}

#[test]
fn a_program_has_one_application() {
    let route = "export function GET() { return new Response(null); }";
    let main = "export default { fetch: () => new Response(null) };";
    let found = check_route(route, main).diagnostics;
    assert_eq!(found.len(), 1, "{found:?}");
    let at = (found[0].file, found[0].start as usize);
    assert_eq!((found[0].code, at), ("route::two-applications", (1, main.find('{').expect("the object"))));
}

#[test]
fn a_handler_takes_the_parameters_of_its_pattern() {
    let messages = |params: &str| -> Vec<String> {
        let route = format!("export function GET(_: {params}) {{ return new Response(null); }}");
        let found = check_pattern(&route, "export {};", &["id", "*path"]).diagnostics;
        assert!(found.iter().all(|error| error.code == "route::parameter" && error.start == 16), "{found:?}");
        found.into_iter().map(|error| error.message).collect()
    };
    for params in ["{ id: string }", "{ id: string; path: string[] }", "{ path: number[] }", "object"] {
        assert_eq!(messages(params), [""; 0], "{params}");
    }
    assert_eq!(messages("{ name: string }"), ["the pattern of the route has no parameter `name`"]);
    assert_eq!(messages("{ name?: string }"), ["the pattern of the route has no parameter `name`"]);
    let list = "`path` takes all the segments that are left, so its type is a list, such as `string[]`";
    assert_eq!(messages("{ path: string }"), [list]);
}

#[test]
fn a_program_whose_code_starts_servers_serves() {
    let app = "const app = { fetch: (req: Request) => new Response(req.url) };\nserve(app, { port: 0 });";
    let main = format!("import {{ serve }} from \"rt:http\";\n{app}");
    let checked = check_with_serve(&main);
    assert_eq!(checked.diagnostics, []);
    let program = checked.link().program;
    assert!(program.serves_in_code && program.application.is_none());
    let both = check_with_serve(&format!("{main}\nexport default app;"));
    assert_eq!(both.diagnostics, []);
    let program = both.link().program;
    assert!(!program.serves_in_code && program.application.is_some());
}

/// Checks a program that imports the function of the library that starts a server.
fn check_with_serve(main: &str) -> Checked {
    const LIBRARY: &str = "interface App { fetch: (req: Request) => Response }
export function serve(app: App, options: { port: number }): number { return app.fetch === undefined ? 0 : options.port; }";
    let linked = |name, text: &'static str, imports| Linked {
        file: File { name, text },
        module: parse_file(text.as_bytes(), FileKind::Ts).program,
        imports,
    };
    let imports = HashMap::from([("rt:http".to_owned(), 1)]);
    let main = Linked {
        file: File { name: "main.ts", text: main },
        module: parse_file(main.as_bytes(), FileKind::Ts).program,
        imports,
    };
    check_linked(vec![main, linked("rt:http/mod.ts", LIBRARY, HashMap::new())], "")
}
