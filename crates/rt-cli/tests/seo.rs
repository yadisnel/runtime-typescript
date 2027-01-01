//! `rt check --seo`: the pages of a site with the same canonical URL.

mod own_rt;
mod support;

use std::os::unix::fs::symlink;
use std::path::Path;

use support::{Project, Ran};

const COMMAND: &str = "check --seo";
const CODE: &str = "route::same-canonical";

/// A page with the code `metadata`.
fn with(metadata: &str) -> String {
    format!(
        "import type {{ Ctx, Metadata }} from \"rt:http\";\nimport type {{ JSX }} from \"rt:ui\";\n{metadata}\n\
         export default (): JSX.Element => <p>Text</p>;\n"
    )
}

/// The page `text` as a layout.
fn around(text: &str) -> String {
    let page = "(): JSX.Element => <p>Text</p>";
    text.replace(page, "({ children }: { children: JSX.Element }): JSX.Element => <main>{children}</main>")
}

fn canonical(url: &str) -> String {
    with(&format!("export const metadata: Metadata = {{ alternates: {{ canonical: \"{url}\" }} }};"))
}

/// A project with these files under `src/routes/`, and `settings` at the end of its manifest.
fn site(settings: &str, routes: &[(&str, String)]) -> Project {
    let project = Project::app(&[("toolchain/bin/keep", "")]);
    project.write("rt.toml", format!("[package]\nname = \"site\"\nversion = \"1.0.0\"\n{settings}").as_bytes());
    for (path, text) in routes {
        project.write(&format!("src/routes/{path}"), text.as_bytes());
    }
    own_rt::put(&project.0.join("toolchain/bin/rt"));
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    symlink(library, project.0.join("toolchain/std")).expect("the library");
    project
}

/// The messages of the pages that have the same URL.
fn told(ran: &Ran) -> Vec<&str> {
    let start = format!("warning[{CODE}]: ");
    ran.err.lines().filter_map(|line| line.strip_prefix(&*start)).collect()
}

#[track_caller]
fn assert_different(settings: &str, routes: &[(&str, String)]) {
    let ran = site(settings, routes).rt(COMMAND);
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.err.ends_with(": no errors\n"), "{}", ran.err);
}

#[test]
fn two_pages_with_the_same_url_are_told_with_their_routes() {
    let project = site("", &[("shoes.tsx", canonical("/shop")), ("bags/[id].tsx", canonical("/shop"))]);
    let ran = project.rt(COMMAND);
    assert_eq!(told(&ran), ["the pages `/bags/:id` and `/shoes` have the same canonical URL, `/shop`"], "{}", ran.err);
    assert!(
        ran.err.contains("src/routes/shoes.tsx:3:") && ran.err.contains("src/routes/bags/[id].tsx:3:"),
        "{}",
        ran.err
    );
    assert_eq!(project.rt("check --quiet --deny-warnings"), Ran::new(0, "", ""));
}

#[test]
fn the_exit_code_is_the_one_of_the_other_warnings() {
    let routes = [("a.tsx", canonical("/x")), ("b.tsx", canonical("/x"))];
    let project = site("", &routes);
    assert_eq!(project.rt(COMMAND).code, 0);
    assert_eq!(project.rt("check --seo --deny-warnings").code, 1);
    assert_eq!(site("[build]\ndeny_warnings = true\n", &routes).rt(COMMAND).code, 1);
    let ran = project.rt("check --seo --format json");
    assert!(ran.code == 0 && ran.out.contains(CODE), "{}{}", ran.out, ran.err);
}

#[test]
fn pages_with_other_urls_are_not_told() {
    assert_different("", &[("a.tsx", canonical("/a")), ("b.tsx", canonical("/b")), ("c.tsx", with(""))]);
}

#[test]
fn the_pages_of_a_layout_have_its_url_until_they_say_their_own() {
    let routes = [
        ("_layout.tsx", around(&canonical("/"))),
        ("index.tsx", with("")),
        ("about.tsx", with("export const metadata: Metadata = { title: \"About\" };")),
        ("contact.tsx", canonical("/contact")),
        (
            "news.tsx",
            with("export const metadata: Metadata = { alternates: { languages: new HashMap([]) } };")
                .replace("import type { JSX }", "import { HashMap } from \"rt:collections\";\nimport type { JSX }"),
        ),
    ];
    let ran = site("", &routes).rt(COMMAND);
    assert_eq!(told(&ran), ["the pages `/`, `/about` and `/news` have the same canonical URL, `/`"], "{}", ran.err);
}

#[test]
fn a_path_and_a_whole_url_are_of_the_site() {
    let routes = [("a.tsx", canonical("/x/../shop")), ("b.tsx", canonical("https://SHOP.example/shop"))];
    let ran = site("[build]\nsite = \"https://shop.example\"\n", &routes).rt(COMMAND);
    assert_eq!(told(&ran).len(), 1, "{}", ran.err);
    assert_different("[build]\nsite = \"https://other.example\"\n", &routes);
    assert_different("", &routes);
}

#[test]
fn a_path_is_under_the_base_path_of_the_site() {
    let settings = "[build]\nsite = \"https://shop.example\"\n[routing]\nbase_path = \"/app\"\n";
    let routes = |whole: &str| [("a.tsx", canonical("/shop")), ("b.tsx", canonical(whole))];
    let ran = site(settings, &routes("https://shop.example/app/shop")).rt(COMMAND);
    assert_eq!(told(&ran).len(), 1, "{}", ran.err);
    assert_different(settings, &routes("https://shop.example/shop"));
}

#[test]
fn a_page_of_a_host_has_the_address_of_its_host() {
    let of_host = "(host=admin.example.com)/users.tsx";
    let hosts = "[routing]\nhosts = [\"admin.example.com\"]\n";
    assert_different(hosts, &[("users.tsx", canonical("/users")), (of_host, canonical("/users"))]);
    let routes = [("users.tsx", canonical("https://admin.example.com/users")), (of_host, canonical("/users"))];
    let ran = site(hosts, &routes).rt(COMMAND);
    let expected = "the pages `/users` and `//admin.example.com/users` have the same canonical URL, \
                    `https://admin.example.com/users`";
    assert_eq!(told(&ran), [expected], "{}", ran.err);
}

#[test]
fn what_generate_metadata_always_gives_takes_the_place_of_the_rest() {
    let made = |body: &str| with(&format!("export function generateMetadata(ctx: Ctx): Metadata {{ {body} }}"));
    let fixed = made(
        "if (ctx.url.search === \"\") { return { title: \"A\", alternates: { canonical: \"/x\" } }; } \
                      return { alternates: { canonical: \"/x\" } };",
    );
    let ran = site("", &[("a.tsx", canonical("/x")), ("b.tsx", fixed)]).rt(COMMAND);
    assert_eq!(told(&ran), ["the pages `/a` and `/b` have the same canonical URL, `/x`"], "{}", ran.err);
    let layout = around(&canonical("/x"));
    let of_request = made("return { alternates: { canonical: ctx.url.pathname } };");
    assert_different("", &[("_layout.tsx", layout), ("a.tsx", with("")), ("b.tsx", of_request)]);
}

#[test]
fn a_page_with_two_addresses_is_one_page() {
    assert_different("", &[("docs/[[...path]].tsx", canonical("/docs"))]);
}

#[test]
fn it_looks_at_the_whole_project() {
    let project = site("", &[("a.tsx", canonical("/a"))]);
    for (command, message) in [
        ("check --seo src/routes/a.tsx", "error: `--seo` looks at all the pages, so it takes no paths\n"),
        ("check --seo --boundaries", "error: `--seo` does not go with `--boundaries`\n"),
        ("check --seo --security", "error: `--seo` does not go with `--security`\n"),
    ] {
        let ran = project.rt(command);
        assert!(ran.code == 2 && ran.err.starts_with(message), "{command}: {}", ran.err);
    }
}
