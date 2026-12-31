//! The conversion of whole projects. `RT_MIGRATE_BLESS=1` writes what the conversion gives.

use std::fs;
use std::path::{Path, PathBuf};

use rt_migrate::{File, Migrated, express, next, remix};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn files(root: &Path, folder: &Path, out: &mut Vec<File>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(root, &path, out);
        } else {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap().to_owned();
            out.push(File { path: name, text: fs::read_to_string(&path).unwrap() });
        }
    }
    out.sort_unstable_by(|a, b| a.path.cmp(&b.path));
}

fn read(folder: &Path) -> Vec<File> {
    let mut out = Vec::new();
    files(folder, folder, &mut out);
    out
}

/// Converts the project in `name` and compares it with the folder next to it.
#[track_caller]
fn converts(name: &str, migrate: fn(&[File]) -> Migrated) -> Migrated {
    let made = migrate(&read(&root().join(name)));
    let mut all = made.files.clone();
    all.push(File { path: "migrate-report.md".to_owned(), text: made.report.markdown() });
    all.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    let expected = root().join(format!("{name}.expected"));
    if std::env::var_os("RT_MIGRATE_BLESS").is_some() {
        let _ = fs::remove_dir_all(&expected);
        for file in &all {
            let path = expected.join(&file.path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, &file.text).unwrap();
        }
    }
    assert_eq!(all, read(&expected));
    // At least 70 % of the lines of each sample are converted.
    let (converted, lines) = made.report.lines();
    assert!(converted * 100 >= lines * 70, "{name}: {converted} of {lines}");
    made
}

#[test]
fn a_shop_of_express_becomes_a_project_with_routes() {
    assert_eq!(converts("express/shop", express::migrate).port, Some(4000));
}

#[test]
fn a_library_of_express_keeps_its_tables_and_its_checks() {
    let made = converts("express/library", express::migrate);
    assert_eq!(made.port, Some(4100));
    assert!(made.database.is_some_and(|own| own.starts_with("sqlite:")));
}

#[test]
fn the_tasks_of_express_keep_the_schema_of_prisma() {
    let made = converts("express/tasks", express::migrate);
    assert_eq!(made.database.as_deref(), Some("sqlite:tasks.db"));
}

#[test]
fn the_notes_of_next_become_a_project_with_pages_actions_and_islands() {
    assert_eq!(converts("next/notes", next::migrate).port, None);
}

#[test]
fn the_journal_of_next_becomes_a_project_with_loaders_and_endpoints() {
    assert_eq!(converts("next/journal", next::migrate).port, None);
}

#[test]
fn the_library_of_remix_becomes_a_project_with_layouts_loaders_and_islands() {
    assert_eq!(converts("remix/library", remix::migrate).port, None);
}
