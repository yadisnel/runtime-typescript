//! The migrations of a project, whose files `rt sql new` names and `std/sql/migrations.ts` runs.

use std::fmt::{self, Write as _};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folder of the migrations in a project.
pub const FOLDER: &str = "migrations";
/// How many digits the number of a new one has at least.
const DIGITS: usize = 4;
const UP: &str = ".sql";
const DOWN: &str = ".down.sql";

/// A migration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migration {
    /// Its number.
    pub version: u128,
    /// The name of its file.
    pub file: String,
    /// Its statements.
    pub text: String,
}

/// Why the migrations of a project cannot be read or written.
#[derive(Debug)]
pub enum Error {
    /// A file or the folder.
    Io(PathBuf, io::Error),
    /// A file whose name has no number.
    Name(String),
    /// Two files with one number.
    Twice(String, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(path, error) => write!(f, "cannot use `{}`: {error}", path.display()),
            Self::Name(file) => write!(f, "`{FOLDER}/{file}` is not the name of a migration, such as `0001_users.sql`"),
            Self::Twice(one, other) => write!(f, "`{one}` and `{other}` have the same number"),
        }
    }
}

impl std::error::Error for Error {}

/// Whether `name` can be that of a migration.
#[must_use]
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The number and the name of a file without what it ends in.
fn parts(stem: &str) -> Option<(u128, &str)> {
    let (digits, name) = stem.split_once('_')?;
    let is_number = digits.len() >= DIGITS && digits.chars().all(|c| c.is_ascii_digit());
    (is_number && is_name(name)).then(|| digits.parse().ok().map(|version| (version, name)))?
}

/// Reads those of a folder in their order, without those that undo another. There are none when there is no folder.
///
/// # Errors
///
/// [`Error`]
pub fn read(folder: &Path) -> Result<Vec<Migration>, Error> {
    let failed = |path: &Path, error| Error::Io(path.to_path_buf(), error);
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(|error| failed(folder, error))?,
    };
    let mut all: Vec<Migration> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| failed(folder, error))?;
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(stem) = file.strip_suffix(DOWN).or_else(|| file.strip_suffix(UP)) else { continue };
        let Some((version, _)) = parts(stem) else { return Err(Error::Name(file)) };
        if !file.ends_with(DOWN) {
            let text = fs::read_to_string(entry.path()).map_err(|error| failed(&entry.path(), error))?;
            all.push(Migration { version, file, text });
        }
    }
    all.sort_by(|one, other| (one.version, &one.file).cmp(&(other.version, &other.file)));
    match all.windows(2).find(|pair| pair[0].version == pair[1].version) {
        Some(pair) => Err(Error::Twice(pair[0].file.clone(), pair[1].file.clone())),
        None => Ok(all),
    }
}

/// The hash of the names and of the texts of the migrations, which changes with any of them.
#[must_use]
pub fn hash(all: &[Migration]) -> String {
    let mut whole = String::new();
    for Migration { file, text, .. } in all {
        let _ = write!(whole, "{}:{file}{}:{text}", file.len(), text.len());
    }
    let mut hash = String::new();
    for byte in rt_blake3::hash(whole.as_bytes()) {
        let _ = write!(hash, "{byte:02x}");
    }
    hash
}

/// Writes a new migration after `before` with the file that undoes it, and gives their names.
///
/// # Errors
///
/// [`Error`]
pub fn write(folder: &Path, before: &[Migration], name: &str, (up, down): (&str, &str)) -> Result<[String; 2], Error> {
    let version = before.last().map_or(1, |last| last.version + 1);
    let stem = format!("{version:0DIGITS$}_{name}");
    let files = [format!("{stem}{UP}"), format!("{stem}{DOWN}")];
    fs::create_dir_all(folder).map_err(|error| Error::Io(folder.to_path_buf(), error))?;
    for (file, text) in files.iter().zip([up, down]) {
        let path = folder.join(file);
        fs::write(&path, text).map_err(|error| Error::Io(path, error))?;
    }
    Ok(files)
}
