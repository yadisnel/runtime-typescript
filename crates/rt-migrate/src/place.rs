//! The specifiers between the files of a project.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The names that a file imports from each module; that of a type starts with `type `.
pub type Imports = BTreeMap<String, BTreeSet<String>>;

const TYPE: &str = "type ";

/// The imports of a file, those of the modules of rt before those of the project.
pub fn import_lines(imports: &Imports) -> String {
    let line = |(from, names): (&String, &BTreeSet<String>)| {
        let mut names: Vec<&str> = names.iter().map(String::as_str).collect();
        names.sort_unstable_by_key(|name| name.trim_start_matches(TYPE));
        let bare: Option<Vec<&str>> = names.iter().map(|name| name.strip_prefix(TYPE)).collect();
        let (word, names) = bare.map_or(("import", names), |bare| ("import type", bare));
        format!("{word} {{ {} }} from \"{from}\";\n", names.join(", "))
    };
    let (of_rt, own): (Vec<_>, Vec<_>) = imports.iter().partition(|(from, _)| from.starts_with("rt:"));
    of_rt.into_iter().chain(own).map(line).collect()
}

/// The specifier that a file at `from` has for the one at `to`.
pub fn specifier(from: &str, to: &str) -> String {
    let from: Vec<&str> = from.split('/').collect();
    let to: Vec<&str> = to.split('/').collect();
    let folder = &from[..from.len() - 1];
    let shared = folder.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = "../".repeat(folder.len() - shared);
    let start = if up.is_empty() { "./" } else { &up };
    format!("{start}{}", to[shared..].join("/"))
}

/// The ends of the files with code.
const CODE: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// The file without code, such as a style sheet, that `specifier` names from the file at `from`.
pub fn asset(from: &str, specifier: &str) -> Option<String> {
    let is_asset = Path::new(specifier).extension().is_some_and(|end| !CODE.iter().any(|code| end == *code));
    if is_asset { joined(from, specifier) } else { None }
}

/// Where a file of the old project goes when its framework does not say another place.
pub fn moved(path: &str) -> String {
    if path.starts_with("src/") { path.to_owned() } else { format!("src/{path}") }
}

/// The path of what `specifier` names from the file at `from`.
fn joined(from: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The file that `specifier` names from the file at `from`, among the ones that `is_there` knows.
pub fn resolved(from: &str, specifier: &str, is_there: impl Fn(&str) -> bool) -> Option<String> {
    let path = joined(from, specifier)?;
    let stem = path.strip_suffix(".js").unwrap_or(&path);
    let ends = ["", ".ts", ".mts", ".tsx", "/index.ts"];
    ends.iter().map(|end| format!("{stem}{end}")).find(|path| is_there(path))
}

#[cfg(test)]
mod tests {
    use super::{resolved, specifier};

    #[test]
    fn an_import_follows_its_file() {
        assert_eq!(specifier("src/routes/users/[id].ts", "src/handlers/users.ts"), "../../handlers/users.ts");
        assert_eq!(specifier("src/app.ts", "src/db.ts"), "./db.ts");
        let there = |path: &str| ["src/db.ts", "src/users/index.ts"].contains(&path);
        assert_eq!(resolved("src/routes/a.ts", "../db", there).as_deref(), Some("src/db.ts"));
        assert_eq!(resolved("src/app.ts", "./db.js", there).as_deref(), Some("src/db.ts"));
        assert_eq!(resolved("src/app.ts", "./users", there).as_deref(), Some("src/users/index.ts"));
        assert_eq!(resolved("src/app.ts", "../../db", there), None);
        assert_eq!(resolved("src/app.ts", "./other", there), None);
    }
}
