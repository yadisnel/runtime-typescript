//! The snapshots of a file of tests (055 FR-003): `__snapshots__/<file>.snap` next to it has the text of each one, under
//! its name, with a mark before each line so that a review sees where it ends.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rt_json_core::{Value, parse, to_string};

/// The folder of the snapshots, next to the tests.
const FOLDER: &str = "__snapshots__";
const NAME: &str = "=== ";
const LINE: &str = "| ";

/// The texts of a file, by the name of each snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshots(BTreeMap<String, String>);

/// What the snapshots of a run change in the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Those that the file did not have.
    pub added: usize,
    /// Those with another text, written because `-u` asks for it.
    pub updated: usize,
    /// Those that no test takes now, removed because `-u` asks for it.
    pub removed: usize,
}

/// The file with the snapshots of the tests in `tests`.
#[must_use]
pub fn path_of(tests: &Path) -> PathBuf {
    let name = tests.file_name().unwrap_or_default().to_string_lossy();
    tests.with_file_name(FOLDER).join(format!("{name}.snap"))
}

impl Snapshots {
    /// The snapshots in a text that [`Snapshots::text`] wrote.
    ///
    /// # Errors
    ///
    /// The number of the first line that it does not write.
    pub fn of(text: &str) -> Result<Self, usize> {
        let mut found: Vec<(String, Vec<&str>)> = Vec::new();
        for (place, line) in text.split_terminator('\n').enumerate() {
            let wrong = place + 1;
            if let Some(name) = line.strip_prefix(NAME) {
                let name = parse(name.as_bytes()).ok().and_then(|name| name.as_str().map(str::to_owned));
                found.push((name.ok_or(wrong)?, Vec::new()));
            } else if let Some(line) = line.strip_prefix(LINE) {
                found.last_mut().ok_or(wrong)?.1.push(line);
            } else if !line.is_empty() {
                return Err(wrong);
            }
        }
        Ok(Self(found.into_iter().map(|(name, lines)| (name, lines.join("\n"))).collect()))
    }

    /// Reads a file; one that is not there has none.
    ///
    /// # Errors
    ///
    /// What is wrong with the file.
    pub fn read(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(text) => {
                Self::of(&text).map_err(|line| format!("`{}` has a line that rt did not write: {line}", path.display()))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("cannot read `{}`: {error}", path.display())),
        }
    }

    /// The text of the file.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        for (name, text) in &self.0 {
            let name = to_string(&Value::String(name.clone())).unwrap_or_default();
            // Writing to a string cannot fail.
            let _ = writeln!(out, "{NAME}{name}");
            for line in text.split('\n') {
                let _ = writeln!(out, "{LINE}{line}");
            }
            out.push('\n');
        }
        out
    }

    /// The text that `name` has, when it is another one than `taken`.
    #[must_use]
    pub fn other_than(&self, name: &str, taken: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str).filter(|text| *text != taken)
    }

    /// The snapshots with those that the tests took. One with another text stays as it was, unless `update` says; so
    /// does one that no test took, and `is_whole` says that every test of the file ran.
    #[must_use]
    pub fn with(&self, taken: &BTreeMap<String, String>, update: bool, is_whole: bool) -> (Self, Changes) {
        let mut changes = Changes::default();
        let mut kept = self.0.clone();
        if update && is_whole {
            kept.retain(|name, _| taken.contains_key(name));
            changes.removed = self.0.len() - kept.len();
        }
        for (name, text) in taken {
            match kept.get(name) {
                None => changes.added += 1,
                Some(old) if old != text && update => changes.updated += 1,
                Some(_) => continue,
            }
            kept.insert(name.clone(), text.clone());
        }
        (Self(kept), changes)
    }

    /// Writes the file, or removes it when no snapshot is left.
    ///
    /// # Errors
    ///
    /// Those of the disk.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        if self.0.is_empty() {
            return fs::remove_file(path);
        }
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        fs::write(path, self.text())
    }
}

/// The lines that two texts do not share: `-` before those of the snapshot, `+` before those of now.
#[must_use]
pub fn difference(kept: &str, taken: &str) -> String {
    let (old, new): (Vec<&str>, Vec<&str>) = (kept.split('\n').collect(), taken.split('\n').collect());
    let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let ends = old[same..].iter().rev().zip(new[same..].iter().rev()).take_while(|(a, b)| a == b).count();
    let mut out = String::from("- snapshot\n+ received\n");
    if same > 0 {
        out.push_str("\n  ...");
    }
    for (mark, lines) in [('-', &old[same..old.len() - ends]), ('+', &new[same..new.len() - ends])] {
        for line in lines {
            let _ = write!(out, "\n{mark} {line}");
        }
    }
    if ends > 0 {
        out.push_str("\n  ...");
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use super::{Changes, Snapshots, difference, path_of};

    fn texts(all: &[(&str, &str)]) -> BTreeMap<String, String> {
        all.iter().map(|(name, text)| ((*name).to_owned(), (*text).to_owned())).collect()
    }

    #[test]
    fn any_text_comes_back_from_its_file() {
        let all = texts(&[("a > 1", ""), ("a > 2", "one\n\n=== \"x\"\n| two\r\n"), ("a\n\"b\"", "tab\t")]);
        let snapshots = Snapshots(all);
        assert_eq!(Snapshots::of(&snapshots.text()), Ok(snapshots));
        assert_eq!(Snapshots::of(""), Ok(Snapshots::default()));
    }

    #[test]
    fn a_line_that_rt_did_not_write_is_told() {
        assert_eq!(Snapshots::of("| a\n"), Err(1));
        assert_eq!(Snapshots::of("=== \"a\"\n| a\n\nb\n"), Err(4));
        assert_eq!(Snapshots::of("=== a\n"), Err(1));
    }

    #[test]
    fn only_an_update_changes_what_is_there() {
        let kept = Snapshots(texts(&[("a", "1"), ("gone", "2")]));
        let taken = texts(&[("a", "3"), ("new", "4")]);
        let (next, changes) = kept.with(&taken, false, true);
        assert_eq!((next.0, changes.added), (texts(&[("a", "1"), ("gone", "2"), ("new", "4")]), 1));
        let (next, changes) = kept.with(&taken, true, true);
        assert_eq!(
            (next.0, changes),
            (texts(&[("a", "3"), ("new", "4")]), Changes { added: 1, updated: 1, removed: 1 })
        );
        let (next, _) = kept.with(&taken, true, false);
        assert_eq!(next.0, texts(&[("a", "3"), ("gone", "2"), ("new", "4")]), "a test that did not run keeps its own");
        assert_eq!((kept.other_than("a", "1"), kept.other_than("a", "3")), (None, Some("1")));
    }

    #[test]
    fn the_file_is_next_to_the_tests() {
        assert_eq!(path_of(Path::new("tests/a.test.ts")), Path::new("tests/__snapshots__/a.test.ts.snap"));
    }

    #[test]
    fn a_difference_shows_the_lines_that_change() {
        assert_eq!(difference("a\nb\nc", "a\nx\ny\nc"), "- snapshot\n+ received\n\n  ...\n- b\n+ x\n+ y\n  ...");
        assert_eq!(difference("a", "b"), "- snapshot\n+ received\n\n- a\n+ b");
    }
}
