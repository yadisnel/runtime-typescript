//! `cargo xtask roots`: the CCADB report becomes the table of `rt-roots`, and nothing the report says is lost or
//! taken for something else.

use std::fs;
use std::path::{Path, PathBuf};

use xtask::roots::{check, generate, parse_csv, write};
use xtask::sha256::hex;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn report() -> String {
    fs::read_to_string(repository().join("crates/rt-roots/data/ccadb.csv")).expect("the report")
}

/// The report with one field of the row of `name` changed.
fn with(name: &str, column: &str, value: &str) -> String {
    let mut rows = parse_csv(&report()).expect("a report");
    let at = |title: &str| rows[0].iter().position(|c| c == title).expect("a column");
    let (names, column) = (at("Common Name or Certificate Name"), at(column));
    let row = rows.iter_mut().find(|r| r[names] == name).expect("a root");
    value.clone_into(&mut row[column]);
    let quoted =
        |r: &Vec<String>| r.iter().map(|f| format!("\"{}\"", f.replace('"', "\"\""))).collect::<Vec<_>>().join(",");
    rows.iter().map(quoted).collect::<Vec<_>>().join("\n")
}

/// A repository with the report and its pin.
fn fixture(tag: &str, sha: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-roots-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for dir in ["crates/rt-roots/data", "crates/rt-roots/src", "scripts"] {
        fs::create_dir_all(root.join(dir)).expect("a folder");
    }
    let row = |arch| format!("  \"ccadb|2026-12-22|{arch}|{sha}|https://x/report\"\n");
    let script = format!("PINNED=(\n{}{})\n", row("x86_64"), row("aarch64"));
    fs::write(root.join("scripts/fetch-pinned.sh"), script).expect("a script");
    root
}

#[test]
fn the_roots_of_the_repository_are_those_of_the_pinned_report() {
    assert_eq!(check(&repository()), Ok(Vec::new()));
}

#[test]
fn csv_fields_keep_quotes_commas_and_line_ends() {
    let rows = parse_csv("\"a\",b,\"c,\"\"d\"\"\ne\"\r\n1,,3\n").expect("a table");
    assert_eq!(rows, [["a", "b", "c,\"d\"\ne"], ["1", "", "3"]]);
    assert!(parse_csv("\"a").is_err());
    assert!(parse_csv("\"a\"b,c\n").is_err());
    assert!(parse_csv("a,b\nc\n").is_err());
}

#[test]
fn only_the_roots_trusted_for_websites_are_kept() {
    let (table, der) = generate(&report()).expect("a table");
    let count = |text: &str| text.matches("name: ").count();
    assert!(table.contains("\"ISRG Root X1\""));
    let (fewer, shorter) = generate(&with("ISRG Root X1", "Trust Bits", "Email")).expect("a table");
    assert_eq!(count(&fewer), count(&table) - 1);
    assert!(!fewer.contains("\"ISRG Root X1\"") && shorter.len() < der.len());
}

#[test]
fn a_distrust_date_lasts_until_the_end_of_its_day() {
    let text = with("ISRG Root X1", "Distrust for TLS After Date", "2026.01.01");
    let (table, _) = generate(&text).expect("a table");
    assert!(table.contains("issued_until: Some(1_767_311_999)"), "2026-01-01T23:59:59Z");
}

#[test]
fn what_the_generator_does_not_understand_stops_it() {
    let name = "ISRG Root X1";
    for (column, value, why) in [
        ("Trust Bits", "Websites;Code", "Trust Bits"),
        ("Distrust for TLS After Date", "soon", "Distrust for TLS After Date"),
        ("Distrust for TLS After Date", "2026.13.01", "Distrust for TLS After Date"),
        ("Mozilla Applied Constraints", "tr", "Mozilla Applied Constraints"),
        ("Mozilla Applied Constraints", "*.tr; 10.0.0.0/8", "Mozilla Applied Constraints"),
        ("SHA-256 Fingerprint", "00", "SHA-256 Fingerprint"),
        ("PEM Info", "'nothing'", "PEM Info"),
    ] {
        let error = generate(&with(name, column, value)).expect_err(value);
        assert!(error.contains(name) && error.contains(why), "{error}");
    }
    let error = generate(&report().replacen("\"Trust Bits\"", "\"Trust\"", 1)).expect_err("a column is gone");
    assert!(error.contains("Trust Bits"), "{error}");
}

#[test]
fn a_report_other_than_the_pinned_one_is_refused() {
    let root = fixture("other", &hex(b"another report"));
    let file = root.join("new.csv");
    fs::write(&file, report()).expect("a report");
    assert!(write(&root, Some(&file)).expect_err("not the pinned one").contains("SHA-256"));
    assert!(!root.join("crates/rt-roots/data/ccadb.csv").exists());
    fs::write(root.join("scripts/fetch-pinned.sh"), "PINNED=()\n").expect("a script");
    assert!(write(&root, Some(&file)).expect_err("no pin").contains("ccadb"));
    fs::remove_dir_all(root).expect("cleaned");
}

#[test]
fn write_stores_the_report_and_check_finds_what_changed() {
    let root = fixture("write", &hex(report().as_bytes()));
    let file = root.join("new.csv");
    fs::write(&file, report()).expect("a report");
    let count = write(&root, Some(&file)).expect("written");
    assert!(count > 100);
    assert_eq!(check(&root), Ok(Vec::new()));
    assert_eq!(write(&root, None), Ok(count));
    let table = root.join("crates/rt-roots/src/table.rs");
    fs::write(&table, "// edited\n").expect("an edit");
    fs::write(root.join("crates/rt-roots/data/roots.der"), "x").expect("an edit");
    assert_eq!(check(&root).expect("a comparison").len(), 2);
    fs::remove_dir_all(root).expect("cleaned");
}
