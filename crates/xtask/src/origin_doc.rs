//! Reading `docs/origin.md`: which crates are copied, which are imported, and the file inventory (D-046).

use std::collections::BTreeMap;
use std::path::Path;

/// One row of a file inventory table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryRow {
    /// SHA-256 recorded at copy time.
    pub sha256: String,
    /// `kept`, `adapted` or `removed`.
    pub state: String,
}

/// What `docs/origin.md` says about the workspace.
#[derive(Debug, Default)]
pub struct Origin {
    /// Crates copied from `TeselaDB` or the common crates.
    pub copied: Vec<String>,
    /// Crates imported from reference implementations.
    pub imported: Vec<String>,
    /// Inventory rows by destination path.
    pub inventory: BTreeMap<String, InventoryRow>,
}

impl Origin {
    /// The row that covers `path`: its own, or the row of the longest folder (a destination ending in `/`) that
    /// holds it, with the destination of that row.
    #[must_use]
    pub fn row_for(&self, path: &str) -> Option<(&str, &InventoryRow)> {
        if let Some((key, row)) = self.inventory.get_key_value(path) {
            return Some((key, row));
        }
        self.inventory
            .iter()
            .filter(|(key, _)| key.ends_with('/') && path.starts_with(key.as_str()))
            .max_by_key(|(key, _)| key.len())
            .map(|(key, row)| (key.as_str(), row))
    }
}

/// The SHA-256 of a folder for a folder row of the inventory: of the lines `<path>\t<SHA-256 of the file>`, one per
/// file under `dir`, the path relative to `dir` with `/`, in byte order.
///
/// # Errors
///
/// The I/O error of a listing or a read.
pub fn tree_sha256(dir: &Path) -> std::io::Result<String> {
    let mut lines: Vec<String> = Vec::new();
    for file in crate::check_deps::files(dir)? {
        let rel = file.strip_prefix(dir).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        lines.push(format!("{rel}\t{}\n", crate::sha256::hex(&std::fs::read(&file)?)));
    }
    lines.sort();
    Ok(crate::sha256::hex(lines.concat().as_bytes()))
}

fn cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|cell| cell.trim().to_owned()).collect()
}

fn ticked(cell: &str) -> Vec<String> {
    cell.split('`').skip(1).step_by(2).map(str::to_owned).collect()
}

fn crate_names(cell: &str) -> impl Iterator<Item = String> {
    ticked(cell).into_iter().filter(|name| name.starts_with("rt-") || name.starts_with("rtc-"))
}

/// Parses the text of `docs/origin.md`.
#[must_use]
pub fn parse(text: &str) -> Origin {
    let mut origin = Origin::default();
    let mut part = "";
    let mut header: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            part = if title.starts_with("Copied") {
                "copied"
            } else if title.starts_with("Imported") {
                "imported"
            } else {
                ""
            };
            header.clear();
        } else if !line.starts_with('|') {
            header.clear();
        } else if header.is_empty() {
            header = cells(line);
        } else if !line.contains("---") {
            add_row(&mut origin, part, &header, &cells(line));
        }
    }
    origin
}

fn add_row(origin: &mut Origin, part: &str, header: &[String], row: &[String]) {
    let column = |name: &str| header.iter().position(|cell| cell == name).and_then(|i| row.get(i));
    if let Some(destination) = column("Destination file") {
        let Some(path) = ticked(destination).into_iter().next() else { return };
        let sha256 = column("SHA-256 at copy").map(|cell| cell.trim_matches('`').to_owned()).unwrap_or_default();
        let state = column("State").cloned().unwrap_or_default();
        origin.inventory.insert(path, InventoryRow { sha256, state });
    } else if part == "copied" && row.first().map(String::as_str) == Some("Destination") {
        if let Some(name) = row.get(1).and_then(|cell| ticked(cell).into_iter().next()) {
            origin.copied.extend(name.strip_prefix("crates/").map(str::to_owned));
        }
    } else if part.is_empty() {
    } else if let Some(cell) = column("rt crate").or_else(|| column("rt crate or use")) {
        let list = if part == "imported" { &mut origin.imported } else { &mut origin.copied };
        list.extend(crate_names(cell));
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_crates_and_inventory() {
        let text = "## Copied code\n\n| Source crate | rt crate | Used by |\n| --- | --- | --- |\n\
                    | `a` | `rt-tz`, `rt-tzgen` | 028 |\n\n| Field | Value |\n| --- | --- |\n| Destination | `crates/rt-engine` |\n| Destination | plain |\n\ntext\n\n## Imported code\n\n\
                    | Original | rt crate | License |\n| --- | --- | --- |\n| `regress` | `rt-regex` | MIT |\n\n\
                    | Source file | Destination file | SHA-256 at copy | State | Changes |\n| --- | --- | --- | --- | --- |\n\
                    | `x` | `crates/rt-regex/src/lib.rs` | `ab` | kept | |\n\n## Fix log\n\n| rt crate |\n| --- |\n| `rt-zz` |\n";
        let origin = parse(text);
        assert_eq!(origin.copied, ["rt-tz", "rt-tzgen", "rt-engine"]);
        assert_eq!(origin.imported, ["rt-regex"]);
        let row = &origin.inventory["crates/rt-regex/src/lib.rs"];
        assert_eq!((row.sha256.as_str(), row.state.as_str()), ("ab", "kept"));
    }

    #[test]
    fn a_row_without_a_path_is_skipped() {
        let text = "| Source file | Destination file | SHA-256 at copy | State |\n| --- | --- | --- | --- |\n| a | none | x | kept |\n";
        assert!(parse(text).inventory.is_empty());
    }
}
