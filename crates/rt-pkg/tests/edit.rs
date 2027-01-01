//! The changes that `rt add` and `rt remove` make in `rt.toml`: only their line (`contracts/api-dependencies.md`).

use rt_pkg::edit::{set, unset};

const DEPENDENCIES: &[&str] = &["dependencies"];

fn added(text: &str) -> String {
    set(text, DEPENDENCIES, "@acme/dates", "\"^2.1\"").expect(text)
}

#[test]
fn a_dependency_goes_after_the_others() {
    let text =
        "[package]\nname = \"a\" # mine\n\n[dependencies]\n# The clock.\nclock = \"^1\"  # old\n\n[server]\nport = 1\n";
    let wanted = text.replace("# old\n", "# old\n\"@acme/dates\" = \"^2.1\"\n");
    assert_eq!(added(text), wanted);
}

#[test]
fn a_table_that_is_not_there_goes_at_the_end() {
    assert_eq!(added("a = 1"), "a = 1\n\n[dependencies]\n\"@acme/dates\" = \"^2.1\"\n");
    assert_eq!(added("a = 1\n"), "a = 1\n\n[dependencies]\n\"@acme/dates\" = \"^2.1\"\n");
    assert_eq!(added(""), "[dependencies]\n\"@acme/dates\" = \"^2.1\"\n");
    let policy = set("a = 1\n", &["dependencies", "policy"], "vendor", "\"vendor\"").expect("a table");
    assert_eq!(policy, "a = 1\n\n[dependencies.policy]\nvendor = \"vendor\"\n");
}

#[test]
fn an_empty_table_gets_its_first_line() {
    let text = "[dependencies] # none yet\n[server]\nport = 1\n";
    assert_eq!(added(text), "[dependencies] # none yet\n\"@acme/dates\" = \"^2.1\"\n[server]\nport = 1\n");
    assert_eq!(added("[dependencies]"), "[dependencies]\n\"@acme/dates\" = \"^2.1\"\n");
}

#[test]
fn a_dependency_that_is_there_changes_its_value() {
    let text = "[dependencies]\n\"@acme/dates\" = { version = \"^1\",\n  registry = \"b\" } # why\nz = \"1\"\n";
    assert_eq!(added(text), "[dependencies]\n\"@acme/dates\" = \"^2.1\" # why\nz = \"1\"\n");
}

#[test]
fn a_dependency_goes_with_its_line_only() {
    let text = "[dependencies]\na = \"1\"\n\"@acme/dates\" = { path = \"../d\" } # why\nz = \"1\"\n";
    let left = unset(text, DEPENDENCIES, "@acme/dates").expect("removed");
    assert_eq!(left, "[dependencies]\na = \"1\"\nz = \"1\"\n");
    assert_eq!(unset(&left, DEPENDENCIES, "@acme/dates").as_deref(), Ok(left.as_str()));
}

#[test]
fn a_form_that_is_not_a_line_is_left_for_the_person() {
    for text in
        ["dependencies = { a = \"1\" }\n", "dependencies = {}\n", "[dependencies.\"@acme/dates\"]\nversion = \"1\"\n"]
    {
        assert!(set(text, DEPENDENCIES, "@acme/dates", "\"^2\"").is_err(), "{text}");
    }
    assert!(unset("dependencies = { a = \"1\" }\n", DEPENDENCIES, "a").is_err());
    assert!(unset("[dependencies.a]\nversion = \"1\"\n", DEPENDENCIES, "a").is_err());
    assert!(set("[", DEPENDENCIES, "a", "\"1\"").is_err());
}

#[test]
fn a_table_that_only_has_tables_gets_its_first_line() {
    let policy = "[dependencies.policy]\nvendor = \"vendor\"\n";
    let line = "\"@acme/dates\" = \"^2.1\"\n";
    assert_eq!(added(&format!("[dependencies]\n\n{policy}")), format!("[dependencies]\n{line}\n{policy}"));
    assert_eq!(added(policy), format!("{policy}\n[dependencies]\n{line}"));
}
