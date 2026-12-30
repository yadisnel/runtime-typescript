//! The release waits for the external audit (056 FR-011).

use std::fs;

use xtask::audit::has_ended;
use xtask::temp::TempDir;

const SCOPE: &str = "# Scope\n\n## Areas\n\n| Area | Where |\n| --- | --- |\n| TLS | `crates/rt-tls` |\n\
                     | HTTP | `crates/rt-http-proto` |\n\n## Method\n\n| Other | table |\n| --- | --- |\n| no | area |\n";

/// A folder with these reports.
fn reports(files: &[(&str, &str)]) -> TempDir {
    let root = TempDir::new("audit").expect("a folder");
    for (name, text) in files {
        fs::write(root.join(name), text).expect("a file");
    }
    root
}

fn report(area: &str, findings: &[(&str, &str)]) -> String {
    let rows: Vec<String> = findings.iter().map(|(name, state)| format!("| {name} | a.rs:1 | {state} |\n")).collect();
    format!(
        "# Report\n\n## Areas\n\n| Area | Commit |\n| --- | --- |\n| {area} | c0ffee |\n\n## Findings\n\n\
         | Finding | Where | State |\n| --- | --- | --- |\n{}",
        rows.concat()
    )
}

#[test]
fn each_area_needs_a_report() {
    let root = reports(&[("external-scope.md", SCOPE), ("2027-01-01-audit-1.md", &report("HTTP", &[]))]);
    let wanted = "a release waits for the external audit: HTTP has no report, TLS has no report";
    assert_eq!(has_ended(&root), Err(wanted.to_owned()), "an audit of our own is no external one");
}

#[test]
fn each_finding_is_fixed_or_answered() {
    let tls = report("TLS", &[("T1", "fixed in 0a1b2c3"), ("T2", "answered: the caller checks it")]);
    let http = report("HTTP", &[("H1", "open"), ("H2", "fixed in "), ("H3", "")]);
    let files = [("external-scope.md", SCOPE), ("2027-02-01-external-tls.md", &tls)];
    let name = "2027-02-02-external-http.md";
    let root = reports(&[files[0], files[1], (name, &http)]);
    let wanted = format!(
        "a release waits for the external audit: H1 of {name} is open, H2 of {name} is open, H3 of {name} is open"
    );
    assert_eq!(has_ended(&root), Err(wanted));
    let root = reports(&[files[0], files[1], (name, &report("HTTP", &[]))]);
    assert_eq!(has_ended(&root), Ok(()));
}

#[test]
fn a_folder_without_a_scope_has_no_audit() {
    let nothing = TempDir::new("audit").expect("a folder");
    assert!(has_ended(&nothing).is_err_and(|why| why.contains("external-scope.md: ")));
    let root = reports(&[("external-scope.md", "# Scope\n\nNothing yet.\n")]);
    assert!(has_ended(&root).is_err_and(|why| why.ends_with("external-scope.md has no areas")));
}
