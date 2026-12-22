//! `cargo xtask roots`: turns the report of the Common CA Database with the certificates of Mozilla's root store into
//! the table of `rt-roots` (032 FR-004, D-049).
//!
//! The published report changes when Mozilla changes its store, so the repository keeps the copy whose SHA-256 is in
//! `scripts/fetch-pinned.sh`. A value the generator does not know stops it: a limit that went unnoticed would trust a
//! root for more than Mozilla does.

use std::fmt::Write as _;
use std::path::Path;

use rt_x509::{Certificate, pem, time};

use crate::ctx;
use crate::sha256::hex;

const REPORT: &str = "crates/rt-roots/data/ccadb.csv";
const TABLE: &str = "crates/rt-roots/src/table.rs";
const DER: &str = "crates/rt-roots/data/roots.der";
const PINS: &str = "scripts/fetch-pinned.sh";

const NAME: &str = "Common Name or Certificate Name";
const FINGERPRINT: &str = "SHA-256 Fingerprint";
const TRUST: &str = "Trust Bits";
const DISTRUST: &str = "Distrust for TLS After Date";
const CONSTRAINTS: &str = "Mozilla Applied Constraints";
const PEM: &str = "PEM Info";

/// What the report writes in [`CONSTRAINTS`] for a root without them, besides nothing.
const NO_CONSTRAINTS: &str = "No name constraints are to be applied";

/// Reads a CSV text (RFC 4180): the fields of each line, all of the same number.
///
/// # Errors
///
/// For a quote that does not close, text after a closing quote and a line with more or fewer fields than the first.
pub fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (field, after) = csv_field(rest)?;
        row.push(field);
        if let Some(next) = after.strip_prefix(',') {
            rest = next;
            if !rest.is_empty() {
                continue;
            }
            row.push(String::new());
        } else {
            let end = after.strip_prefix('\r').unwrap_or(after);
            rest = match end.strip_prefix('\n') {
                Some(next) => next,
                None if end.is_empty() => end,
                None => return Err(format!("CSV: text after the closing quote in line {}", rows.len() + 1)),
            };
        }
        rows.push(std::mem::take(&mut row));
    }
    let width = rows.first().map_or(0, Vec::len);
    match rows.iter().position(|r| r.len() != width) {
        Some(at) => Err(format!("CSV: line {} has {} fields and not {width}", at + 1, rows[at].len())),
        None => Ok(rows),
    }
}

/// The field at the start of `text`, and what comes after it.
fn csv_field(text: &str) -> Result<(String, &str), String> {
    let Some(mut rest) = text.strip_prefix('"') else {
        let end = text.find([',', '\r', '\n']).unwrap_or(text.len());
        return Ok((text[..end].to_owned(), &text[end..]));
    };
    let mut field = String::new();
    loop {
        let end = rest.find('"').ok_or("CSV: a quote does not close")?;
        field.push_str(&rest[..end]);
        rest = &rest[end + 1..];
        match rest.strip_prefix('"') {
            Some(next) => {
                field.push('"');
                rest = next;
            }
            None => return Ok((field, rest)),
        }
    }
}

/// A root of the report trusted for websites.
struct Root {
    name: String,
    sha256: [u8; 32],
    issued_until: Option<i64>,
    permitted_dns: Vec<String>,
    der: Vec<u8>,
}

/// The table and the encodings of `rt-roots` for a report.
///
/// # Errors
///
/// When the report lacks a column or holds a value this generator does not understand.
pub fn generate(report: &str) -> Result<(String, Vec<u8>), String> {
    let rows = parse_csv(report)?;
    let titles = rows.first().ok_or("the report is empty")?;
    let column = |title: &str| {
        titles.iter().position(|t| t == title).ok_or_else(|| format!("the report has no column \"{title}\""))
    };
    let columns = [column(NAME)?, column(FINGERPRINT)?, column(TRUST)?, column(DISTRUST)?, column(CONSTRAINTS)?];
    let pem = column(PEM)?;
    let mut roots = Vec::new();
    for row in &rows[1..] {
        let [name, fingerprint, trust, distrust, constraints] = columns.map(|c| row[c].trim());
        let wrong = |title: &str| format!("{name}: \"{title}\" is not understood");
        if !trusted_for_websites(trust).ok_or_else(|| wrong(TRUST))? {
            continue;
        }
        let der = certificate(&row[pem]).ok_or_else(|| wrong(PEM))?;
        if !hex(&der).eq_ignore_ascii_case(fingerprint) {
            return Err(wrong(FINGERPRINT));
        }
        let issued_until = match distrust {
            "" => None,
            date => Some(end_of_day(date).ok_or_else(|| wrong(DISTRUST))?),
        };
        roots.push(Root {
            name: name.to_owned(),
            sha256: Certificate::from_der(&der).map_err(|_| wrong(PEM))?.fingerprint_sha256(),
            issued_until,
            permitted_dns: subtrees(constraints).ok_or_else(|| wrong(CONSTRAINTS))?,
            der,
        });
    }
    // By name and fingerprint, so a new report shows what changed.
    roots.sort_by(|a, b| (&a.name, a.sha256).cmp(&(&b.name, b.sha256)));
    Ok((table(&roots), roots.into_iter().flat_map(|r| r.der).collect()))
}

/// Whether the trust bits include websites, or `None` for a bit this generator does not know.
fn trusted_for_websites(bits: &str) -> Option<bool> {
    let known = |bit: &str| matches!(bit, "Websites" | "Email" | "All Trust Bits Turned Off");
    let bits: Vec<&str> = bits.split(';').map(str::trim).collect();
    bits.iter().all(|bit| known(bit)).then(|| bits.contains(&"Websites"))
}

/// The certificate of a PEM text between apostrophes.
fn certificate(text: &str) -> Option<Vec<u8>> {
    let mut blocks = pem::parse_label(text.trim().trim_matches('\''), pem::label::CERTIFICATE).ok()?;
    let der = blocks.pop().filter(|_| blocks.is_empty())?;
    Certificate::from_der(&der).ok()?;
    Some(der)
}

/// The last second of a day written `2026.08.06`, or `None` for anything else. Mozilla's library takes the whole day
/// as trusted.
fn end_of_day(date: &str) -> Option<i64> {
    let digits: String = date.split('.').collect();
    if digits.len() != 8 || date.len() != 10 || !digits.starts_with("20") {
        return None;
    }
    // Dates before 2050 are UTCTime (RFC 5280, 4.1.2.5).
    time::parse(rt_x509::der::tag::UTC_TIME, format!("{}235959Z", &digits[2..]).as_bytes()).ok()
}

/// The DNS subtrees of constraints written `*.tr; *.example`, or `None` for another kind.
fn subtrees(text: &str) -> Option<Vec<String>> {
    if text.is_empty() || text == NO_CONSTRAINTS {
        return Some(Vec::new());
    }
    let label = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.');
    text.split(';')
        .map(|part| part.trim().strip_prefix("*.").filter(|s| !s.is_empty() && s.chars().all(label)))
        .map(|subtree| subtree.map(str::to_owned))
        .collect()
}

/// `n` with an underscore every three digits.
fn grouped(n: i64) -> String {
    let digits = n.to_string();
    let first = digits.len() % 3;
    let mut out = digits[..first].to_owned();
    for (i, group) in digits.as_bytes()[first..].chunks(3).enumerate() {
        if i > 0 || first > 0 {
            out.push('_');
        }
        out.extend(group.iter().map(|b| char::from(*b)));
    }
    out
}

fn table(roots: &[Root]) -> String {
    let mut out = String::from(
        "//! Written by `cargo xtask roots` from `data/ccadb.csv`; do not edit.\n\nuse crate::Root;\n\n\
         /// The roots, in the order of their names.\n#[rustfmt::skip]\n",
    );
    let _ = writeln!(out, "pub static ROOTS: [Root; {}] = [", roots.len());
    let mut start = 0;
    for root in roots {
        let end = start + root.der.len();
        let sha256: Vec<String> = root.sha256.iter().map(|b| format!("{b:#04x}")).collect();
        let until = root.issued_until.map_or("None".to_owned(), |t| format!("Some({})", grouped(t)));
        let range = [start, end].map(|n| grouped(i64::try_from(n).unwrap_or(i64::MAX))).join(", ");
        let _ = writeln!(
            out,
            "    Root {{\n        name: {:?},\n        sha256: [\n            {},\n            {},\n        ],\n        \
             issued_until: {until},\n        permitted_dns: &{:?},\n        range: ({range}),\n    }},",
            root.name,
            sha256[..16].join(", "),
            sha256[16..].join(", "),
            root.permitted_dns,
        );
        start = end;
    }
    out.push_str("];\n");
    out
}

/// The SHA-256 of the `ccadb` row of the pins.
fn pinned(root: &Path) -> Result<String, String> {
    let script = ctx(std::fs::read_to_string(root.join(PINS)), PINS)?;
    let row = script.lines().find_map(|l| l.trim().strip_prefix("\"ccadb|"));
    row.and_then(|r| r.split('|').nth(2)).map(str::to_owned).ok_or_else(|| format!("{PINS}: no row `ccadb`"))
}

/// The report at `file`, checked against its pin.
fn read_report(root: &Path, file: &Path) -> Result<String, String> {
    let text = ctx(std::fs::read_to_string(file), file.display())?;
    let (wanted, got) = (pinned(root)?, hex(text.as_bytes()));
    if got == wanted { Ok(text) } else { Err(format!("{}: SHA-256 {got} is not the pinned {wanted}", file.display())) }
}

/// Writes the table and the encodings from the stored report, or from `new`, which is stored first. Returns the number
/// of roots.
///
/// # Errors
///
/// When the report is not the pinned one, [`generate`] stops or a file cannot be written.
pub fn write(root: &Path, new: Option<&Path>) -> Result<usize, String> {
    let stored = root.join(REPORT);
    let report = read_report(root, new.unwrap_or(&stored))?;
    let (table, der) = generate(&report)?;
    if new.is_some() {
        ctx(std::fs::write(&stored, &report), REPORT)?;
    }
    ctx(std::fs::write(root.join(TABLE), &table), TABLE)?;
    ctx(std::fs::write(root.join(DER), der), DER)?;
    Ok(table.matches("    Root {").count())
}

/// One message per file of `rt-roots` that is not what the stored report gives.
///
/// # Errors
///
/// As [`write`], and when a file cannot be read.
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let (table, der) = generate(&read_report(root, &root.join(REPORT))?)?;
    let mut out = Vec::new();
    for (path, wanted) in [(TABLE, table.as_bytes()), (DER, der.as_slice())] {
        if ctx(std::fs::read(root.join(path)), path)? != wanted {
            out.push(format!("{path}: not what `cargo xtask roots` writes from {REPORT}"));
        }
    }
    Ok(out)
}
