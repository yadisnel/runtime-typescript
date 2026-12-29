//! The key that signs the releases (058 FR-005). Its seed lives in Vault and comes and goes through a pipe with the
//! program `vault`: it is in no file, no argument, no variable and no message.

use std::io::Write as _;
use std::process::{Command, Stdio};

use rt_crypto::curve25519::Ed25519KeyPair;
use rt_pkg::archive::hex;
use rt_pkg::release::{Key, unhex};

/// The variable with the path of the secret in Vault.
pub const PATH_VARIABLE: &str = "RT_RELEASE_KEY";
/// The field of the secret with the seed, in hexadecimal.
const FIELD: &str = "seed";

/// Where the seed is.
#[derive(Clone, Debug)]
pub struct Vault {
    /// The program, `vault`.
    pub program: String,
    /// The path of the secret.
    pub path: String,
}

impl Vault {
    /// The seed of the key.
    ///
    /// # Errors
    ///
    /// When `vault` does not give one. The message has nothing of what it gave.
    pub fn read(&self) -> Result<[u8; 32], String> {
        let field = format!("-field={FIELD}");
        let mut command = Command::new(&self.program);
        command.args(["kv", "get", &field, &self.path]).stdin(Stdio::null()).stderr(Stdio::inherit());
        let output = command.output().map_err(|error| format!("`{}` does not start: {error}", self.program))?;
        if !output.status.success() {
            return Err(format!("`{}` gave no `{FIELD}` of `{}`", self.program, self.path));
        }
        let seed = std::str::from_utf8(&output.stdout).ok().and_then(|text| unhex(text.trim()));
        seed.ok_or_else(|| format!("the field `{FIELD}` of `{}` is not a seed of 32 bytes in hexadecimal", self.path))
    }

    /// Keeps the seed of a new key. A secret that is there already stays as it was.
    ///
    /// # Errors
    ///
    /// When there is a secret at the path, or `vault` does not write it.
    pub fn write(&self, seed: &[u8; 32]) -> Result<(), String> {
        // `-cas=0` writes only when there is nothing at the path, and `-` reads the value from the pipe.
        let field = format!("{FIELD}=-");
        let mut command = Command::new(&self.program);
        command.args(["kv", "put", "-cas=0", &self.path, &field]).stdin(Stdio::piped()).stdout(Stdio::null());
        let started = |error| format!("`{}` does not start: {error}", self.program);
        let mut child = command.spawn().map_err(started)?;
        let sent = child.stdin.take().map_or(Ok(()), |mut pipe| pipe.write_all(hex(seed).as_bytes()));
        let status = child.wait().map_err(|error| format!("`{}`: {error}", self.program))?;
        if status.success() && sent.is_ok() {
            return Ok(());
        }
        Err(format!("`{}` did not write `{}`: is there a key already?", self.program, self.path))
    }
}

/// Makes a key, keeps its seed in Vault and gives its line of `release-keys.txt`.
///
/// # Errors
///
/// When the system gives no random bytes, or Vault does not keep the seed.
pub fn create(vault: &Vault, name: &str, (from, until): (&str, &str)) -> Result<String, String> {
    let seed: [u8; 32] = rt_random::Source::os().bytes().map_err(|error| format!("no random bytes: {error}"))?;
    let public = Ed25519KeyPair::from_seed(&seed).public_key();
    let key = Key { name: name.to_owned(), public, from: from.to_owned(), until: until.to_owned() };
    // What does not read back would be a key that nobody can use.
    let line = Some(key.line()).filter(|line| Key::parse(line).as_ref() == Some(&key));
    let line = line.ok_or("a key takes a name without spaces, and its first and last day as `YYYY-MM-DD`")?;
    vault.write(&seed)?;
    Ok(line)
}
