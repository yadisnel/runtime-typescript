//! What a registry reads of the archive that somebody uploads (061 FR-002, `rt unpack`).

use rt_json_core::to_string;
use rt_pkg::archive::pack;
use rt_pkg::unpack::Unpacked;

use rt_pkg_test::files;

const FULL: &str = r#"[package]
name = "@acme/dates"
version = "2.1.0"
description = "Days and hours"
license = "MIT"
repository = "https://git.example/acme/dates"
keywords = ["time", "calendar"]
rt = ">=1.0"
include = ["src/**", "README.md", "extra/*.txt"]

[dependencies]
"@acme/zones" = "^1.2"
small = { crate = "0.5" }

[publishing]
github = { repository = "acme/dates", workflow = "release.yml" }
"#;

fn read(list: &[(&str, &str)]) -> Result<Unpacked, String> {
    Unpacked::of(&pack(&files(list)).expect("an archive"))
}

/// Why an archive with this manifest and another file is refused.
fn refused(manifest: &str, path: &str) -> String {
    read(&[("rt.toml", manifest), (path, "")]).expect_err(manifest)
}

fn package(lines: &str) -> String {
    format!("[package]\nname = \"@acme/dates\"\nversion = \"1.0.0\"\n{lines}\n")
}

#[test]
fn an_archive_says_what_its_manifest_has() {
    let found = read(&[("rt.toml", FULL), ("README.md", "# Dates\n"), ("src/mod.ts", "export {};\n")]);
    let found = found.expect("a package");
    let expected = format!(
        "{{\"name\":\"@acme/dates\",\"version\":\"2.1.0\",\"description\":\"Days and hours\",\"license\":\"MIT\",\
         \"repository\":\"https://git.example/acme/dates\",\"keywords\":[\"time\",\"calendar\"],\"rt\":\">=1.0\",\
         \"dependencies\":{{\"@acme/zones\":\"^1.2\"}},\"readme\":\"# Dates\\n\",\
         \"publisher\":{{\"repository\":\"acme/dates\",\"workflow\":\"release.yml\"}},\
         \"files\":[{{\"path\":\"README.md\",\"size\":8}},{{\"path\":\"rt.toml\",\"size\":{}}},\
         {{\"path\":\"src/mod.ts\",\"size\":11}}]}}",
        FULL.len()
    );
    assert_eq!(to_string(&found.json()).expect("JSON"), expected);
    assert_eq!(found.files.len(), 3);
}

#[test]
fn what_a_manifest_leaves_out_is_empty() {
    let found = read(&[("rt.toml", &package("")), ("src/mod.ts", "")]).expect("a package");
    let text = to_string(&found.json()).expect("JSON");
    let start = "{\"name\":\"@acme/dates\",\"version\":\"1.0.0\",\"description\":\"\",\"license\":\"\",\"repository\":\"\",\
                 \"keywords\":[],\"rt\":\"*\",\"dependencies\":{},\"readme\":\"\",\"publisher\":null,";
    assert!(text.starts_with(start), "{text}");
}

#[test]
fn a_file_that_rt_publish_does_not_take_is_refused() {
    for path in ["notes.txt", ".env", "src/.env", "src/.git/config", "dist/app", "node_modules/a.ts"] {
        let everything = package("include = [\"**\"]");
        let manifest = if path == "notes.txt" { package("") } else { everything };
        let why = refused(&manifest, path);
        assert!(why.contains(&format!("has the file `{path}`, which")), "{path}: {why}");
    }
}

#[test]
fn a_manifest_that_no_registry_takes_is_refused() {
    let other = "[package]\nname = \"dates\"\nversion = \"1.0.0\"\n";
    let long = format!("description = \"{}\"", "a".repeat(301));
    for (manifest, why) in [
        (other.to_owned(), "has no scope"),
        ("[package]\nname = \"@acme/Dates\"\nversion = \"1.0.0\"\n".to_owned(), "starts with a letter"),
        ("[server]\nport = 1\n".to_owned(), "has no `[package]`"),
        ("[package".to_owned(), "has a wrong `rt.toml`"),
        (package("[dependencies]\nzones = { path = \"../zones\" }"), "needs `zones` from another place"),
        (
            package("[dependencies]\nzones = { git = \"https://a/b\", tag = \"v1\" }"),
            "needs `zones` from another place",
        ),
        (
            package("[dependencies]\nzones = { version = \"1\", registry = \"ours\" }"),
            "needs `zones` from another place",
        ),
        (package("[dev-dependencies]\nzones = \"1\""), "has `[dev-dependencies]`"),
        (package("keywords = [\"a\", \"\"]"), "`package.keywords`"),
        (package("keywords = \"time\""), "`package.keywords`"),
        (package("rt = \"new\""), "`package.rt`"),
        (package(&long), "`package.description`"),
        (package("[publishing]\ngithub = { repository = \"acme\", workflow = \"a.yml\" }"), "`publishing.github`"),
        (package("[publishing]\ngithub = { repository = \"a/b\", workflow = \"../a.yml\" }"), "`publishing.github`"),
    ] {
        let found = refused(&manifest, "src/mod.ts");
        assert!(found.contains(why), "{manifest}: {found}");
    }
    let bare = read(&[("src/mod.ts", "")]).expect_err("no manifest");
    assert!(bare.contains("has no `rt.toml`"), "{bare}");
    let wrong = Unpacked::of(b"nothing").expect_err("no archive");
    assert!(wrong.contains("has a wrong archive"), "{wrong}");
}

#[test]
fn a_readme_is_a_text_of_a_size_that_a_page_shows() {
    let long = "a".repeat((512 << 10) + 1);
    let why = read(&[("rt.toml", &package("")), ("README.md", &long)]).expect_err("too long");
    assert!(why.contains("512 KiB"), "{why}");
    let mut list = files(&[("rt.toml", &package(""))]);
    list.insert("README.md".to_owned(), vec![0xff]);
    let why = Unpacked::of(&pack(&list).expect("an archive")).expect_err("no text");
    assert!(why.contains("UTF-8"), "{why}");
}
