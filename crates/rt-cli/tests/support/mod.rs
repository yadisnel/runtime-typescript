//! A project in a folder of its own, and `rt` run in it as a program.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A manifest without the metrics of a server, whose module a toolchain without the library does not have.
pub const MANIFEST: &str =
    "[package]\nname = \"app\"\nversion = \"1.0.0\"\n\n[observability]\nmetrics = false\ntraces = false\n";

/// A project in a folder of its own, removed at the end of the test.
pub struct Project(pub PathBuf);

impl Project {
    pub fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let project = Self(std::env::temp_dir().join(format!("rt-cli-{}-{number}", std::process::id())));
        for (path, text) in files {
            project.write(path, text.as_bytes());
        }
        project
    }

    /// A project with a manifest and these files.
    pub fn app(files: &[(&str, &str)]) -> Self {
        let project = Self::new(files);
        project.write("rt.toml", MANIFEST.as_bytes());
        project
    }

    pub fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        fs::write(path, bytes).expect("the file");
    }

    pub fn rt(&self, line: &str) -> Ran {
        self.rt_in(".", line)
    }

    pub fn rt_in(&self, folder: &str, line: &str) -> Ran {
        let output = self.command(folder, line).output();
        Ran::of(&output.expect("rt runs"))
    }

    /// `rt` with the arguments of `line`, in a folder of the project.
    pub fn command(&self, folder: &str, line: &str) -> Command {
        let folder = self.0.join(folder);
        // A test that needs a toolchain leaves one here.
        let own = self.0.join("toolchain/bin/rt");
        let mut command = Command::new(if own.is_file() { own } else { PathBuf::from(env!("CARGO_BIN_EXE_rt")) });
        command.args(line.split_whitespace()).current_dir(folder).env_remove("NO_COLOR");
        // Cargo leaves nothing among what the person has downloaded.
        command.env("CARGO_HOME", self.0.join("cargo-home"));
        command.env("XDG_CACHE_HOME", self.0.join("user-cache"));
        command
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Ran {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Ran {
    pub fn of(output: &Output) -> Self {
        let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("UTF-8");
        Self { code: output.status.code().expect("a code"), out: text(&output.stdout), err: text(&output.stderr) }
    }

    pub fn new(code: i32, out: &str, err: &str) -> Self {
        Self { code, out: out.to_owned(), err: err.to_owned() }
    }
}
