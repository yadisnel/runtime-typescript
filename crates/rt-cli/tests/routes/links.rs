//! What `Link` and `href` take in a program with routes (067 FR-005).

use super::found;

const PAGE: &str =
    "import type { JSX } from \"rt:ui\";\n\nexport default function Page(): JSX.Element {\n  return <p>a</p>;\n}\n";
const PAGES: [&str; 5] = [
    "src/routes/index.tsx",
    "src/routes/blog/index.tsx",
    "src/routes/blog/[slug].tsx",
    "src/routes/users/[id]/orders.tsx",
    "src/routes/docs/[...path].tsx",
];

/// What is wrong with a program that has [`PAGES`] and one with the links `body`, which have a text `id`.
fn wrong(body: &str) -> Vec<String> {
    let links = format!(
        "import {{ href, type JSX, Link }} from \"rt:ui\";\n\nexport default function Links(): JSX.Element {{\n  \
         const id = href(\"/\", {{}}).toUpperCase();\n  return <p>{{id}}{body}</p>;\n}}\n"
    );
    let pages = PAGES.iter().map(|page| (*page, PAGE));
    found(&pages.chain([("src/routes/links.tsx", links.as_str())]).collect::<Vec<_>>())
}

// covers 067/FR-005
#[test]
fn the_addresses_of_the_routes_are_right() {
    let body = r#"<Link href="/">a</Link><Link href="/blog?x=1">b</Link><Link href={`/users/${id}/orders#x`}>c</Link>
      <Link href={href("/blog/:slug", { slug: "a" })}>d</Link><Link href={href("/docs/*path", { path: ["a", 2] })}>e</Link>
      <Link href={href("/links", {})}>f</Link>"#;
    assert_eq!(wrong(body), [""; 0]);
}

// covers 067/FR-005
#[test]
fn an_address_without_a_route_is_an_error() {
    for (body, message) in [
        ("<Link href=\"/blgo\">a</Link>", "no route of the program has the address \"/blgo\""),
        ("<Link href=\"/blgo?x=1\">a</Link>", "no route of the program has the address \"/blgo?x=1\""),
        (
            "<Link href={`/user/${id}/orders`}>a</Link>",
            "no route of the program has the address `/user/${string}/orders`",
        ),
        ("<Link href={id}>a</Link>", "a text of type 'string' may be no address of the program"),
        (
            "<Link href={href(\"/blog/:slgu\", { slug: \"a\" })}>a</Link>",
            "no route of the program has the pattern \"/blog/:slgu\"",
        ),
    ] {
        let found = wrong(body);
        assert_eq!(found.len(), 1, "{body}: {found:?}");
        assert!(found[0].starts_with(&format!("error[route::unknown-href]: {message}")), "{body}: {found:?}");
    }
}

#[test]
fn the_parameters_of_a_pattern_are_its_own() {
    for params in ["{}", "{ slug: \"a\", other: 1 }", "{ slug: [\"a\"] }"] {
        let found = wrong(&format!("<Link href={{href(\"/blog/:slug\", {params})}}>a</Link>"));
        assert_eq!(found.len(), 1, "{params}: {found:?}");
        assert!(found[0].starts_with("error[type::"), "{params}: {found:?}");
    }
}
