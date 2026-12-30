//! How the certificate of a server is, as `rt tls status` tells it (032 FR-012). The server leaves it in a file, without any
//! key.

use std::path::Path;

use rt_json_core::{Number, Object, Value, parse, to_string};
use rt_std_fs::ops::{self, WriteOptions};
use rt_x509::Certificate;
use rt_x509::ext::GeneralName;

/// The file, in the folder of `tls.storage`.
pub const FILE: &str = "status.json";
/// Its permissions: for the user of the process only.
const FILE_MODE: u32 = 0o600;

/// The last time that the server asked for a certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// When, in seconds since 1970.
    pub at: i64,
    /// Why it gave none; without it there is a new one.
    pub error: Option<String>,
}

/// How a certificate is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The domains that it is for.
    pub domains: Vec<String>,
    /// Who signs it.
    pub issuer: Option<String>,
    /// When it ends, in seconds since 1970.
    pub ends: Option<i64>,
    /// The last attempt to renew it.
    pub attempt: Option<Attempt>,
}

/// The domains of a certificate.
#[must_use]
pub fn domains(certificate: &Certificate) -> Vec<String> {
    let name = |name: &GeneralName| if let GeneralName::Dns(name) = name { Some(name.clone()) } else { None };
    certificate.subject_alt_names.iter().filter_map(name).collect()
}

fn number(value: i64) -> Value {
    Value::Number(Number::Int(value))
}

fn optional<T>(value: Option<T>, json: impl Fn(T) -> Value) -> Value {
    value.map_or(Value::Null, json)
}

impl Status {
    /// This status with what `certificate` says.
    #[must_use]
    pub fn with(self, certificate: &Certificate) -> Self {
        let issuer = Some(certificate.issuer.to_rfc4514());
        Self { domains: domains(certificate), issuer, ends: Some(certificate.not_after), ..self }
    }

    /// Its JSON.
    #[must_use]
    pub fn json(&self) -> String {
        let mut out = Object::new();
        out.insert("domains", Value::Array(self.domains.iter().cloned().map(Value::String).collect()));
        out.insert("issuer", optional(self.issuer.clone(), Value::String));
        out.insert("ends", optional(self.ends, number));
        let attempt = |attempt: &Attempt| {
            let mut out = Object::new();
            out.insert("at", number(attempt.at));
            out.insert("error", optional(attempt.error.clone(), Value::String));
            Value::Object(out)
        };
        out.insert("attempt", optional(self.attempt.as_ref(), attempt));
        // Only a number that is not finite has no JSON.
        to_string(&Value::Object(out)).unwrap_or_default()
    }

    /// The status that [`Status::json`] wrote.
    #[must_use]
    pub fn read(json: &[u8]) -> Option<Self> {
        let value = parse(json).ok()?;
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let attempt = value
            .get("attempt")
            .and_then(|own| Some(Attempt { at: own.get("at")?.as_i64()?, error: own.get("error").and_then(text) }));
        Some(Self {
            domains: value.get("domains")?.as_array()?.iter().filter_map(text).collect(),
            issuer: value.get("issuer").and_then(text),
            ends: value.get("ends").and_then(Value::as_i64),
            attempt,
        })
    }

    /// That of the certificate in the PEM file `cert`.
    ///
    /// # Errors
    ///
    /// Why the file has no certificate.
    pub fn of_file(cert: &Path) -> Result<Self, String> {
        let chain = Certificate::from_pem_all(&super::read(cert)?).ok().unwrap_or_default();
        let first = chain.first().ok_or_else(|| format!("`{}` has no certificate", cert.display()))?;
        Ok(Self::default().with(first))
    }

    /// The one that a server left in `folder`.
    ///
    /// # Errors
    ///
    /// Why there is none.
    pub fn of_folder(folder: &Path) -> Result<Self, String> {
        let text = super::read(&folder.join(FILE))?;
        Self::read(text.as_bytes())
            .ok_or_else(|| format!("`{}` is not what a server writes", folder.join(FILE).display()))
    }

    /// Leaves it in `folder`. It blocks.
    ///
    /// # Errors
    ///
    /// Why it is not there.
    pub fn write(&self, folder: &Path) -> Result<(), String> {
        let how = WriteOptions { mode: Some(FILE_MODE), append: false, atomic: true, sync: false };
        ops::write(&folder.join(FILE), self.json().as_bytes(), how).map_err(|error| error.to_string())
    }
}
