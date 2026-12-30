//! What the router says of the texts of Markdown (069 FR-005), the icons and the social images (068 FR-002, FR-005) of
//! `src/routes/`.

use rtc_resolve::entries::entries;
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::router::{Router, router};
use rtc_resolve::rules::Context;

const PAGE: &str = "export default () => 1;\n";

fn routed(files: &[(&str, &[u8])]) -> Router {
    let mut provider = MemoryProvider::default();
    for (path, bytes) in files {
        provider.insert_file(&format!("/p/src/routes/{path}"), bytes.to_vec());
    }
    let context = Context { project: "/p".to_owned(), toolchain: "/t".to_owned(), ..Context::default() };
    let found = entries(&provider, "/p");
    let graph = build(&provider, &context, &found);
    router(&graph, &found.routes, &found.slots).expect("a router")
}

fn assert_has(router: &Router, parts: &[&str]) {
    assert_eq!(router.diagnostics, []);
    for part in parts {
        assert!(router.text.contains(part), "{part}: {}", router.text);
    }
}

#[test]
fn the_sitemap_gets_the_pages_of_markdown_of_its_host() {
    let text = "export const metadata = {};\nexport default () => 1;\n";
    let router = routed(&[
        ("a.md.tsx", text.as_bytes()),
        ("b.mdx.tsx", PAGE.as_bytes()),
        ("c.tsx", PAGE.as_bytes()),
        ("[id]/d.md.tsx", PAGE.as_bytes()),
        ("(host=b.example)/e.md.tsx", PAGE.as_bytes()),
        ("sitemap.ts", PAGE.as_bytes()),
    ]);
    let at = router.text.split("metadata as METADATA$").nth(1).and_then(|rest| rest.split([' ', ',']).next());
    let listed = format!(", [{{ path: \"/a\", metadata: METADATA${} }}, {{ path: \"/b\" }}]);", at.expect("a page"));
    assert_has(&router, &[&listed]);
}

#[test]
fn a_page_has_the_icons_and_the_images_of_its_folders() {
    let image = "export const size = { width: 1, height: 1 };\nexport default () => 1;\n";
    let favicon = [&[0, 0, 1, 0, 1, 0, 16, 16][..], &[0; 14]].concat();
    let router = routed(&[
        ("_layout.tsx", b"export const metadata = {};\nexport default () => 1;\n"),
        ("apple-icon.png", b""),
        ("favicon.ico", &favicon),
        ("icon.svg", b""),
        ("books/icon.png", b""),
        ("books/[id]/index.tsx", PAGE.as_bytes()),
        ("books/[id]/opengraph-image.tsx", image.as_bytes()),
    ]);
    assert_has(
        &router,
        &[
            "import { socialImage } from \"rt:ui/social_route\";",
            "import ICON$1_0 from \"rt:icon/1/0\";",
            "{ pattern: \"/books/:id/opengraph-image.png\", methods: [\"GET\"], scope: -1 }",
            "[() => COVER_METADATA$0, () => ({ icons: [\
             { rel: \"apple-touch-icon\", url: ICON$1_0.url, type: ICON$1_0.type, \
             sizes: `${ICON$1_0.width}x${ICON$1_0.height}` }, \
             { url: ICON$1_1.url, type: ICON$1_1.type, sizes: \"16x16\" }, \
             { url: ICON$1_2.url, type: ICON$1_2.type, sizes: \"any\" }] }), \
             () => pictured(\"/books/:id/opengraph-image.png\", values, SIZE$",
        ],
    );
    // An icon of a folder with an address is a file like any other.
    assert!(!router.text.contains("$1_3"), "{}", router.text);
    let at = router.text.split("socialImage(SITE$").nth(1).expect("an image").split(',').next().expect("its number");
    let parts = [
        format!("import {{ default as SITE${at}, size as SIZE${at} }} from \"rt:route/{at}\";"),
        format!("const GET${at} =\n  socialImage(SITE${at}, {{ size: SIZE${at} }});"),
        format!("called(ctx, GET${at}, [\"id\"], values)"),
    ];
    assert_has(&router, &parts.each_ref().map(String::as_str));
}

#[test]
fn the_file_of_an_image_exports_what_draws_it() {
    let found = routed(&[("opengraph-image.tsx", b"export const size = 1;\n")]).diagnostics;
    let found: Vec<_> = found.iter().map(|one| (one.code, one.message.as_str())).collect();
    assert_eq!(found, [("route::site-file", "the file exports no social image by default")]);
}
