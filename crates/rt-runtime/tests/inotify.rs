//! The descriptor by which `rt dev` knows that a file changed (041 FR-002).

#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io::{ErrorKind, Read as _};
use std::path::Path;

use rt_runtime::inotify::{Inotify, mask};

/// The bytes of an event before its name (`inotify(7)`).
const HEADER: usize = 16;

#[test]
fn an_event_comes_for_each_change_of_a_folder() {
    let folder = std::env::temp_dir().join(format!("rt-inotify-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let inotify = Inotify::new().expect("a descriptor");
    inotify.add(&folder, mask::CLOSE_WRITE).expect("a watch");
    inotify.add(&folder, mask::CLOSE_WRITE | mask::DELETE).expect("the same watch");
    let mut events = File::from(inotify.try_clone().expect("a duplicate"));
    let mut next = || {
        let mut buffer = [0; 4096];
        let length = events.read(&mut buffer).expect("an event");
        assert!(length > HEADER);
        let mask = u32::from_ne_bytes(buffer[4..8].try_into().expect("four bytes"));
        let name = buffer[HEADER..length].split(|byte| *byte == 0).next().expect("a name");
        (mask, String::from_utf8(name.to_vec()).expect("a text"))
    };
    fs::write(folder.join("a.ts"), "1").expect("written");
    assert_eq!(next(), (mask::CLOSE_WRITE, "a.ts".to_owned()));
    fs::remove_file(folder.join("a.ts")).expect("removed");
    assert_eq!(next(), (mask::DELETE, "a.ts".to_owned()));
    fs::remove_dir_all(&folder).expect("removed");
    assert_eq!(inotify.add(&folder, mask::CREATE).expect_err("it is gone").kind(), ErrorKind::NotFound);
    assert_eq!(inotify.add(Path::new("a\0b"), mask::CREATE).expect_err("no path").kind(), ErrorKind::InvalidInput);
}
