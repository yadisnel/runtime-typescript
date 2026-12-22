//! Every example of the table of equivalents compiles (016 FR-012, SC-004). They are checked together, each one as a
//! module of one project, `src/example_<row>.tsx`.

use rt_project::pool::deep;
use rtc_diag::equivalents::all;

#[path = "support/library.rs"]
mod library;

use library::checked;

#[test]
fn every_example_compiles() {
    let imports: Vec<String> = (0..all().len()).map(|row| format!("import \"./example_{row}\";\n")).collect();
    let examples = all().iter().enumerate();
    let examples = examples.map(|(row, of)| (format!("src/example_{row}.tsx"), of.example.to_owned()));
    let files: Vec<(String, String)> =
        std::iter::once(("src/main.ts".to_owned(), imports.concat())).chain(examples).collect();
    let (codes, output) = deep(|| checked(&files));
    assert!(codes.is_empty(), "{} problems:\n{output}", codes.len());
}
