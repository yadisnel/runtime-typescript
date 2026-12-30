//! The bill of materials of an executable, in `CycloneDX` 1.6 JSON (FR-011).

use std::collections::BTreeSet;

use rt_json_core::{Object, Value};

use crate::inputs::Libc;
use crate::manifest::{integer, json};

/// A crate of the runtime, from its folder and `third-party/files.md`.
pub(crate) struct RuntimeCrate {
    pub(crate) name: &'static str,
    license: &'static str,
    uses: &'static [&'static str],
    /// The name and the commit of the code it was copied from.
    original: Option<(&'static str, &'static str)>,
    /// The text of its files `LICENSE*` and `NOTICE*`; without them its license is the one of the repository.
    pub(crate) notices: &'static [&'static str],
}

include!(concat!(env!("OUT_DIR"), "/runtime.rs"));

/// The version of Rust, whose standard library and musl objects every program links (D-048).
const RUST_VERSION: &str = "1.98.0";
/// The version of the musl that this Rust brings.
const MUSL_VERSION: &str = "1.2.5";

/// The crate every program links.
const RUNTIME_ROOT: &str = "rt-start";

/// An rt package of the lock file (059).
#[derive(Clone, Debug)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// Its exact version.
    pub version: String,
    /// Where it came from, as the lock file writes it: `registry+<address>`, `git+<address>#<commit>` or
    /// `path+<folder>`.
    pub source: String,
    /// Its SHA-256, in hexadecimal; none for a folder of the machine that builds.
    pub checksum: Option<String>,
    /// The license it declares.
    pub license: Option<String>,
}

/// A Rust crate of the lock file (060).
#[derive(Clone, Debug)]
pub struct Crate {
    /// Its name.
    pub name: String,
    /// Its exact version.
    pub version: String,
    /// Its SHA-256, in hexadecimal.
    pub checksum: String,
    /// The license it declares, when the build knows it.
    pub license: Option<String>,
}

/// What the bill lists.
#[derive(Clone, Debug)]
pub struct Contents<'a> {
    /// The name of the application.
    pub name: &'a str,
    /// The version of the application.
    pub version: &'a str,
    /// The version of the toolchain, which is the one of the runtime.
    pub rt: &'a str,
    /// `SOURCE_DATE_EPOCH`, when it was set.
    pub source_date: Option<u64>,
    /// The packages the program uses.
    pub packages: &'a [Package],
    /// The Rust crates the program uses.
    pub crates: &'a [Crate],
    /// The crates `rt-std-*` the program links.
    pub std_crates: &'a [String],
    /// The C library, which is inside the executable when it is musl.
    pub libc: Libc,
}

/// The bill of materials.
#[must_use]
pub fn json_of(contents: &Contents<'_>) -> String {
    let unnumbered = json(document(contents, None));
    json(document(contents, Some(&serial_number(unnumbered.as_bytes()))))
}

fn text(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(fields.into_iter().collect())
}

/// An identifier that depends only on the contents: a UUID of version 8, whose bits are the program's to choose.
fn serial_number(contents: &[u8]) -> String {
    let mut id = [0; 16];
    id.copy_from_slice(&rt_blake3::hash(contents)[..16]);
    id[6] = id[6] & 0x0f | 0x80;
    id[8] = id[8] & 0x3f | 0x80;
    let hex = crate::hex(&id);
    format!("urn:uuid:{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

fn document(contents: &Contents<'_>, serial_number: Option<&str>) -> Object {
    let mut out = Object::new();
    out.insert("bomFormat", text("CycloneDX"));
    out.insert("specVersion", text("1.6"));
    if let Some(serial_number) = serial_number {
        out.insert("serialNumber", text(serial_number));
    }
    out.insert("version", integer(1));
    out.insert("metadata", metadata(contents));
    let packages = contents.packages.iter().map(package);
    let crates = contents.crates.iter().map(rust_crate);
    let runtime = linked(contents.std_crates).into_iter().map(|found| runtime_crate(found, contents.rt));
    let foundations = foundations(contents.libc).into_iter();
    out.insert("components", Value::Array(packages.chain(crates).chain(runtime).chain(foundations).collect()));
    out
}

fn metadata(contents: &Contents<'_>) -> Value {
    let mut out = Object::new();
    if let Some(seconds) = contents.source_date {
        out.insert("timestamp", text(date_time(seconds)));
    }
    let tool =
        object([("type", text("application")), ("name", text(rt_names::PRODUCT)), ("version", text(contents.rt))]);
    out.insert("tools", object([("components", Value::Array(vec![tool]))]));
    out.insert("component", Value::Object(component("application", "app", contents.name, contents.version)));
    Value::Object(out)
}

fn component(kind: &str, family: &str, name: &str, version: &str) -> Object {
    [("type", kind), ("bom-ref", &format!("{family}:{name}@{version}")), ("name", name), ("version", version)]
        .into_iter()
        .map(|(key, value)| (key, text(value)))
        .collect()
}

fn hashes(sha256: &str) -> Value {
    Value::Array(vec![object([("alg", text("SHA-256")), ("content", text(sha256))])])
}

fn licenses(expression: &str) -> Value {
    Value::Array(vec![object([("expression", text(expression))])])
}

fn package(found: &Package) -> Value {
    let mut out = component("library", "package", &found.name, &found.version);
    if let Some(checksum) = &found.checksum {
        out.insert("hashes", hashes(checksum));
    }
    if let Some(license) = &found.license {
        out.insert("licenses", licenses(license));
    }
    let (kind, address) = match found.source.split_once('+') {
        Some(("git", address)) => ("vcs", address),
        Some((_, address)) => ("distribution", address),
        None => ("distribution", &*found.source),
    };
    let source = object([("type", text(kind)), ("url", text(address))]);
    out.insert("externalReferences", Value::Array(vec![source]));
    Value::Object(out)
}

fn rust_crate(found: &Crate) -> Value {
    let mut out = component("library", "crate", &found.name, &found.version);
    out.insert("hashes", hashes(&found.checksum));
    if let Some(license) = &found.license {
        out.insert("licenses", licenses(license));
    }
    out.insert("purl", text(format!("pkg:cargo/{}@{}", found.name, found.version)));
    Value::Object(out)
}

/// The crates of the runtime that a program links: the ones every program does and `std_crates`, with what they use.
pub(crate) fn linked(std_crates: &[String]) -> Vec<&'static RuntimeCrate> {
    let mut names = BTreeSet::new();
    let mut open: Vec<&str> = std_crates.iter().map(String::as_str).chain([RUNTIME_ROOT]).collect();
    while let Some(name) = open.pop() {
        let found = RUNTIME.iter().find(|found| found.name == name);
        if let Some(found) = found.filter(|found| names.insert(found.name)) {
            open.extend(found.uses);
        }
    }
    RUNTIME.iter().filter(|found| names.contains(found.name)).collect()
}

fn runtime_crate(found: &RuntimeCrate, version: &str) -> Value {
    let mut out = component("library", "runtime", found.name, version);
    out.insert("licenses", licenses(found.license));
    if let Some((name, commit)) = found.original {
        let original = object([("type", text("library")), ("name", text(name)), ("version", text(commit))]);
        out.insert("pedigree", object([("ancestors", Value::Array(vec![original]))]));
    }
    Value::Object(out)
}

/// What a program links from the pinned Rust toolchain. With glibc, the C library and the unwinder are the system's.
fn foundations(libc: Libc) -> Vec<Value> {
    let part = |name, version, license| {
        let mut out = component("library", "toolchain", name, version);
        out.insert("licenses", licenses(license));
        Value::Object(out)
    };
    let mut out = vec![part("rust-std", RUST_VERSION, "MIT OR Apache-2.0")];
    if libc == Libc::Musl {
        out.push(part("musl", MUSL_VERSION, "MIT"));
        out.push(part("libunwind", RUST_VERSION, "Apache-2.0 WITH LLVM-exception"));
    }
    out
}

/// Seconds since 1970 as `2026-12-22T10:00:00Z`.
fn date_time(seconds: u64) -> String {
    const DAY: u64 = 86_400;
    let (year, month, day) = date(seconds / DAY);
    let time = seconds % DAY;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", time / 3600, time / 60 % 60, time % 60)
}

/// The date `days` after 1970-01-01, counting years from March so that a leap day is the last of its year.
fn date(days: u64) -> (u64, u64, u64) {
    const DAYS_PER_ERA: u64 = 146_097;
    let days = days + 719_468;
    let (era, day) = (days / DAYS_PER_ERA, days % DAYS_PER_ERA);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day_of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let calendar_month = if month < 10 { month + 3 } else { month - 9 };
    (era * 400 + year + u64::from(calendar_month <= 2), calendar_month, day)
}
