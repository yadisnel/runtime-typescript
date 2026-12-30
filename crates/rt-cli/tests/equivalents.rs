//! Every example of the table of equivalents compiles (016 FR-012, SC-004). They are checked together, each one as a
//! module of one project, `src/example_<row>.tsx`. One of several files is a project.

use rt_project::pool::deep;
use rtc_diag::equivalents::all;

#[path = "support/library.rs"]
mod library;

use library::checked;

/// The files of the example `text`, when it has several.
fn files_of(text: &str) -> Option<Vec<(String, String)>> {
    let parts = text.strip_prefix("// src/")?.split("\n// src/");
    let parts = parts.map(|part| part.split_once('\n').expect("a path and a text"));
    Some(parts.map(|(path, text)| (format!("src/{path}"), format!("{text}\n"))).collect())
}

#[test]
fn every_example_compiles() {
    let alone = all().iter().enumerate().filter(|(_, of)| files_of(of.example).is_none());
    let examples: Vec<(String, String)> =
        alone.map(|(row, of)| (format!("src/example_{row}.tsx"), of.example.to_owned())).collect();
    let imports = examples.iter().map(|(path, _)| format!("import {:?};\n", path.replace("src/", "./")));
    let main = ("src/main.ts".to_owned(), imports.collect::<String>());
    let files: Vec<(String, String)> = std::iter::once(main).chain(examples).collect();
    let (codes, output) = deep(|| checked(&files));
    assert!(codes.is_empty(), "{} problems:\n{output}", codes.len());
}

#[test]
fn every_example_with_several_files_compiles() {
    for mut files in all().iter().filter_map(|of| files_of(of.example)) {
        let imports = files.iter().map(|(path, _)| format!("import {:?};\n", path.replace("src/", "./")));
        // Only an application has server functions.
        let main = imports.collect::<String>() + "export default { fetch: () => new Response(\"\") };\n";
        files.push(("src/main.ts".to_owned(), main));
        let (codes, output) = deep(|| checked(&files));
        assert!(codes.is_empty(), "{files:?}\n{output}");
    }
}
