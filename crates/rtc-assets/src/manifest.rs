//! `manifest.json`, the list of the files that go to a CDN (045 FR-010).

use std::fmt::Write as _;

use crate::output::Output;

/// The path that the program serves its assets under.
pub const FOLDER: &str = "/_a/";

/// The address of the asset `name`: under `cdn` when there is one.
#[must_use]
pub fn address(name: &str, cdn: Option<&str>) -> String {
    format!("{}{FOLDER}{name}", cdn.unwrap_or_default().trim_end_matches('/'))
}

/// The manifest of `outputs` for the CDN `cdn`, in the order of the names.
#[must_use]
pub fn manifest(outputs: &[Output], cdn: &str) -> String {
    let mut sorted: Vec<&Output> = outputs.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    sorted.dedup_by(|a, b| a.name == b.name);
    let mut out = String::from("{\n  \"files\": [");
    for (place, output) in sorted.iter().enumerate() {
        let comma = if place == 0 { "" } else { "," };
        // Neither a name nor a type has a character that JSON escapes; the address of the CDN may.
        let url = escaped(&address(&output.name, Some(cdn)));
        let _ = write!(
            out,
            "{comma}\n    {{ \"file\": \"{}\", \"url\": \"{url}\", \"type\": \"{}\", \"size\": {} }}",
            output.name,
            output.media_type,
            output.plain.len()
        );
    }
    out.push_str(if sorted.is_empty() { "]\n}\n" } else { "\n  ]\n}\n" });
    out
}

fn escaped(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
        out
    })
}
