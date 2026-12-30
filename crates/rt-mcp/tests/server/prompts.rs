//! The steps of common tasks.

use crate::support::{Project, ask, at, text};

fn prompt(project: &Project, name: &str, arguments: &str) -> Result<String, String> {
    let params = format!(r#"{{"name":"{name}","arguments":{arguments}}}"#);
    let answer = ask(&project.server(), "prompts/get", &params);
    if at(&answer, "error").is_null() {
        assert_eq!(text(&answer, "result/messages/0/role"), "user");
        return Ok(text(&answer, "result/messages/0/content/text").to_owned());
    }
    assert_eq!(at(&answer, "error/code").as_i64(), Some(-32602));
    Err(text(&answer, "error/message").to_owned())
}

#[test]
fn the_prompts_are_listed_with_their_argument() {
    let answer = ask(&Project::new(&[]).server(), "prompts/list", "{}");
    let all = at(&answer, "result/prompts").as_array().expect("prompts");
    let shown: Vec<(&str, &str)> = all.iter().map(|one| (text(one, "name"), text(one, "arguments/0/name"))).collect();
    assert_eq!(
        shown,
        [("add-route", "path"), ("add-server-function", "name"), ("add-migration", "name"), ("add-module", "name")]
    );
    assert!(all.iter().all(|one| at(one, "arguments/0/required").as_bool() == Some(true)));
}

#[test]
fn a_route_has_the_file_that_serves_its_path() {
    let project =
        Project::new(&[("src/routes/health.ts", "export function GET(): Response { return new Response(\"\"); }\n")]);
    let cases = [
        ("/", "src/routes/index.ts"),
        ("/about", "src/routes/about.ts"),
        ("/users/:id", "src/routes/users/[id].ts"),
        ("/docs/*slug", "src/routes/docs/[...slug].ts"),
    ];
    for (path, file) in cases {
        let steps = prompt(&project, "add-route", &format!(r#"{{"path":"{path}"}}"#)).expect(path);
        assert!(steps.contains(&format!("`{file}`")), "{path}: {steps}");
    }
    let steps = prompt(&project, "add-route", r#"{"path":"/users/:id"}"#).expect("the steps");
    assert!(steps.contains("Ctx<{ id: string }>"), "{steps}");
    let taken = prompt(&project, "add-route", r#"{"path":"/health"}"#);
    assert_eq!(taken, Err("`src/routes/health.ts` serves `/health` already".to_owned()));
    project.write("src/routes/orders/[id].ts", "export function GET(): Response { return new Response(\"\"); }\n");
    let taken = prompt(&project, "add-route", r#"{"path":"/orders/:order"}"#);
    assert_eq!(taken, Err("`src/routes/orders/[id].ts` serves `/orders/:id` already".to_owned()));
    for path in ["users", "/users/", "/a//b", "/*rest/a", "/:", "/../x", "/a b"] {
        let why = prompt(&project, "add-route", &format!(r#"{{"path":"{path}"}}"#)).expect_err(path);
        assert!(why.starts_with(&format!("`{path}` is not the path of a route")), "{why}");
    }
}

#[test]
fn a_server_function_goes_to_a_file_of_the_server() {
    let project = Project::new(&[]);
    let steps = prompt(&project, "add-server-function", r#"{"name":"addToCart"}"#).expect("the steps");
    assert!(steps.contains("export const addToCart = query(") && steps.contains("*.server.ts"), "{steps}");
    for name in ["", "add to", "1st", "a-b"] {
        let why = prompt(&project, "add-server-function", &format!(r#"{{"name":"{name}"}}"#)).expect_err(name);
        assert!(why.starts_with(&format!("`{name}` is not the name of a function")), "{why}");
    }
}

#[test]
fn a_migration_goes_behind_the_last_one() {
    let project = Project::new(&[]);
    let steps = prompt(&project, "add-migration", r#"{"name":"add_users"}"#).expect("the steps");
    assert!(steps.contains("no migrations yet") && steps.contains("`rt sql new add_users`"), "{steps}");
    project.write("migrations/0001_first.sql", "CREATE TABLE a (b INTEGER);\n");
    let steps = prompt(&project, "add-migration", r#"{"name":"add_users"}"#).expect("the steps");
    assert!(steps.contains("`migrations/0001_first.sql`"), "{steps}");
    assert!(prompt(&project, "add-migration", r#"{"name":"add users"}"#).is_err());
}

#[test]
fn a_module_has_its_file() {
    let project = Project::new(&[("src/total.ts", "export const total = 1;\n")]);
    let steps = prompt(&project, "add-module", r#"{"name":"lib/prices"}"#).expect("the steps");
    assert!(steps.contains("`src/lib/prices.ts`"), "{steps}");
    let taken = prompt(&project, "add-module", r#"{"name":"total"}"#);
    assert_eq!(taken, Err("`src/total.ts` exists already".to_owned()));
    for name in ["../a", "", "/a", "a.ts", "a b"] {
        assert!(prompt(&project, "add-module", &format!(r#"{{"name":"{name}"}}"#)).is_err(), "{name}");
    }
    assert_eq!(prompt(&project, "add-module", "{}"), Err("the arguments need `name`".to_owned()));
    assert_eq!(prompt(&project, "other", "{}"), Err("there is no prompt `other`".to_owned()));
}
