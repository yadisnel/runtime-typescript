//! Generates the enum of the codes from the pages of `catalogue/` (016 FR-004): a code without a page has no variant,
//! so a crate that names it does not compile. It generates the rows of `equivalents.toml` too (FR-012). A page or a row
//! with something wrong fails the build with its place.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rt_toml::tree::{Table, Value, parse};

#[path = "src/page.rs"]
mod page;

fn main() {
    println!("cargo::rerun-if-changed=catalogue");
    println!("cargo::rerun-if-changed=src/page.rs");
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets the folder")).join("catalogue");
    let folder = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets the folder"));
    for (name, generated) in [("codes.rs", generate(&root)), ("equivalents.rs", equivalents(&root))] {
        let out = folder.join(name);
        let generated = generated.unwrap_or_else(|error| panic!("{error}"));
        std::fs::write(&out, generated).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
    }
}

/// The fields of a row of `equivalents.toml` that are one text.
const TEXTS: [&str; 4] = ["framework", "rt", "notes", "example"];

/// The rows of `equivalents.toml` as Rust source.
fn equivalents(root: &Path) -> Result<String, String> {
    let path = root.join("equivalents.toml");
    let wrong = |error: String| format!("{}: {error}", path.display());
    let text = std::fs::read_to_string(&path).map_err(|error| wrong(error.to_string()))?;
    let table = parse(&text).map_err(|errors| wrong(format!("{errors:?}")))?;
    let Some(Value::Array(rows)) = table.get("equivalent").map(|item| &item.value) else {
        return Err(wrong("there are no rows".to_owned()));
    };
    let mut out = format!("static ROWS: [Equivalent; {}] = [\n", rows.len());
    for row in rows {
        let line = text[..row.span.start].lines().count() + 1;
        let Value::Table(fields) = &row.value else { return Err(wrong(format!("line {line}: a row is a table"))) };
        out.push_str(&equivalent(fields).map_err(|error| wrong(format!("line {line}: {error}")))?);
    }
    Ok(out + "];\n")
}

/// A row as Rust source.
fn equivalent(fields: &Table) -> Result<String, String> {
    let text = |name: &str, value: &Value| match value {
        Value::String(text) if !text.trim().is_empty() => Ok(text.clone()),
        _ => Err(format!("`{name}` is a text that is not empty")),
    };
    if let Some((key, _)) = fields.iter().find(|(key, _)| key.name != "from" && !TEXTS.contains(&key.name.as_str())) {
        return Err(format!("a row has no `{}`", key.name));
    }
    let Some(Value::Array(from)) = fields.get("from").map(|item| &item.value) else {
        return Err("`from` is a list of names".to_owned());
    };
    let from = from.iter().map(|item| text("from", &item.value)).collect::<Result<Vec<_>, _>>()?;
    if from.is_empty() {
        return Err("`from` has at least one name".to_owned());
    }
    let mut out = format!("    Equivalent {{ from: &{from:?}");
    for name in TEXTS {
        let item = fields.get(name).ok_or_else(|| format!("a row needs `{name}`"))?;
        let _ = write!(out, ", {name}: {:?}", text(name, &item.value)?);
    }
    Ok(out + " },\n")
}

/// The names in a folder, in the order of the codes: `css.md` goes before `css-class.md`.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let wrong = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(wrong)? {
        out.push(entry.map_err(wrong)?.file_name().to_string_lossy().into_owned());
    }
    out.sort_unstable_by(|a, b| a.trim_end_matches(".md").cmp(b.trim_end_matches(".md")));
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
