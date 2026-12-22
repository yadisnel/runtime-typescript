//! Temporary files and folders.

mod folder;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use folder::Folder;
use rt_std_fs::Error;
use rt_std_fs::temp::Temporaries;

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("a file").permissions().mode() & 0o7777
}

#[test]
fn they_are_only_for_their_owner_and_go_at_the_end() {
    let folder = Folder::new("temp");
    let mut temporaries = Temporaries::default();
    let made = temporaries.folder(&folder.0, "build-").expect("made");
    let file = temporaries.file(&folder.0, "a-", ".txt").expect("made");
    assert_ne!(file, temporaries.file(&folder.0, "a-", ".txt").expect("made"));
    assert_eq!((mode(&made), mode(&file)), (0o700, 0o600));
    assert_eq!(file.extension(), Some("txt".as_ref()));
    let name = file.file_name().and_then(|name| name.to_str()).expect("a name");
    assert!(name.starts_with("a-") && name.len() == 18, "{name}");
    fs::write(made.join("inside"), "").expect("a file");
    drop(temporaries);
    assert_eq!(fs::read_dir(&folder.0).expect("the folder").count(), 0);
}

#[test]
fn one_is_removed_once() {
    let folder = Folder::new("temp-remove");
    let mut temporaries = Temporaries::default();
    let made = temporaries.folder(&folder.0, "").expect("made");
    let file = temporaries.file(&folder.0, "", "").expect("made");
    temporaries.remove(&made).expect("removed");
    assert!(!made.exists());
    // Another took its name; it is not of these.
    fs::create_dir(&made).expect("a folder");
    temporaries.remove(&made).expect("nothing to do");
    assert!(made.exists());
    fs::remove_file(&file).expect("removed by the program");
    temporaries.remove(&file).expect("already gone");
}

#[test]
fn a_part_of_a_name_has_no_slash() {
    let folder = Folder::new("temp-names");
    let mut temporaries = Temporaries::default();
    for bad in ["../a", "a\0"] {
        assert_eq!(temporaries.folder(&folder.0, bad), Err(Error::InvalidPath));
        assert_eq!(temporaries.file(&folder.0, "", bad), Err(Error::InvalidPath));
    }
    let error = temporaries.file(&folder.at("none"), "", "").expect_err("no folder");
    assert_eq!(error.code(), "ENOENT");
}
