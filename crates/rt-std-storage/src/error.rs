//! Why an operation of `rt:storage` failed, as the program sees it.

use std::fmt;
use std::io;

use rt_abi::calls::Answer;

use crate::answer::Refusal;
use crate::s3;

/// An error, with the `code` of the `StorageError` of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageError {
    /// Its code, of 005.
    pub code: &'static str,
    /// The text for a person.
    pub message: String,
}

impl StorageError {
    /// An error with a code and a text.
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    /// Something that is open no more, or that never was.
    #[must_use]
    pub fn closed() -> Self {
        Self::new("ERR_STORAGE_CLOSED", "the bucket, the upload or the object is closed")
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StorageError {}

impl From<StorageError> for Answer {
    fn from(error: StorageError) -> Self {
        Self::of_texts(vec![error.message, error.code.to_owned()])
    }
}

impl From<s3::Error> for StorageError {
    fn from(error: s3::Error) -> Self {
        let code = match error {
            s3::Error::Bucket | s3::Error::Endpoint => "ERR_STORAGE_CONFIG",
            s3::Error::Key => "ERR_STORAGE_KEY",
            s3::Error::Header | s3::Error::Expiry | s3::Error::Range | s3::Error::Count => "ERR_STORAGE_OPTIONS",
        };
        Self::new(code, error.to_string())
    }
}

impl From<Refusal> for StorageError {
    fn from(refusal: Refusal) -> Self {
        let code = match refusal.status {
            0 => "ERR_STORAGE_NETWORK",
            401 | 403 => "ERR_STORAGE_DENIED",
            404 => "ERR_STORAGE_NOT_FOUND",
            416 => "ERR_STORAGE_OPTIONS",
            _ => "ERR_STORAGE_SERVER",
        };
        Self::new(code, refusal.to_string())
    }
}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::new("ERR_STORAGE_FILE", format!("the folder of the bucket failed: {error}"))
    }
}
