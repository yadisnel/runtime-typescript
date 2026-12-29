//! Where the tokens of the registries are (061 `contracts/api-registry.md`, `rt login`): in the keyring of the system,
//! through `secret-tool`, or in a file that only the user reads. No message has a token.

use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

use rt_toml::tree::{self, Value};

use crate::edit;
use crate::lock::quoted;

/// The variable with the token of a machine that nobody logs in to.
pub const TOKEN_VARIABLE: &str = "RT_REGISTRY_TOKEN";
/// The program of libsecret that speaks to the Secret Service.
const KEYRING: &str = "secret-tool";
const TABLE: &str = "tokens";
/// Only the user reads and writes.
const PRIVATE: u32 = 0o600;

/// Where a token was left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// In the keyring of the system.
    Keyring,
    /// In this file.
    File(PathBuf),
}

/// The tokens of the user.
#[derive(Clone, Debug)]
pub struct Credentials {
    file: PathBuf,
}

/// Runs the program of the keyring, with a text for its standard input; nothing when it does not end well.
fn keyring(arguments: &[&str], input: Option<&str>) -> Option<String> {
    let mut command = Command::new(KEYRING);
    command.args(arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    // It reads to the end of the input, which comes when this end is dropped.
    let written = child.stdin.take()?.write_all(input.unwrap_or_default().as_bytes());
    let output = child.wait_with_output().ok()?;
    (written.is_ok() && output.status.success()).then(|| String::from_utf8(output.stdout).ok())?
}

impl Credentials {
    /// The tokens of a folder of the user.
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self { file: folder.join("credentials.toml") }
    }

    /// The tokens of who runs this; nothing without a `HOME`.
    #[must_use]
    pub fn of_user() -> Option<Self> {
        let home = env::var_os("HOME").map(PathBuf::from).filter(|path| path.is_absolute())?;
        Some(Self::new(&home.join(".rt")))
    }

    /// The token for a registry.
    #[must_use]
    pub fn token(&self, registry: &str) -> Option<String> {
        let kept = keyring(&["lookup", "service", "rt", "registry", registry], None);
        let kept = kept.map(|token| token.trim_end().to_owned()).filter(|token| !token.is_empty());
        kept.or_else(|| self.in_file(registry))
    }

    fn in_file(&self, registry: &str) -> Option<String> {
        let root = tree::parse(&fs::read_to_string(&self.file).ok()?).ok()?;
        let Value::Table(table) = &root.get(TABLE)?.value else { return None };
        match &table.get(registry)?.value {
            Value::String(token) => Some(token.clone()),
            _ => None,
        }
    }

    /// Keeps the token for a registry, in the place of the one it had.
    ///
    /// # Errors
    ///
    /// When there is no keyring and the file cannot be written.
    pub fn keep(&self, registry: &str, token: &str) -> io::Result<Kept> {
        let label = format!("rt: {registry}");
        let store = ["store", "--label", &label, "service", "rt", "registry", registry];
        if keyring(&store, Some(token)).is_some() {
            self.change(|text| edit::unset(text, &[TABLE], registry))?;
            return Ok(Kept::Keyring);
        }
        self.change(|text| edit::set(text, &[TABLE], registry, &quoted(token)))?;
        Ok(Kept::File(self.file.clone()))
    }

    /// Forgets the token for a registry.
    ///
    /// # Errors
    ///
    /// When the file cannot be written.
    pub fn forget(&self, registry: &str) -> io::Result<()> {
        // Without a keyring there is nothing in it.
        let _ = keyring(&["clear", "service", "rt", "registry", registry], None);
        self.change(|text| edit::unset(text, &[TABLE], registry))
    }

    /// Changes the file whole or not at all. Its text never is in one that others read.
    fn change(&self, change: impl Fn(&str) -> Result<String, String>) -> io::Result<()> {
        let old = match fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        let new = change(&old).map_err(io::Error::other)?;
        if new == old {
            return Ok(());
        }
        fs::create_dir_all(self.file.parent().unwrap_or(&self.file))?;
        let beside = self.file.with_extension(format!("{}.new", std::process::id()));
        let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(PRIVATE).open(&beside)?;
        let written = file.write_all(new.as_bytes()).and_then(|()| fs::rename(&beside, &self.file));
        if written.is_err() {
            let _ = fs::remove_file(&beside);
        }
        written
    }
}
