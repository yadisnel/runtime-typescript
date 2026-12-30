//! The declarations that a project gets for the official compiler (003 FR-025): one for each module of the library, all of
//! them files of declarations that parse.

use std::fs;
use std::path::{Path, PathBuf};

use rt_project::pool::deep;
use rt_project::types::{TYPES, write};
use rtc_syntax::parse::{FileKind, parse_file};

/// A folder of its own for the test `name`, empty.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("types").join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of a run before");
    }
    fs::create_dir_all(&folder).expect("the folder");
    folder
}

fn files(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() { files(&path, out) } else { out.push(path) }
    }
}

// covers 003/FR-025
#[test]
fn each_module_of_the_library_has_its_declarations() {
    let project = folder("library");
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std");
    deep(|| write(&project, &library, None)).expect("the declarations");
    let out = project.join(TYPES).join("rt");
    let modules = fs::read_dir(&library).expect("the library").map(|entry| entry.expect("a module").path());
    let modules: Vec<PathBuf> = modules.filter(|module| module.join("mod.ts").is_file()).collect();
    assert!(modules.len() > 3, "{modules:?}");
    for module in modules {
        let name = module.file_name().expect("a name").to_str().expect("UTF-8");
        let text = fs::read_to_string(out.join(format!("{name}.d.ts"))).expect(name);
        assert_eq!(text, format!("export * from \"./{name}/mod\";\n"));
        assert!(out.join(name).join("mod.d.ts").is_file(), "{name}");
    }
    let mut written = Vec::new();
    files(&out, &mut written);
    for path in written {
        let text = fs::read_to_string(&path).expect("a file");
        let parsed = deep(|| parse_file(text.as_bytes(), FileKind::Dts));
        assert!(parsed.program.is_some() && parsed.diagnostics.is_empty(), "{path:?}: {:?}", parsed.diagnostics);
        let without: Vec<&str> = text.lines().filter(|line| lacks_its_type(line)).collect();
        assert!(without.is_empty(), "{path:?} has declarations without a type: {without:?}");
    }
}

/// Whether `line` declares a constant or a member without a type, which the official compiler refuses. A private member
/// has none.
fn lacks_its_type(line: &str) -> bool {
    let line = line.trim();
    let words = ["export declare const ", "export declare let ", "static readonly ", "readonly ", "protected "];
    let name = words.iter().find_map(|word| line.strip_prefix(word)).and_then(|rest| rest.strip_suffix(';'));
    name.is_some_and(|name| name.chars().all(|letter| letter.is_alphanumeric() || "_$".contains(letter)))
}

#[test]
fn only_what_changes_is_written_and_what_is_gone_is_taken_away() {
    let (project, library) = (folder("project"), folder("toolchain"));
    let module = library.join("one/mod.ts");
    fs::create_dir_all(library.join("one")).expect("a module");
    fs::create_dir_all(library.join("rtx/two")).expect("an experimental module");
    fs::create_dir_all(library.join("lang")).expect("a folder that is no module");
    fs::create_dir_all(library.join("web")).expect("another one");
    fs::write(library.join("one/other.ts"), "export { FOUR } from \"../web/four.ts\";\n").expect("a file of a module");
    fs::write(library.join("web/four.ts"), "export const FOUR = 4;\n").expect("a file that a module names");
    fs::write(&module, "export const ONE = 1;\n").expect("a module");
    fs::write(library.join("rtx/two/mod.ts"), "export const TWO = 2;\n").expect("a module");
    fs::write(library.join("lang/array.ts"), "export const THREE = 3;\n").expect("a file");
    deep(|| write(&project, &library, None)).expect("the declarations");
    let mut written = Vec::new();
    files(&project, &mut written);
    written.sort();
    let types = project.join(TYPES);
    let expected =
        ["rtx/two/mod.d.ts", "rtx/two.d.ts", "rt/one/mod.d.ts", "rt/one/other.d.ts", "rt/one.d.ts", "rt/web/four.d.ts"];
    let mut expected = expected.map(|path| types.join(path));
    expected.sort();
    assert_eq!(written, expected);

    let mut permissions = fs::metadata(&written[1]).expect("a file").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&written[1], permissions).expect("a file that nobody writes");
    fs::write(&module, "export const ONE = 10;\n").expect("a module that changes");
    deep(|| write(&project, &library, None)).expect("the declarations again");
    let text = fs::read_to_string(&written[0]).expect("a file");
    assert_eq!(text, "export declare const ONE = 10;\n\nexport {};\n");

    fs::remove_dir_all(library.join("rtx/two")).expect("a module that goes");
    deep(|| write(&project, &library, None)).expect("the declarations of what is left");
    assert!(!expected[4].exists() && !expected[5].exists());
}

// covers 067/FR-005
#[test]
fn the_routes_of_the_program_take_the_place_of_those_of_the_library() {
    let (project, library) = (folder("routed"), folder("routes"));
    fs::create_dir_all(library.join("ui")).expect("a module");
    fs::write(library.join("ui/mod.ts"), "export type { RoutePath } from \"./routes.ts\";\n").expect("a module");
    fs::write(library.join("ui/routes.ts"), "export type RoutePath = string;\n").expect("a file of it");
    let written = || fs::read_to_string(project.join(TYPES).join("rt/ui/routes.d.ts")).expect("the declarations");
    deep(|| write(&project, &library, Some("export type RoutePath = \"/\";\n"))).expect("the declarations");
    assert!(written().starts_with("export type RoutePath = \"/\";\n"), "{}", written());
    deep(|| write(&project, &library, None)).expect("the declarations again");
    assert!(written().starts_with("export type RoutePath = string;\n"), "{}", written());
}
