//! The conversion of Express projects (070 FR-002, SC-002). `RT_MIGRATE_BLESS=1` writes what the conversion gives.

use std::fs;
use std::path::{Path, PathBuf};

use rt_migrate::{File, express::migrate};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/express")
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

#[test]
fn a_shop_becomes_a_project_with_routes() {
    let made = migrate(&read(&root().join("shop")));
    let mut all = made.files.clone();
    all.push(File { path: "migrate-report.md".to_owned(), text: made.report.markdown() });
    all.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    let expected = root().join("shop.expected");
    if std::env::var_os("RT_MIGRATE_BLESS").is_some() {
        fs::remove_dir_all(&expected).unwrap();
        for file in &all {
            let path = expected.join(&file.path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, &file.text).unwrap();
        }
    }
    assert_eq!(all, read(&expected));
    assert_eq!(made.port, Some(4000));
}
