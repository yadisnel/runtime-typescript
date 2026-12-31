//! The assets of a program in `rt build`: in the executable, next to it or for a CDN.

mod support;
mod toolchain;

use std::os::unix::fs::MetadataExt as _;

use rt_object::read::elf::ElfFile;
use support::{Project, Ran};
use toolchain::install;

const MAIN: &str = "import logo from \"./logo.png\";\nimport styles from \"./card.module.css\";\n\
    import text from \"./long.txt\";\nimport data from \"./data.json\" with { type: \"json\" };\n\
    export default { fetch(): string { return logo.url + styles.card + text.url + data.name; } };\n";

fn app(build: &str) -> Project {
    let project = Project::app(&[
        ("src/main.ts", MAIN),
        ("src/card.module.css", ".card { color: red; }"),
        ("src/long.txt", &"a long text ".repeat(20)),
        ("src/data.json", "{ \"name\": \"a\" }"),
    ]);
    project.write("src/logo.png", include_bytes!("../../rt-image/tests/vectors/source-45x35.png"));
    project.write("rt.toml", format!("{}\n{build}", support::MANIFEST).as_bytes());
    install(&project);
    project
}

fn built(project: &Project, options: &str) -> String {
    let ran = project.rt(&format!("build --target linux-arm64 {options}"));
    assert_eq!(ran.code, 0, "{}", ran.err);
    ran.err
}

/// The names of the files next to the executable.
fn beside(project: &Project) -> Vec<String> {
    let Ok(folder) = std::fs::read_dir(project.0.join("dist/app.assets")) else { return Vec::new() };
    let mut names: Vec<String> =
        folder.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The start of each name, before its hash.
fn stems(names: &[String]) -> Vec<&str> {
    names.iter().map(|name| name.split('.').next().unwrap_or_default()).collect()
}

/// The content of the section of the assets.
fn section(project: &Project) -> Vec<u8> {
    let executable = std::fs::read(project.0.join("dist/app")).expect("the executable");
    let file = ElfFile::parse(&executable).expect("an executable");
    let section = file.sections().section_by_name(b".rt_assets").expect("the section").1;
    section.data(file.data()).expect("its bytes").to_vec()
}

fn has(bytes: &[u8], text: &str) -> bool {
    bytes.windows(text.len()).any(|part| part == text.as_bytes())
}

#[test]
fn the_small_files_are_in_the_executable_and_the_large_ones_are_next_to_it() {
    let project = app("[build]\ninline_max = \"100 B\"\n");
    built(&project, "");
    let section = section(&project);
    assert!(section.starts_with(b"rtassets") && has(&section, "{color:red}"));
    let names = beside(&project);
    assert_eq!(stems(&names), ["logo", "long", "long", "long"], "{names:?}");
    assert!(
        !has(&section, "a long text")
            && names.iter().all(|name| has(&section, name.trim_end_matches(".gz").trim_end_matches(".br")))
    );
}

#[test]
fn all_of_them_or_none_are_in_the_executable() {
    let project = app("[build]\nembed = \"none\"\n");
    built(&project, "");
    assert_eq!(stems(&beside(&project)), ["card", "logo", "long", "long", "long"]);
    assert!(!has(&section(&project), "{color:red}"));
    project.write("rt.toml", format!("{}\n[build]\nembed = \"all\"\n", support::MANIFEST).as_bytes());
    built(&project, "");
    assert!(!project.0.join("dist/app.assets").exists());
    assert!(has(&section(&project), "a long text"));
}

#[test]
fn a_cdn_gets_every_file_with_their_list() {
    let project = app("");
    built(&project, "--cdn https://cdn.example.com/x");
    let list = std::fs::read_to_string(project.0.join("dist/app.assets/manifest.json")).expect("the list");
    let names = beside(&project);
    let plain: Vec<&String> =
        names.iter().filter(|name| !["gz", "br"].contains(&name.rsplit('.').next().unwrap_or_default())).collect();
    assert_eq!(plain.len(), 4, "{names:?}");
    for name in plain.iter().filter(|name| **name != "manifest.json") {
        assert!(list.contains(&format!("\"https://cdn.example.com/x/_a/{name}\"")), "{name}: {list}");
    }
    // Without it, the manifest is not there any more.
    built(&project, "");
    assert_eq!(beside(&project), [""; 0]);
    let nothing = project.rt("build --target linux-arm64 --quiet");
    assert_eq!(nothing, Ran::new(0, "", ""));
    for wrong in ["cdn.example.com", "https://", "https:///x", "https://a.test/\")"] {
        project.write("rt.toml", format!("{}\n[build.assets]\ncdn = '{wrong}'\n", support::MANIFEST).as_bytes());
        let ran = project.rt("build --target linux-arm64");
        assert!(ran.code == 2 && ran.err.contains("is not the address of a CDN"), "{wrong}: {}", ran.err);
    }
}

#[test]
fn an_asset_that_changes_is_built_again() {
    let project = app("");
    built(&project, "");
    assert!(built(&project, "").contains("up to date"));
    project.write("src/card.module.css", b".card { color: blue; }");
    assert!(!built(&project, "").contains("up to date"));
    assert!(has(&section(&project), "{color:blue}"));
}

#[test]
fn an_image_is_made_once() {
    let project = app("");
    built(&project, "");
    let folder = project.0.join(".rt/cache/v1/asset");
    // The cache writes each entry in a new file, so an image that is made again has another number.
    let kept = || {
        let entries = std::fs::read_dir(&folder).expect("the cache").map(|entry| entry.expect("an entry"));
        let mut kept: Vec<_> = entries.map(|entry| (entry.file_name(), entry.metadata().expect("it").ino())).collect();
        kept.sort();
        kept
    };
    let first = kept();
    assert_eq!(first.len(), 1, "the placeholder: no page asks for another width");
    project.write("src/main.ts", MAIN.replace("data.name", "data.name + text.url").as_bytes());
    assert!(!built(&project, "").contains("up to date"), "the program is another one");
    assert_eq!(kept(), first);
    project.write("src/card.module.css", b".card { color: blue; }");
    built(&project, "");
    assert_eq!(kept(), first);
    // They stay in another place, so the new ones cannot have their numbers.
    std::fs::rename(&folder, project.0.join("before")).expect("the images");
    project.write("src/card.module.css", b".card { color: green; }");
    built(&project, "");
    assert_ne!(kept(), first, "an image that is made again is seen");
}
