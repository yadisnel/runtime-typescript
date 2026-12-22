//! Why there is no certificate.

use std::fmt;
use std::time::Duration;

use rt_json_core::Value;

/// The longest text of the authority that an error keeps, in characters.
const LONGEST_DETAIL: usize = 500;

/// Why a request to the authority failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The authority was not reached.
    Connection(String),
    /// The authority refused a request.
    Refused(Problem),
    /// A response that does not follow RFC 8555.
    Response(&'static str),
    /// The authority did not accept that this server answers for the domain.
    Domain {
        /// The domain.
        domain: String,
        /// What happened, in the words of the authority when it said it.
        detail: String,
    },
    /// The authority only takes accounts of its customers, and there is no [`super::External`].
    ExternalAccount,
    /// The authority did not finish in time.
    TimedOut,
    /// A key that is not of the algorithm.
    Key,
}

impl Error {
    /// How long the authority asked to wait.
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        if let Error::Refused(problem) = self { problem.retry_after } else { None }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Connection(text) => write!(f, "the certificate authority was not reached: {text}"),
            Error::Refused(problem) => write!(f, "the certificate authority refused the request: {problem}"),
            Error::Response(text) => write!(f, "a response of the certificate authority {text}"),
            Error::Domain { domain, detail } => write!(f, "{domain} was not validated: {detail}"),
            Error::ExternalAccount => f.write_str("the certificate authority needs the account of a customer"),
            Error::TimedOut => f.write_str("the certificate authority did not finish in time"),
            Error::Key => f.write_str("the key is not one of ECDSA with P-256"),
        }
    }
}

impl std::error::Error for Error {}

/// An error document (RFC 7807) of the authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The status of the response, or 0 for a problem inside another document.
    pub status: u16,
    /// The type, such as `rateLimited`, without its prefix.
    pub kind: String,
    /// The explanation.
    pub detail: String,
    /// The `Retry-After` of the response.
    pub retry_after: Option<Duration>,
}

impl Problem {
    pub(super) fn read(value: &Value) -> Self {
        let text = |value: &Value, name| clean(value.get(name).and_then(Value::as_str).unwrap_or_default());
        let kind = text(value, "type");
        let mut detail = text(value, "detail");
        for part in value.get("subproblems").and_then(Value::as_array).unwrap_or_default() {
            let domain = part.get("identifier").map(|identifier| text(identifier, "value")).unwrap_or_default();
            detail = clean(&format!("{detail}; {domain}: {}", text(part, "detail")));
        }
        let kind = kind.strip_prefix("urn:ietf:params:acme:error:").unwrap_or(&kind).to_owned();
        Self { status: 0, kind, detail, retry_after: None }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.status, self.kind, self.detail)
    }
}

/// A text of the authority for a log: short and in one line.
fn clean(text: &str) -> String {
    text.chars().take(LONGEST_DETAIL).map(|c| if c.is_control() { ' ' } else { c }).collect()
}
