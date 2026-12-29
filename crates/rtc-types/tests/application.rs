//! The application of a program (014 FR-001): the default export of `src/main.ts` with a `fetch`.

use rtc_types::{APPLICATION, Checked, File, check};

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
