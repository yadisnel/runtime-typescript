//! The project as resources.

use crate::support::{Project, ask, at, json, modern, text};

fn read(project: &Project, uri: &str) -> String {
    let answer = ask(&project.server(), "resources/read", &format!(r#"{{"uri":"{uri}"}}"#));
    assert_eq!(text(&answer, "result/contents/0/uri"), uri);
    text(&answer, "result/contents/0/text").to_owned()
}

#[test]
fn the_resources_are_listed_and_read() {
    let project = Project::new(&[
        ("src/main.ts", "var a = 1;\nexport { a };\n"),
        ("src/routes/index.ts", "export function GET(): Response { return new Response(\"\"); }\n"),
    ]);
    let server = project.server();
    let listed = ask(&server, "resources/list", "{}");
    let all = at(&listed, "result/resources").as_array().expect("resources");
    let uris: Vec<&str> = all.iter().map(|one| text(one, "uri")).collect();
    assert_eq!(uris, ["rt://routes", "rt://server-functions", "rt://config", "rt://diagnostics"]);
    let templates = ask(&server, "resources/templates/list", "{}");
    assert_eq!(text(&templates, "result/resourceTemplates/0/uriTemplate"), "rt://docs/{module}");
    assert_eq!(json(&read(&project, "rt://routes")), project.call("rt_routes", "{}").expect("the routes"));
    assert_eq!(json(&read(&project, "rt://diagnostics")), project.call("rt_check", "{}").expect("a check"));
    assert_eq!(read(&project, "rt://config"), project.read("rt.toml"));
    let docs = json(&read(&project, "rt://docs/src%2Fmain.ts"));
    assert_eq!(text(&docs, "symbols/0/name"), "a");
    assert_eq!(json(&read(&project, "rt://docs/src/main.ts")), docs, "a `/` may be written as it is");
    let globals = json(&read(&project, "rt://docs/global"));
    assert!(at(&globals, "symbols").as_array().expect("symbols").len() > 50, "a module is given whole");
}

#[test]
fn a_resource_that_does_not_exist_is_an_error_of_each_revision() {
    let project = Project::new(&[]);
    let server = project.server();
    for uri in ["rt://other", "rt://docs/rt:none", "rt://docs/%zz", "file:///etc/passwd"] {
        let answer = ask(&server, "resources/read", &format!(r#"{{"uri":"{uri}"}}"#));
        assert_eq!(at(&answer, "error/code").as_i64(), Some(-32002), "{uri}");
        let answer = ask(&server, "resources/read", &modern("2026-07-28", &[("uri", uri.into())]));
        assert_eq!(at(&answer, "error/code").as_i64(), Some(-32602), "{uri}");
    }
    let answer = ask(&server, "resources/read", &modern("2026-07-28", &[("uri", "rt://config".into())]));
    assert_eq!((text(&answer, "result/cacheScope"), at(&answer, "result/ttlMs").as_i64()), ("private", Some(0)));
}
