//! `rt check --security` over projects on disk.

mod support;

use support::{MANIFEST, Project, Ran};

const COMMAND: &str = "check --security";

fn project(manifest: &str) -> Project {
    let project = Project::app(&[("src/main.ts", "export {};\n")]);
    project.write("rt.toml", format!("{MANIFEST}{manifest}").as_bytes());
    project
}

/// What the command says of a project whose `rt.toml` ends in `manifest`.
fn assert_listed(manifest: &str, expected: &str) {
    assert_eq!(project(manifest).rt(COMMAND), Ran::new(0, expected, ""));
}

#[test]
fn a_new_project_has_every_protection() {
    let expected = "\
security.native = \"allow\"
security.headers = true
security.csp = the policy of rt
security.hsts = \"8760h\"
security.frame = \"sameorigin\"
";
    assert_listed("", expected);
}

#[test]
fn a_protection_that_is_off_says_so() {
    let own = "[server]\ntrust_proxy = [\"10.0.0.0/8\", \"::1/128\"]\nport = 80\n[limits]\nbody = \"2MiB\"\nheaders = 4096\n\
               [security]\nnative = \"deny\"\ncsp = false\nhsts = false\nframe = \"deny\"\n";
    let expected = "\
server.trust_proxy = [\"10.0.0.0/8\", \"::1/128\"]
limits.body = \"2MiB\"
limits.headers = 4096
security.native = \"deny\"
security.headers = true
security.csp = false (off)
security.hsts = false (off)
security.frame = \"deny\"
";
    assert_listed(own, expected);
}

#[test]
fn the_origins_of_a_frame_are_listed() {
    let expected = "\
security.native = \"allow\"
security.headers = true
security.csp = the policy of rt
security.hsts = \"8760h\"
security.frame = [\"https://partner.example\"]
";
    assert_listed("[security]\nframe = [\"https://partner.example\"]\n", expected);
}

#[test]
fn the_html_of_the_content_is_listed_when_it_is_let_in() {
    let expected = "\
security.native = \"allow\"
security.headers = true
security.csp = the policy of rt
security.hsts = \"8760h\"
security.frame = \"sameorigin\"
content.allow_html = true
";
    assert_listed("[content]\nallow_html = true\n", expected);
}

#[test]
fn the_headers_have_no_effect_when_all_are_off() {
    let without = "(without effect: `security.headers` is off)";
    let expected = format!(
        "security.native = \"allow\"\nsecurity.headers = false (off)\nsecurity.csp = \"default-src 'none'\" {without}\n\
         security.hsts = \"8760h\" {without}\nsecurity.frame = false (off)\n"
    );
    assert_listed("[security]\nheaders = false\ncsp = \"default-src 'none'\"\nframe = false\n", &expected);
}

#[test]
fn the_places_that_the_rules_find_are_listed() {
    let main = "import { unsafeHTML } from \"rt:ui\";\n\nexport const unused = 1;\n\
                export const show = (name: string): string => unsafeHTML(`<b>${name}</b>`);\n";
    let project = project("");
    project.write("src/main.ts", main.as_bytes());
    let ran = project.rt(COMMAND);
    assert_eq!((ran.code, ran.err.as_str()), (0, ""));
    let end = "security.frame = \"sameorigin\"\nlint::unsafe-html src/main.ts:4:58\n";
    assert!(ran.out.ends_with(end), "{}", ran.out);
}

#[test]
fn a_time_of_nothing_and_the_types_that_are_shown_are_told() {
    let own = "[security]\nhsts = \"0s\"\n[storage]\ninline_types = [\"text/html\"]\n";
    let out = project(own).rt(COMMAND).out;
    assert!(out.contains("security.hsts = \"0s\" (off)\n"), "{out}");
    assert!(out.contains("storage.inline_types = [\"text/html\"]\n"), "{out}");
}

#[test]
fn each_member_of_a_workspace_has_its_settings() {
    let project = Project::new(&[
        ("rt.toml", "[workspace]\nmembers = [\"apps/*\"]\n"),
        ("apps/a/rt.toml", "[package]\nname = \"a\"\nversion = \"1.0.0\"\n[security]\nframe = false\n"),
        ("apps/b/rt.toml", "[package]\nname = \"b\"\nversion = \"1.0.0\"\n"),
    ]);
    let out = project.rt(COMMAND).out;
    let places: Vec<_> = out.lines().filter(|line| line.starts_with('#') || line.contains("frame")).collect();
    let expected = ["# apps/a", "security.frame = false (off)", "# apps/b", "security.frame = \"sameorigin\""];
    assert_eq!(places, expected);
}

#[test]
fn the_list_has_one_form() {
    for other in ["--format json", "--graph", "--boundaries"] {
        let ran = project("").rt(&format!("{COMMAND} {other}"));
        let name = other.split(' ').next().unwrap_or_default();
        let message = format!("error: `--security` does not go with `{name}`\n");
        assert_eq!(ran.code, 2);
        assert!(ran.err.starts_with(&message), "{}", ran.err);
    }
}
