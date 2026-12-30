//! The files and their rotation (FR-006).

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use rt_std_log::output::{LogFile, Output, Rotation};
use rt_std_log::ring::{Batch, Stream};

/// An empty folder of this test.
pub fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rt-std-log").join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the folder of an earlier run");
    }
    fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// The names and the texts of the files of a folder, in order.
fn contents(folder: &Path) -> Vec<(String, String)> {
    let entries = fs::read_dir(folder).expect("the folder").map(|entry| entry.expect("an entry").path());
    let mut files: Vec<(String, String)> = entries
        .map(|path| {
            let name = path.file_name().expect("a name").to_string_lossy().into_owned();
            (name, fs::read_to_string(path).expect("a text"))
        })
        .collect();
    files.sort();
    files
}

fn batch(entries: &[&str]) -> Batch {
    let mut batch = Batch::default();
    for entry in entries {
        batch.bytes.extend_from_slice(entry.as_bytes());
        batch.ends.push(batch.bytes.len());
        batch.streams.push(Stream::Log);
    }
    batch
}

fn output(folder: &Path, rotation: Option<Rotation>) -> Output {
    Output::File(LogFile::open(&folder.join("app.log"), rotation).expect("the file"))
}

fn owned(files: &[(&str, &str)]) -> Vec<(String, String)> {
    files.iter().map(|(name, text)| ((*name).to_owned(), (*text).to_owned())).collect()
}

#[test]
fn a_file_grows_from_where_it_ended() {
    let folder = folder("grows");
    assert_eq!(output(&folder, None).write(&batch(&["one\n", "two\n"])).0, 0);
    assert_eq!(output(&folder, None).write(&batch(&["three\n"])).0, 0);
    assert_eq!(contents(&folder), owned(&[("app.log", "one\ntwo\nthree\n")]));
}

#[test]
fn a_large_file_gets_a_number_and_the_oldest_ones_go() {
    let folder = folder("rotates");
    let rotation = Some(Rotation { max_bytes: 4, keep: 2 });
    let mut log = output(&folder, rotation);
    assert_eq!(log.write(&batch(&["a\n", "b\n", "c\n"])).0, 0);
    assert_eq!(contents(&folder), owned(&[("app.log", "c\n"), ("app.log.1", "a\nb\n")]));
    // What the file has counts when it is opened again.
    let mut log = output(&folder, rotation);
    assert_eq!(log.write(&batch(&["d\n"])).0, 0);
    assert_eq!(log.write(&batch(&["e\n", "f\n", "g\n"])).0, 0);
    assert_eq!(contents(&folder), owned(&[("app.log", "g\n"), ("app.log.1", "e\nf\n"), ("app.log.2", "c\nd\n")]));
}

#[test]
fn an_entry_over_the_limit_has_a_file_of_its_own() {
    let folder = folder("alone");
    let mut log = output(&folder, Some(Rotation { max_bytes: 4, keep: 5 }));
    assert_eq!(log.write(&batch(&["a very long one\n", "b\n", "another long one\n"])).0, 0);
    let files = [("app.log", "another long one\n"), ("app.log.1", "b\n"), ("app.log.2", "a very long one\n")];
    assert_eq!(contents(&folder), owned(&files));
}

#[test]
fn without_older_files_a_large_one_is_removed() {
    let folder = folder("none");
    let mut log = output(&folder, Some(Rotation { max_bytes: 2, keep: 0 }));
    assert_eq!(log.write(&batch(&["a\n", "b\n"])).0, 0);
    assert_eq!(contents(&folder), owned(&[("app.log", "b\n")]));
}

#[test]
fn a_file_that_somebody_removed_does_not_stop_the_rotation() {
    let folder = folder("removed");
    let mut log = output(&folder, Some(Rotation { max_bytes: 2, keep: 1 }));
    assert_eq!(log.write(&batch(&["a\n"])).0, 0);
    fs::remove_file(folder.join("app.log")).expect("removed");
    assert_eq!(log.write(&batch(&["b\n"])).0, 0);
    assert_eq!(contents(&folder), owned(&[("app.log", "b\n")]));
}

#[test]
fn entries_that_the_file_does_not_take_are_counted_with_their_error() {
    let folder = folder("lost");
    let mut log = output(&folder, Some(Rotation { max_bytes: 2, keep: 1 }));
    assert!(matches!(log.write(&batch(&["a\n"])), (0, None)));
    fs::remove_dir_all(&folder).expect("removed");
    let (lost, error) = log.write(&batch(&["b\n", "c\n"]));
    assert_eq!((lost, error.map(|error| error.kind())), (2, Some(ErrorKind::NotFound)));
}

#[test]
fn a_folder_that_is_not_there_is_an_error() {
    let folder = folder("missing");
    assert!(LogFile::open(&folder.join("no/app.log"), None).is_err());
}

#[test]
fn what_goes_to_the_streams_is_not_in_the_file() {
    let folder = folder("streams");
    let rotation = Some(Rotation { max_bytes: 5, keep: 2 });
    let mut mixed = batch(&["one\n", "", "two\n", "six\n"]);
    mixed.streams[1] = Stream::Stderr;
    assert_eq!(output(&folder, rotation).write(&mixed).0, 0);
    let files = [("app.log", "six\n"), ("app.log.1", "two\n"), ("app.log.2", "one\n")];
    assert_eq!(contents(&folder), owned(&files));
}
