//! Generates the enum of the codes from the pages of `catalogue/` (016 FR-004): a code without a page has no variant,
//! so a crate that names it does not compile. A page with something wrong fails the build with its path.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[path = "src/page.rs"]
mod page;

fn main() {
    println!("cargo::rerun-if-changed=catalogue");
    println!("cargo::rerun-if-changed=src/page.rs");
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets the folder")).join("catalogue");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets the folder")).join("codes.rs");
    let generated = generate(&root).unwrap_or_else(|error| panic!("{error}"));
    std::fs::write(&out, generated).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
}

/// The names in a folder, sorted.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let wrong = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(wrong)? {
        out.push(entry.map_err(wrong)?.file_name().to_string_lossy().into_owned());
    }
    out.sort_unstable();
    Ok(out)
}

/// `strict` and `for-in` as `StrictForIn`.
fn variant(family: &str, name: &str) -> String {
    let mut out = String::new();
    for word in family.split('-').chain(name.split('-')) {
        let mut chars = word.chars();
        out.extend(chars.next().map(|c| c.to_ascii_uppercase()));
        out.push_str(chars.as_str());
    }
    out
}

fn generate(root: &Path) -> Result<String, String> {
    let (mut variants, mut entries) = (String::new(), String::new());
    let mut count = 0;
    for family in names(root)?.iter().filter(|name| root.join(name).is_dir()) {
        for file in names(&root.join(family))? {
            let path = root.join(family).join(&file);
            let wrong = |error: String| format!("{}: {error}", path.display());
            let name = file.strip_suffix(".md").ok_or_else(|| wrong("a page ends in .md".to_owned()))?;
            let text = std::fs::read_to_string(&path).map_err(|error| wrong(error.to_string()))?;
            let page = page::parse(&text).map_err(wrong)?;
            let variant = variant(family, name);
            let _ = writeln!(variants, "    /// `{family}::{name}`.\n    {variant},");
            let severity = format!("Severity::{}", self::variant(&page.severity, ""));
            let _ = writeln!(
                entries,
                "    Entry {{ code: Code::{variant}, name: {:?}, severity: {severity}, summary: {:?}, help: {:?}, \
                 page: {:?} }},",
                format!("{family}::{name}"),
                page.summary,
                page.help,
                page.text
            );
            count += 1;
        }
    }
    Ok(format!(
        "/// A code of the catalogue.\n#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         pub enum Code {{\n{variants}}}\n\nstatic ENTRIES: [Entry; {count}] = [\n{entries}];\n"
    ))
}
