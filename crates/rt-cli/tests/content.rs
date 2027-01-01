//! The content of a project: the collections with their types, the texts of MDX as modules, and what is wrong with
//! either, in the file that somebody wrote.

use std::fs;
use std::path::Path;

use rt_project::analysis::{Analysis, analyse};
use rt_project::manifest;
use rt_project::pool::{Threads, deep};
use rt_project::project::Project;
use rtc_diag::{Report, terminal};
use rtc_resolve::provider::MemoryProvider;

const MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";
const POSTS: &str = r#"import { defineCollection } from "rt:content";

interface Post {
  title: string;
  date: Date;
}

export const posts = defineCollection<Post>({ dir: "content/posts", format: "md" });
export const titles: string[] = posts.all().map((post) => post.data.title);
"#;
const POST: &str = "---\ntitle: One\ndate: 2026-01-02\n---\n# Hello\n\nSome *text*.\n";

fn library(folder: &Path, to: &Path, files: &mut MemoryProvider) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        let to = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            library(&path, &to, files);
        } else {
            files.insert_file(&to.to_string_lossy(), fs::read(&path).expect("a file of the library"));
        }
    }
}

fn analysed(files: &[(&str, &str)]) -> Analysis {
    let mut provider = MemoryProvider::default();
    for (path, text) in files {
        provider.insert_file(&format!("/p/{path}"), text.as_bytes().to_vec());
    }
    // The toolchain is the folder above the one of the program that runs, as for `rt` in its `bin/`.
    let program = std::env::current_exe().and_then(fs::canonicalize).expect("the program of the tests");
    let toolchain = program.ancestors().nth(2).expect("the folder of the build").join("std");
    library(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std"), &toolchain, &mut provider);
    let manifest = files.iter().find(|(path, _)| *path == "rt.toml").map_or(MANIFEST, |(_, text)| text);
    let project = Project { folder: "/p".into(), manifest: manifest::read(manifest, 0).expect("a right manifest") };
    deep(|| analyse(&project, &[], Threads(1), &provider)).expect("a project")
}

/// What `rt check` prints for a project.
fn printed(files: &[(&str, &str)]) -> String {
    let Analysis { found, sources, .. } = analysed(files);
    terminal::render(&Report::new(found), &sources, false)
}

fn assert_right(files: &[(&str, &str)]) {
    let printed = printed(files);
    assert!(!printed.contains("error[") && !printed.contains("warning["), "{printed}");
}

/// The code of a module of the project.
fn source(files: &[(&str, &str)], path: &str) -> String {
    let analysis = analysed(files);
    let module = analysis.graph.modules.iter().find(|module| module.path == path).expect("a module");
    module.text().to_owned()
}

#[test]
fn a_collection_has_the_files_of_its_folder_with_their_types() {
    let second = "---\ntitle: Two\ndate: 2026-02-03\n---\n";
    let files = [
        ("src/main.ts", POSTS),
        ("content/posts/one.md", POST),
        ("content/posts/2026/two.md", second),
        ("content/posts/notes.txt", "not a post"),
    ];
    assert_right(&files);
    let source = source(&files, "src/main.ts");
    assert!(source.starts_with(POSTS), "{source}");
    let [two, one] = ["slug: \"2026/two\"", "slug: \"one\""].map(|slug| source.find(slug).expect(slug));
    assert!(two < one, "{source}");
    assert!(source.contains("headings: [{ depth: 1, text: \"Hello\", id: \"hello\" }]"), "{source}");
    assert!(source.contains("<h1 id=\\\"hello\\\">Hello</h1>\\n<p>Some <em>text</em>.</p>"), "{source}");
    assert!(!source.contains("not a post"), "{source}");
}

#[test]
fn the_files_are_in_the_order_of_their_slugs() {
    let files = [
        ("src/main.ts", POSTS),
        ("content/posts/one.md", POST),
        ("content/posts/one-more.md", POST),
        ("content/posts/one/a.md", POST),
    ];
    let source = source(&files, "src/main.ts");
    let slugs: Vec<&str> = source.split("{ slug: \"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
    assert_eq!(slugs, ["one", "one-more", "one/a"]);
}

#[test]
fn the_types_of_the_data_are_those_of_the_collection() {
    let wrong = POSTS.replace("titles: string[]", "titles: number[]");
    let printed = printed(&[("src/main.ts", &wrong), ("content/posts/one.md", POST)]);
    assert!(printed.contains("error[type::not-assignable]"), "{printed}");
    assert!(printed.contains("src/main.ts:9:14"), "{printed}");
}

#[test]
fn a_head_that_is_not_right_is_told_in_its_file() {
    let broken = "---\ntitle: One\ndate: [2026\n---\nText\n";
    let printed = printed(&[("src/main.ts", POSTS), ("content/posts/one.md", broken)]);
    assert!(printed.contains("error[content::frontmatter]"), "{printed}");
    assert!(printed.contains("content/posts/one.md:"), "{printed}");
}

#[test]
fn a_call_that_the_build_cannot_read_is_an_error() {
    let wrong = [
        ("defineCollection<Post>(", "defineCollection("),
        ("\"content/posts\"", "folder"),
        ("\"content/posts\"", "\"../posts\""),
        ("\"md\"", "\"html\" as \"md\""),
    ];
    for (from, to) in wrong {
        let source = format!("const folder: string = \"content/posts\";\n{}", POSTS.replace(from, to));
        let printed = printed(&[("src/main.ts", &source)]);
        assert!(printed.contains("error[content::collection]"), "{to}: {printed}");
    }
}

#[test]
fn a_text_of_mdx_is_a_component() {
    let main = POSTS.replace("\"md\"", "\"mdx\"");
    let text = concat!(
        "---\ntitle: One\ndate: 2026-01-02\n---\nimport { Star } from \"../../src/star\";\n\n# Hello\n\n",
        "<Star of=\"a\" />\n",
    );
    let star = concat!(
        "import type { JSX } from \"rt:ui\";\n\n",
        "export function Star(props: { of: string }): JSX.Element {\n  return <b>{props.of}</b>;\n}\n",
    );
    assert_right(&[("src/main.ts", &main), ("src/star.tsx", star), ("content/posts/one.mdx", text)]);
    // A mistake is in the line of the text that has it.
    let wrong = text.replace("of=\"a\"", "of={1}");
    let shown = printed(&[("src/main.ts", &main), ("src/star.tsx", star), ("content/posts/one.mdx", &wrong)]);
    assert!(shown.contains("error[type::not-assignable]"), "{shown}");
    assert!(shown.contains("content/posts/one.mdx:9:"), "{shown}");
    let open = text.replace("<Star of=\"a\" />", "<Star of=\"a\">");
    let shown = printed(&[("src/main.ts", &main), ("src/star.tsx", star), ("content/posts/one.mdx", &open)]);
    assert!(shown.contains("error[content::mdx]"), "{shown}");
    assert!(shown.contains("content/posts/one.mdx:9:"), "{shown}");
}

#[test]
fn a_folder_writes_its_elements_with_its_components() {
    let components = r#"import type { MdxComponents } from "rt:content";

export const components: MdxComponents = {
  h1: (props) => <h1 class="title" id={props.id}>{props.children}</h1>,
  em: ({ children }) => <i>{children}</i>,
};
"#;
    let every = concat!(
        "---\ntitle: One\ndate: 2026-01-02\n---\n# Hello\n\n3. a *b*\n\n- [x] done\n\n| a |\n|:-:|\n",
        "| `b` |\n\n![c](d.png)[^1]\n\n[^1]: note\n",
    );
    for (format, file) in [("md", "content/posts/one.md"), ("mdx", "content/posts/one.mdx")] {
        let main = POSTS.replace("\"md\"", &format!("\"{format}\""));
        let files = [("src/main.ts", main.as_str()), ("content/mdx-components.tsx", components), (file, every)];
        assert_right(&files);
        let page = source(&files, &format!("{file}.tsx"));
        assert!(page.contains("<mdxComponents.h1 id=\"hello\">"), "{page}");
        assert!(page.contains("from \"../mdx-components.tsx\""), "{page}");
    }
}

#[test]
fn components_that_the_build_cannot_read_are_an_error() {
    let wrong = [
        "const components = { h1: \"h2\" };\nexport { components };\n",
        "const more = {};\nexport const components = { ...more };\n",
        "export const components = { [\"h1\"]: \"h2\" };\n",
        "export const other = {};\n",
    ];
    for components in wrong {
        let files =
            [("src/main.ts", POSTS), ("content/mdx-components.tsx", components), ("content/posts/one.md", POST)];
        let shown = printed(&files);
        assert!(shown.contains("error[content::mdx]"), "{components}: {shown}");
        assert!(shown.contains("content/mdx-components.tsx:"), "{components}: {shown}");
    }
}

#[test]
fn the_tags_of_a_text_are_text_unless_the_manifest_allows_them() {
    let post = format!("{POST}\n<b>bold</b>\n");
    let shown = source(&[("src/main.ts", POSTS), ("content/posts/one.md", &post)], "src/main.ts");
    assert!(shown.contains("&lt;b&gt;bold"), "{shown}");
    let manifest = format!("{MANIFEST}\n[content]\nallow_html = true\n");
    let files = [("rt.toml", manifest.as_str()), ("src/main.ts", POSTS), ("content/posts/one.md", &post)];
    let shown = source(&files, "src/main.ts");
    assert!(shown.contains("<b>bold</b>"), "{shown}");
}

#[test]
fn a_text_of_the_routes_is_a_page_with_its_metadata() {
    let sitemap = "import type { SitemapEntry } from \"rt:http\";\n\n\
        export default function sitemap(): SitemapEntry[] {\n  return [];\n}\n";
    let head = "---\ntitle: Start\nopenGraph:\n  type: article\n---\n# Start\n";
    let own = "export const metadata = { title: \"More\" };\n\n# More {metadata.title}\n";
    let files = [
        ("src/routes/sitemap.ts", sitemap),
        ("src/routes/docs/start.md", head),
        ("src/routes/docs/index.mdx", own),
        ("src/routes/[lang]/about.md", "About\n"),
        ("src/routes/docs/mdx-components.tsx", "export const components = {};\n"),
    ];
    assert_right(&files);
    let analysis = analysed(&files);
    let router = analysis.checked.program.modules.iter().find(|module| module.name.contains("router"));
    assert!(router.is_some(), "{:?}", analysis.checked.program.modules.iter().map(|one| &one.name).collect::<Vec<_>>());
    let page = source(&files, "src/routes/docs/start.md.tsx");
    assert!(page.contains("export const metadata: MdxMetadata = comptime("), "{page}");
    let broken = head.replace("type: article", "type: [article");
    let shown = printed(&[("src/routes/docs/start.md", &broken)]);
    assert!(shown.contains("error[content::frontmatter]"), "{shown}");
    assert!(shown.contains("src/routes/docs/start.md:"), "{shown}");
}

#[test]
fn a_file_of_json_or_yaml_is_data() {
    for (format, file, text) in [
        ("json", "content/posts/one.json", "{\"title\":\"One\",\"date\":\"2026-01-02\"}"),
        ("yaml", "content/posts/one.yml", "title: One\ndate: 2026-01-02\n"),
        ("yaml", "content/posts/one.yaml", "---\ntitle: One\ndate: 2026-01-02\n"),
    ] {
        let main = POSTS.replace("\"md\"", &format!("\"{format}\""));
        let files = [("src/main.ts", main.as_str()), (file, text)];
        assert_right(&files);
        let source = source(&files, "src/main.ts");
        assert!(source.contains(r#"\"title\":\"One\""#), "{source}");
        let shown = printed(&[("src/main.ts", &main), (file, "\n{")]);
        assert!(shown.contains("error[content::frontmatter]") && shown.contains(file), "{shown}");
    }
}
