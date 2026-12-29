//! An atomic write whose process is killed leaves the old content or the new one (031 FR-003, story 2). This program
//! runs itself again as the process to kill (`harness = false`).

#[path = "../common/mod.rs"]
mod common;
#[path = "../folder/mod.rs"]
mod folder;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use common::Noise;
use folder::Folder;
use rt_std_fs::ops::{self, WriteOptions};

/// The file that the process to kill writes.
const FILE_VAR: &str = "RT_FS_KILLED_FILE";
const ROUNDS: usize = 1000;
const SIZE: usize = 256 * 1024;
/// The longest life of a process after it says that it starts, in microseconds.
const LONGEST: usize = 4000;
const LETTERS: [u8; 3] = *b"abc";
const ATOMIC: WriteOptions = WriteOptions { mode: None, append: false, atomic: true, sync: false };

/// Writes one content after another until somebody kills the process.
fn write_for_ever(path: &Path) {
    println!("ready");
    std::io::stdout().flush().expect("the parent reads");
    for letter in LETTERS.into_iter().cycle() {
        ops::write(path, &vec![letter; SIZE], ATOMIC).expect("written");
    }
}

/// Starts a process that writes `path`, and kills it after `life`.
fn kill_after(path: &Path, life: Duration) {
    let exe = std::env::current_exe().expect("this program");
    let mut writer = Command::new(exe).env(FILE_VAR, path).stdout(Stdio::piped()).spawn().expect("the writer starts");
    let mut ready = String::new();
    BufReader::new(writer.stdout.take().expect("its output")).read_line(&mut ready).expect("its first line");
    assert_eq!(ready, "ready\n");
    std::thread::sleep(life);
    writer.kill().expect("killed");
    let status = writer.wait().expect("its end");
    assert_eq!(status.code(), None, "the writer ended by itself");
}

/// Removes what the killed process left beside `path`, and gives how many files it was.
fn remove_temporaries(folder: &Folder, path: &Path) -> usize {
    let entries = fs::read_dir(&folder.0).expect("the folder").map(|entry| entry.expect("an entry").path());
    let left: Vec<_> = entries.filter(|entry| entry != path).collect();
    for entry in &left {
        fs::remove_file(entry).expect("removed");
    }
    left.len()
}

fn main() {
    if let Some(path) = std::env::var_os(FILE_VAR) {
        return write_for_ever(Path::new(&path));
    }
    let folder = Folder::new("killed");
    let path = folder.at("a");
    ops::write(&path, &vec![LETTERS[0]; SIZE], ATOMIC).expect("written");
    let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
    let mut halfway = 0;
    for round in 0..ROUNDS {
        let life = u64::try_from(noise.below(LONGEST)).expect("a small number");
        kill_after(&path, Duration::from_micros(life));
        let data = fs::read(&path).expect("the file is there");
        assert_eq!(data.len(), SIZE, "round {round}");
        assert!(LETTERS.contains(&data[0]) && data.iter().all(|byte| *byte == data[0]), "round {round}: a mixed file");
        halfway += remove_temporaries(&folder, &path);
    }
    // A temporary file that stayed is a write that did not end.
    assert!(halfway > 0, "no kill came in the middle of a write");
}
