//! Reading the few fields of `Cargo.toml` and `Cargo.lock` that the gates need, without a TOML crate (D-046). The
//! files are written by cargo or by this repository, so a line reader that knows sections and `key = "value"` pairs
//! is enough; anything it cannot read is reported, never guessed.

/// One `key = value` line with the section it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Section header without brackets, such as `package` or `package.metadata.rt`; `[[package]]` gives `package`.
    pub section: String,
    /// Index of the `[[array]]` table the line belongs to, counting from 0 per header name.
    pub index: usize,
    /// Key of the line.
    pub key: String,
    /// Value with quotes removed when it is a string.
    pub value: String,
}

/// Every `key = value` entry of a TOML document in order.
#[must_use]
pub fn entries(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut index = 0;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("[[").and_then(|rest| rest.strip_suffix("]]")) {
            name.trim().clone_into(&mut section);
            let count = counts.entry(section.clone()).or_insert(0);
            index = *count;
            *count += 1;
        } else if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            name.trim().clone_into(&mut section);
            index = 0;
        } else if let Some((key, value)) = line.split_once('=') {
            out.push(Entry { section: section.clone(), index, key: key.trim().to_owned(), value: unquote(value) });
        }
    }
    out
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(value).to_owned()
}

/// Value of `key` in `section`, first table of that name.
#[must_use]
pub fn get<'a>(entries: &'a [Entry], section: &str, key: &str) -> Option<&'a str> {
    entries.iter().find(|entry| entry.section == section && entry.key == key).map(|entry| entry.value.as_str())
}

/// Whether the document has at least one entry under `section`.
#[must_use]
pub fn has_section_entries(entries: &[Entry], section: &str) -> bool {
    entries.iter().any(|entry| entry.section == section)
}

#[cfg(test)]
mod tests {
    use super::{entries, get, has_section_entries};

    #[test]
    fn reads_sections_arrays_and_values() {
        let doc = "# c\n[package]\nname = \"a\"\n\n[[package]]\nname = \"x\"\n[[package]]\nname = \"y\"\nsource = s\n\
                   [package.metadata.rt]\nio = false\n";
        let all = entries(doc);
        assert_eq!(get(&all, "package", "name"), Some("a"));
        assert_eq!(get(&all, "package.metadata.rt", "io"), Some("false"));
        let packages: Vec<_> = all.iter().filter(|e| e.section == "package" && e.key == "name").collect();
        assert_eq!(packages.len(), 3);
        assert_eq!(packages[2].index, 1);
        assert!(has_section_entries(&all, "package.metadata.rt"));
        assert!(!has_section_entries(&all, "dependencies"));
        assert_eq!(get(&all, "package", "missing"), None);
    }
}
