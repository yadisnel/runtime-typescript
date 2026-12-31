//! Entry points and routes: every kind of entry, the patterns of `contracts/routes.md`,
//! their order, and two files with one pattern.

use rtc_resolve::codes::{ROUTE_HOST, ROUTE_RESERVED};
use rtc_resolve::entries::{entries, text_of};
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::routes::DUPLICATE;

fn project(files: &[&str]) -> MemoryProvider {
    let mut p = MemoryProvider::default();
    for file in files {
        p.insert_file(&format!("/p/{file}"), Vec::new());
    }
    p
}

/// The entries of a project as `path kind patterns` lines, sorted by path.
fn listed(files: &[&str]) -> Vec<String> {
    let found = entries(&project(files), "/p");
    assert!(found.diagnostics.is_empty(), "{:?}", found.diagnostics);
    let mut lines: Vec<String> = found
        .entries
        .iter()
        .map(|e| format!("{} {:?} {}", e.path, e.kind, e.patterns.join(" ")).trim_end().to_owned())
        .collect();
    lines.sort();
    lines
}

#[test]
fn a_text_of_the_routes_is_a_page() {
    let mut provider = MemoryProvider::default();
    for path in ["index.mdx", "docs/start.md", "docs/mdx-components.tsx", "notes.txt"] {
        provider.insert_file(&format!("/p/src/routes/{path}"), Vec::new());
    }
    let found = entries(&provider, "/p");
    let routes: Vec<_> = found.routes.iter().map(|route| (&*route.pattern, &*route.file)).collect();
    assert_eq!(routes, [("/", "src/routes/index.mdx.tsx"), ("/docs/start", "src/routes/docs/start.md.tsx")]);
    assert_eq!(text_of("src/routes/index.mdx.tsx"), Some("src/routes/index.mdx"));
    assert_eq!((text_of("src/routes/index.tsx"), found.entries.len()), (None, 2));
}

#[test]
fn every_kind_of_entry_point_is_found() {
    let files = [
        "src/main.ts",
        "src/config.ts",
        "src/middleware.ts",
        "src/lib/util.ts",
        "src/lib/util.test.ts",
        "src/lib/data.server.ts",
        "src/routes/index.tsx",
        "src/routes/api/health.ts",
        "src/routes/_layout.tsx",
        "src/routes/_error.tsx",
        "src/routes/admin/middleware.ts",
        "src/routes/notes.server.ts",
        "src/routes/notes.test.tsx",
        "src/routes/logo.png",
        "src/routes/types.d.ts",
        "tests/api.ts",
        "tests/deep/ui.tsx",
        "tests/fixture.json",
        "README.md",
    ];
    assert_eq!(
        listed(&files),
        [
            "src/config.ts Config",
            "src/lib/data.server.ts ServerFunctions",
            "src/lib/util.test.ts Test",
            "src/main.ts Main",
            "src/middleware.ts Middleware /",
            "src/routes/_error.tsx Layout /",
            "src/routes/_layout.tsx Layout /",
            "src/routes/admin/middleware.ts Middleware /admin",
            "src/routes/api/health.ts Endpoint /api/health",
            "src/routes/index.tsx Page /",
            "src/routes/notes.server.ts ServerFunctions",
            "src/routes/notes.test.tsx Test",
            "tests/api.ts Test",
            "tests/deep/ui.tsx Test",
        ]
    );
}

#[test]
fn the_files_of_a_site_are_in_the_root_of_a_host() {
    let files = [
        "src/routes/(host=b.example)/robots.ts",
        "src/routes/(site)/manifest.ts",
        "src/routes/shop/sitemap.ts",
        "src/routes/sitemap.ts",
        "src/routes/sitemap.tsx",
    ];
    let expected = [
        "src/routes/(host=b.example)/robots.ts SiteFile /robots.txt",
        "src/routes/(site)/manifest.ts SiteFile /manifest.webmanifest",
        "src/routes/shop/sitemap.ts Endpoint /shop/sitemap",
        "src/routes/sitemap.ts SiteFile /sitemap.xml /sitemap-*.xml",
        "src/routes/sitemap.tsx Page /sitemap",
    ];
    assert_eq!(listed(&files), expected);
}

#[test]
fn route_files_map_to_the_patterns_of_the_contract() {
    let files = [
        "src/routes/index.tsx",
        "src/routes/about.tsx",
        "src/routes/perfil/[id].tsx",
        "src/routes/docs/[...slug].tsx",
        "src/routes/wiki/[[...slug]].tsx",
        "src/routes/api/health.ts",
        "src/routes/(group)/x.tsx",
        "src/routes/blog/index.tsx",
    ];
    assert_eq!(
        listed(&files),
        [
            "src/routes/(group)/x.tsx Page /x",
            "src/routes/about.tsx Page /about",
            "src/routes/api/health.ts Endpoint /api/health",
            "src/routes/blog/index.tsx Page /blog",
            "src/routes/docs/[...slug].tsx Page /docs/*slug",
            "src/routes/index.tsx Page /",
            "src/routes/perfil/[id].tsx Page /perfil/:id",
            "src/routes/wiki/[[...slug]].tsx Page /wiki /wiki/*slug",
        ]
    );
}

#[test]
fn static_segments_come_before_parameters_and_parameters_before_catch_alls() {
    let files = [
        "src/routes/a/[...rest].tsx",
        "src/routes/a/[id].tsx",
        "src/routes/a/new.tsx",
        "src/routes/b.tsx",
        "src/routes/a/[id]/edit.tsx",
    ];
    let found = entries(&project(&files), "/p");
    let order: Vec<&str> = found.routes.iter().map(|r| r.pattern.as_str()).collect();
    assert_eq!(order, ["/a/new", "/a/:id", "/a/:id/edit", "/a/*rest", "/b"]);
}

#[test]
fn two_files_with_one_pattern_are_a_duplicate_naming_both() {
    for files in [
        &["src/routes/a/index.ts", "src/routes/a.ts"][..],
        &["src/routes/u/[id].tsx", "src/routes/u/[slug].tsx"][..],
        &["src/routes/(x)/p.tsx", "src/routes/p.tsx"][..],
    ] {
        let found = entries(&project(files), "/p");
        assert_eq!(found.diagnostics.len(), 1, "{files:?}");
        let d = &found.diagnostics[0];
        assert_eq!(d.code, DUPLICATE);
        assert!(files.iter().all(|f| d.message.contains(f)), "{}", d.message);
    }
}

#[test]
fn the_addresses_of_the_runtime_are_reserved() {
    let files = [
        "src/routes/(g)/_rt/[...rest].ts",
        "src/routes/(host=a.test)/_a/index.tsx",
        "src/routes/_rt/health.ts",
        "src/routes/_rt/middleware.ts",
        "src/routes/_rta.ts",
        "src/routes/x/_rt/y.ts",
    ];
    let found = entries(&project(&files), "/p");
    let mut wrong: Vec<_> = found.diagnostics.iter().map(|d| (d.code, d.file.as_str())).collect();
    wrong.sort_unstable();
    assert_eq!(wrong, [(ROUTE_RESERVED, files[0]), (ROUTE_RESERVED, files[1]), (ROUTE_RESERVED, files[2])]);
    assert!(found.diagnostics.iter().any(|d| d.message.contains("`/_a/`")));
}

/// What is wrong with the file of the routes at `path` whose text is `text`.
fn wrong_with(path: &str, text: &str) -> Vec<String> {
    let mut provider = MemoryProvider::default();
    provider.insert_file(&format!("/p/src/routes/{path}"), text.as_bytes().to_vec());
    let found = entries(&provider, "/p");
    assert_eq!(found.routes.len(), 1, "{path}");
    found.diagnostics.into_iter().map(|one| format!("{} {}", one.code, one.message)).collect()
}

#[test]
fn a_project_turns_on_the_images_and_the_signed_addresses_with_their_handlers() {
    const IMAGES: &str = "import { imageRoute } from \"rt:storage\";\n";
    const FILES: &str = "import { localRoute as serves } from \"rt:storage\";\nconst given = serves(files);\n";
    let images = format!("{IMAGES}export const GET = imageRoute({{ source }});\n");
    let files = format!(
        "{FILES}export const bodyLimit = 5;\nexport const GET = given;\nexport const PUT = given, POST = serves(files);\n"
    );
    let none = Vec::<String>::new();
    assert_eq!(wrong_with("_rt/img.ts", &images), none);
    assert_eq!(wrong_with("(group)/_rt/img/index.ts", &images), none);
    assert_eq!(wrong_with("_rt/storage/[...key].ts", &files), none);
    // Another address of the runtime has no handler that a project may give.
    let reserved = "route::reserved the addresses under `/_rt/` are of the runtime; rename the folder";
    for path in ["_rt/image.ts", "_rt/img/[id].ts", "_rt/storage/index.ts", "_rt/health.ts"] {
        assert_eq!(wrong_with(path, &images), [reserved], "{path}");
    }
}

#[test]
fn another_handler_at_the_address_of_the_images_is_an_error() {
    let expected = "route::reserved each method of this address of the runtime is a `imageRoute(…)` of `rt:storage`";
    let imported = "import { imageRoute } from \"rt:storage\";\n";
    for text in [
        "",
        "export const GET = () => new Response(\"\");",
        "export function GET() { return new Response(\"\"); }",
        "import { imageRoute } from \"./own.ts\";\nexport const GET = imageRoute({});",
        &format!("{imported}export const GET = imageRoute({{}});\nexport const POST = () => new Response(\"\");"),
        &format!("{imported}export const GET = imageRoute({{}});\nexport function PUT() {{}}"),
        &format!("{imported}const all = imageRoute({{}});\nexport {{ all as GET }};"),
        &format!("{imported}export const images = imageRoute({{}});"),
        &format!("{imported}export const GET = ;"),
    ] {
        assert_eq!(wrong_with("_rt/img.ts", text), [expected], "{text}");
    }
    // The files of a bucket have another one.
    assert_eq!(
        wrong_with("_rt/storage/[...key].ts", &format!("{imported}export const GET = imageRoute({{}});")).len(),
        1
    );
}

#[test]
fn the_routes_of_a_host_go_together() {
    let files = [
        "src/routes/(host=b.test)/a.ts",
        "src/routes/(host=api.a.test)/(group)/a.ts",
        "src/routes/(host=api.a.test)/index.ts",
        "src/routes/a.ts",
    ];
    let mut found = entries(&project(&files), "/p");
    let routes: Vec<_> = found.routes.iter().map(|r| (r.host.as_deref(), r.pattern.as_str())).collect();
    assert_eq!(routes, [(None, "/a"), (Some("api.a.test"), "/"), (Some("api.a.test"), "/a"), (Some("b.test"), "/a")]);
    found.check_hosts(&["b.test", "api.a.test"]);
    assert_eq!(found.diagnostics, []);
    found.check_hosts(&["b.test"]);
    let wrong: Vec<_> = found.diagnostics.iter().map(|d| (d.code, d.file.as_str())).collect();
    assert_eq!(wrong, [(ROUTE_HOST, files[2]), (ROUTE_HOST, files[1])]);
}

#[test]
fn a_folder_of_a_host_has_its_place_and_its_form() {
    for (file, expected) in [
        ("src/routes/api/(host=a.test)/x.ts", "directly in"),
        ("src/routes/(host=a.test)/(host=b.test)/middleware.ts", "directly in"),
        ("src/routes/(host=)/x.ts", "is no host"),
        ("src/routes/(host=A.test)/x.ts", "is no host"),
        ("src/routes/(host=a.test:80)/x.ts", "is no host"),
    ] {
        let found = entries(&project(&[file]), "/p").diagnostics;
        assert_eq!(found.len(), 1, "{file}");
        assert!(found[0].code == ROUTE_HOST && found[0].message.contains(expected), "{}", found[0].message);
    }
}

#[test]
fn a_project_without_src_has_no_entries() {
    let found = entries(&MemoryProvider::default(), "/p");
    assert!(found.entries.is_empty() && found.routes.is_empty() && found.diagnostics.is_empty());
}

#[test]
fn a_link_back_to_a_parent_folder_is_walked_once() {
    let mut p = project(&["src/main.ts", "src/routes/index.tsx"]);
    p.insert_link("/p/src/routes/again", "..");
    p.insert_link("/p/tests/loop", ".");
    let found = entries(&p, "/p");
    let paths: Vec<&str> = found.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["src/main.ts", "src/routes/index.tsx"]);
}
