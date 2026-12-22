//! The files of `dist/` (FR-007).

mod common;

use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use common::Folder;
use rtc_link::dist::Dist;

/// The files under a folder, relative to it, sorted.
fn files(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(next) = open.pop() {
        for entry in std::fs::read_dir(next).expect("the folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                open.push(path);
            } else {
                out.push(path.strip_prefix(folder).expect("inside").to_str().expect("text").to_owned());
            }
        }
    }
    out.sort_unstable();
    out
}

#[test]
fn a_build_writes_the_files_of_the_layout() {
    let folder = Folder::new("dist-layout");
    let dist = Dist::new(folder.path().join("dist"), "hello");
    dist.write_executable(b"old").expect("written");
    dist.write_executable(b"program").expect("replaced");
    dist.write_descriptions("{}", "{\"bomFormat\":1}").expect("written");
    dist.write_debug(Some(b"dwarf")).expect("written");
    dist.write_assets(&[(Path::new("img/a.png"), b"a")]).expect("written");
    let expected = ["build.json", "hello", "hello.assets/img/a.png", "hello.cdx.json", "hello.debug"];
    assert_eq!(files(&folder.path().join("dist")), expected);
    assert_eq!(std::fs::read(dist.executable()).expect("the file"), b"program");
    let mode = std::fs::metadata(dist.executable()).expect("the file").permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
}

#[test]
fn what_an_earlier_build_left_goes_away() {
    let folder = Folder::new("dist-stale");
    let dist = Dist::new(folder.path(), "hello");
    dist.write_debug(None).expect("nothing to remove");
    dist.write_assets(&[]).expect("nothing to remove");
    dist.write_debug(Some(b"dwarf")).expect("written");
    let old: [(&Path, &[u8]); 4] =
        [(Path::new("a"), b"1"), (Path::new("b/c"), b"2"), (Path::new("b/d"), b"3"), (Path::new("e/f"), b"4")];
    dist.write_assets(&old).expect("written");
    dist.write_debug(None).expect("removed");
    dist.write_assets(&[(Path::new("b/c"), b"5")]).expect("written");
    assert_eq!(files(folder.path()), ["hello.assets/b/c"]);
    assert_eq!(std::fs::read(dist.assets().join("b/c")).expect("the file"), b"5");
    dist.write_assets(&[]).expect("removed");
    assert!(!dist.assets().exists());
}

#[test]
fn an_asset_stays_inside_its_folder() {
    let folder = Folder::new("dist-escape");
    let dist = Dist::new(folder.path(), "hello");
    for path in ["../hello", "/etc/passwd", "a/../../b"] {
        let error = dist.write_assets(&[(Path::new("ok"), b""), (Path::new(path), b"")]).expect_err(path);
        assert_eq!(error.kind(), ErrorKind::InvalidInput);
    }
    assert_eq!(files(folder.path()), Vec::<String>::new());
}

#[test]
fn an_error_names_the_file_and_leaves_no_temporary() {
    let folder = Folder::new("dist-error");
    folder.write("hello/inside", b"");
    let dist = Dist::new(folder.path(), "hello");
    let error = dist.write_executable(b"program").expect_err("a folder is in the way");
    assert!(error.to_string().starts_with(&*dist.executable().to_string_lossy()), "{error}");
    assert_eq!(files(folder.path()), ["hello/inside"]);

    let dist = Dist::new(folder.write("file", b""), "hello");
    assert!(dist.write_descriptions("", "").is_err(), "`dist` is a file");
    folder.write("app.debug/inside", b"");
    assert!(Dist::new(folder.path(), "app").write_debug(None).is_err(), "a folder is not removed as a file");
}
