//! The keys of the accounts and of the certificates, sealed with AES-256-GCM (032 FR-010).

use std::fmt;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

use rt_std_crypto::aead::{Algorithm, decrypt, encrypt};
use rt_std_crypto::random::Pool;
use rt_std_crypto::{Error as CryptoError, Secret};
use rt_std_encoding::{Base64, base64};
use rt_std_fs::ops::{self, WriteOptions};

/// The start of a sealed record, with the version of its form.
const VERSION: &[u8] = b"rtk1";
const NONCE_LEN: usize = 12;
/// The permissions of the folder and of its files: for the user of the process only.
const FOLDER_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;
/// The file that a process locks while it asks for a certificate. No record has a name that starts with a dot.
const CLAIM: &str = ".renewing";
/// The longest name of a record.
const LONGEST_NAME: usize = 255;

/// Why a record was not read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// `tls.storage_key` is not the base64 of 32 bytes.
    Key,
    /// A name that is not one of a file.
    Name,
    /// The record was changed, has another name or was sealed with another key.
    Sealed,
    /// The system gave no random bytes.
    Random,
    /// The system did not read or write the file.
    File(rt_std_fs::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Key => f.write_str("the storage key of [tls] is the base64 of 32 bytes"),
            Error::Name => {
                f.write_str("a name with other characters than letters, digits, dots, hyphens and underscores")
            }
            Error::Sealed => f.write_str("the record was changed, or sealed with another storage key"),
            Error::Random => f.write_str("the system gave no random bytes"),
            Error::File(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// The key that seals the records.
#[derive(Clone, Debug)]
pub struct StorageKey(Secret);

impl StorageKey {
    /// The key in `text`, the base64 or the base64url of 32 bytes. Spaces around it do not count, because a file ends
    /// with a line break.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn parse(text: &str) -> Result<Self, Error> {
        let text = text.trim().as_bytes();
        let url = text.iter().any(|byte| matches!(byte, b'-' | b'_'));
        let bytes = base64::decode(text, Base64 { url, strict: false }).map_err(|_| Error::Key)?;
        let key = Secret::from(bytes);
        if key.len() == Algorithm::Aes256Gcm.key_len() { Ok(Self(key)) } else { Err(Error::Key) }
    }

    /// Seals the record `name`.
    ///
    /// # Errors
    ///
    /// [`Error::Random`].
    pub fn seal(&self, name: &str, record: &[u8], random: &mut Pool) -> Result<Vec<u8>, Error> {
        let nonce = random.array::<NONCE_LEN>().map_err(|_| Error::Random)?;
        let sealed = encrypt(Algorithm::Aes256Gcm, &self.0, &nonce, record, name.as_bytes()).map_err(of_crypto)?;
        Ok([VERSION, &nonce, &sealed].concat())
    }

    /// The record `name` that [`StorageKey::seal`] sealed.
    ///
    /// # Errors
    ///
    /// [`Error::Sealed`].
    pub fn open(&self, name: &str, sealed: &[u8]) -> Result<Secret, Error> {
        let rest = sealed.strip_prefix(VERSION).and_then(|rest| rest.split_first_chunk::<NONCE_LEN>());
        let (nonce, sealed) = rest.ok_or(Error::Sealed)?;
        let record = decrypt(Algorithm::Aes256Gcm, &self.0, nonce, sealed, name.as_bytes()).map_err(of_crypto)?;
        Ok(record.into())
    }
}

/// The length of the key and of the nonce are right, so the record is what is wrong.
fn of_crypto(_: CryptoError) -> Error {
    Error::Sealed
}

/// The records in a folder, a file for each one. Its functions block, so a core calls them on the blocking pool.
#[derive(Clone, Debug)]
pub struct Folder {
    path: PathBuf,
    key: StorageKey,
}

/// The right to ask for a certificate, of one process at a time. The system takes it back when the process ends.
#[derive(Debug)]
pub struct Claim {
    _locked: File,
}

impl Folder {
    /// The records in `path`, which is made when it is not there.
    ///
    /// # Errors
    ///
    /// [`Error::File`].
    pub fn open(path: &Path, key: StorageKey) -> Result<Self, Error> {
        ops::make_folder(path, true, Some(FOLDER_MODE)).map_err(Error::File)?;
        Ok(Self { path: path.to_owned(), key })
    }

    /// The right to ask for a certificate, or `None` while another process has it.
    ///
    /// # Errors
    ///
    /// [`Error::File`].
    pub fn claim(&self) -> Result<Option<Claim>, Error> {
        let path = self.path.join(CLAIM);
        let how = WriteOptions { mode: Some(FILE_MODE), append: true, atomic: false, sync: false };
        ops::write(&path, b"", how).map_err(Error::File)?;
        let file = File::options().append(true).open(&path);
        let file = file.map_err(|error| Error::File(rt_std_fs::Error::of("openat", &path)(error)))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Claim { _locked: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(Error::File(rt_std_fs::Error::of("flock", &path)(error))),
        }
    }

    /// The file of the record `name`.
    fn file(&self, name: &str) -> Result<PathBuf, Error> {
        let fits = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
        let is_name =
            !name.is_empty() && name.len() <= LONGEST_NAME && !name.starts_with('.') && name.bytes().all(fits);
        if is_name { Ok(self.path.join(name)) } else { Err(Error::Name) }
    }

    /// Writes the record `name`. Whoever reads it at the same time has the old one or the new one, whole.
    ///
    /// # Errors
    ///
    /// Any of [`Error`] but [`Error::Key`].
    pub fn write(&self, name: &str, record: &[u8], random: &mut Pool) -> Result<(), Error> {
        let file = self.file(name)?;
        let sealed = self.key.seal(name, record, random)?;
        let how = WriteOptions { mode: Some(FILE_MODE), append: false, atomic: true, sync: true };
        ops::write(&file, &sealed, how).map_err(Error::File)
    }

    /// The record `name`, or `None` when nobody wrote it.
    ///
    /// # Errors
    ///
    /// [`Error::Name`], [`Error::Sealed`] and [`Error::File`].
    pub fn read(&self, name: &str) -> Result<Option<Secret>, Error> {
        match ops::read(&self.file(name)?) {
            Ok(sealed) => self.key.open(name, &sealed).map(Some),
            Err(error) if error.code() == "ENOENT" => Ok(None),
            Err(error) => Err(Error::File(error)),
        }
    }
}
