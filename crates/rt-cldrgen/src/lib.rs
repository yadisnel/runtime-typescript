//! Generator of the data of `rt-cldr` (D-050): reads the Unicode Character Database and the data of ICU that
//! `scripts/fetch-pinned.sh` downloads, and writes the tables in `crates/rt-cldr`.
#![forbid(unsafe_code)]

pub mod builder;
pub mod cldr;
pub mod collation;
pub mod layout;
pub mod locales;
pub mod parse;
pub mod resbundle;
pub mod root_elements;
pub mod rules;
pub mod scripts;
pub mod source;
pub mod ucd;

use std::collections::BTreeMap;
use std::path::Path;

use crate::locales::IcuCollations;
use crate::source::{Archive, Source};

/// The crate of the generated files, under the repository.
pub const OUTPUT: &str = "crates/rt-cldr";

/// The pinned archive `name`, downloaded the first time.
///
/// # Errors
///
/// When the download fails, its SHA-256 differs or it is not a ZIP archive.
pub fn pinned(repo: &Path, name: &str) -> Result<Archive, String> {
    let dir = repo.join("target/tools").join(name);
    Archive::open(Path::new(&xtask::strict_suite::fetch_pinned(repo, name, &dir)?))
}

/// The pinned file `name`, which is not in an archive, downloaded the first time.
///
/// # Errors
///
/// When the download fails, its SHA-256 differs or it is not UTF-8.
pub fn pinned_file(repo: &Path, name: &str) -> Result<BTreeMap<String, String>, String> {
    let dir = repo.join("target/tools").join(name);
    let path = xtask::strict_suite::fetch_pinned(repo, name, &dir)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let file = Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok(BTreeMap::from([(file, text)]))
}

/// Every generated file, name and bytes, from the Unicode Character Database with the mapping table of UTS #46, the
/// data of ICU and the archive of CLDR.
///
/// # Errors
///
/// When a file is missing or does not read.
pub fn generate(
    (ucd, idna): (&dyn Source, &dyn Source),
    icu: &dyn Source,
    cldr: &dyn Source,
) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
    let (tables, homeless) = collation::root(ucd, icu)?;
    let root = tables.to_bytes();
    let locales =
        collation::tailorings(&IcuCollations::read(icu, "data/coll/")?, (tables, &homeless))?;
    Ok(vec![
        ("data/collation-root.bin", root),
        ("data/collation-locales.bin", locales.to_bytes()),
        ("data/bundles.bin", cldr::bundles(icu, cldr)?),
        ("src/tables.rs", ucd::tables(ucd)?.into_bytes()),
        ("src/idna_tables.rs", ucd::idna_tables(ucd, idna)?.into_bytes()),
        ("src/layout_tables.rs", layout::layout_tables(ucd)?.into_bytes()),
        ("src/script_tables.rs", scripts::script_tables(ucd)?.into_bytes()),
    ])
}

/// Writes `files` in `dir`, or with `check` only compares them; returns a line for each.
///
/// # Errors
///
/// When a file cannot be written, or with `check` when it is not the same.
pub fn write(dir: &Path, files: &[(&str, Vec<u8>)], check: bool) -> Result<Vec<String>, String> {
    let mut said = Vec::new();
    for (name, bytes) in files {
        let path = dir.join(name);
        if check {
            if std::fs::read(&path).ok().as_ref() != Some(bytes) {
                return Err(format!(
                    "{name} is not what the generator writes; run `cargo run -p rt-cldrgen`"
                ));
            }
            said.push(format!("{name} is up to date"));
        } else {
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            said.push(format!("{name}, {} bytes", bytes.len()));
        }
    }
    Ok(said)
}

/// Runs the generator in the repository `repo` with its arguments and returns what to print.
///
/// # Errors
///
/// When the arguments are wrong, or as [`pinned`], [`generate`] and [`write`].
pub fn run(args: &[String], repo: &Path) -> Result<String, String> {
    let check = match args {
        [] => false,
        [a] if a == "--check" => true,
        _ => return Err("usage: rt-cldrgen [--check]".to_owned()),
    };
    let unicode = (pinned(repo, "ucd")?, pinned_file(repo, "idna-mapping")?);
    let files =
        generate((&unicode.0, &unicode.1), &pinned(repo, "cldr")?, &pinned(repo, "cldr-common")?)?;
    write(&repo.join(OUTPUT), &files, check).map(|said| said.join("\n"))
}
