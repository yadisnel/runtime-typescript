//! The signature of AWS, version 4, as S3 reads it: in a header, in an address or in a form.

use std::fmt;
use std::sync::Arc;

use rt_crypto::{HashAlgorithm, sha256};
use rt_std_encoding::hex;
use rt_x509::time::civil_from_days;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const DAY: i64 = 86_400;
/// What goes in place of the digest of a body that nobody knows yet.
const UNSIGNED: &str = "UNSIGNED-PAYLOAD";

/// The keys of an account.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The public name of the key.
    pub access_key: String,
    /// The secret.
    pub secret_key: String,
    /// The token of keys that end.
    pub session_token: Option<String>,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Credentials({})", self.access_key)
    }
}

/// A request to a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The method.
    pub method: &'static str,
    /// `http` or `https`.
    pub scheme: String,
    /// The machine, with its port when it is not that of the scheme.
    pub host: String,
    /// The path, encoded.
    pub path: String,
    /// The names and the values of the query, not encoded.
    pub query: Vec<(String, String)>,
    /// The headers, with their names in small letters and without `host`.
    pub headers: Vec<(String, String)>,
    /// The body, which others may keep.
    pub body: Arc<Vec<u8>>,
}

/// Encodes every byte but those of `A-Z a-z 0-9 - . _ ~`, and the slashes of a path.
#[must_use]
pub fn encode(text: &str, is_path: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) || (is_path && byte == b'/') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.extend(hex::encode(&[byte], true).into_iter().map(char::from));
        }
    }
    out
}

/// A moment as `20130524T000000Z`.
#[must_use]
pub fn stamp(now: i64) -> String {
    let (year, month, day) = civil_from_days(now.div_euclid(DAY));
    let second = now.rem_euclid(DAY);
    format!("{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z", second / 3600, second / 60 % 60, second % 60)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    hex::encode(bytes, false).into_iter().map(char::from).collect()
}

impl Request {
    /// The query in the order of the signature.
    fn canonical_query(&self) -> String {
        let mut pairs: Vec<(String, String)> =
            self.query.iter().map(|(name, value)| (encode(name, false), encode(value, false))).collect();
        pairs.sort();
        let pairs: Vec<String> = pairs.into_iter().map(|(name, value)| format!("{name}={value}")).collect();
        pairs.join("&")
    }

    /// The target of the request line.
    #[must_use]
    pub fn target(&self) -> String {
        let query = self.canonical_query();
        if query.is_empty() { self.path.clone() } else { format!("{}?{query}", self.path) }
    }

    /// The whole address.
    #[must_use]
    pub fn url(&self) -> String {
        format!("{}://{}{}", self.scheme, self.host, self.target())
    }

    /// The headers that are signed, with their names and their lines.
    fn canonical_headers(&self) -> (String, String) {
        let mut headers: Vec<(&str, String)> = vec![("host", self.host.clone())];
        for (name, value) in &self.headers {
            headers.push((name, value.split_ascii_whitespace().collect::<Vec<_>>().join(" ")));
        }
        headers.sort();
        let names: Vec<&str> = headers.iter().map(|(name, _)| *name).collect();
        let lines: String = headers.iter().flat_map(|(name, value)| [name, ":", value, "\n"]).collect();
        (names.join(";"), lines)
    }
}

/// Who signs, in a region.
#[derive(Clone, Debug)]
pub struct Signer {
    credentials: Credentials,
    region: String,
}

impl Signer {
    /// A signer with these keys.
    #[must_use]
    pub fn new(credentials: Credentials, region: &str) -> Self {
        Self { credentials, region: region.to_owned() }
    }

    /// The value of the credential for a day.
    pub(crate) fn credential(&self, stamp: &str) -> String {
        format!("{}/{}", self.credentials.access_key, self.scope(stamp))
    }

    pub(crate) fn token(&self) -> Option<&str> {
        self.credentials.session_token.as_deref()
    }

    fn scope(&self, stamp: &str) -> String {
        format!("{}/{}/s3/aws4_request", &stamp[..8], self.region)
    }

    /// The signature of a text, such as the policy of a form in base64, for the day of `stamp`.
    #[must_use]
    pub fn signature(&self, stamp: &str, text: &str) -> String {
        let hmac = |key: &[u8], text: &str| HashAlgorithm::Sha256.hmac(key, text.as_bytes());
        let mut key = hmac(format!("AWS4{}", self.credentials.secret_key).as_bytes(), &stamp[..8]);
        for part in [self.region.as_str(), "s3", "aws4_request"] {
            key = hmac(key.as_ref(), part);
        }
        hex(hmac(key.as_ref(), text).as_ref())
    }

    fn sign(&self, request: &Request, stamp: &str, digest: &str) -> (String, String) {
        let (names, headers) = request.canonical_headers();
        let (method, path, query) = (request.method, &request.path, request.canonical_query());
        let canonical = format!("{method}\n{path}\n{query}\n{headers}\n{names}\n{digest}");
        let text = format!("{ALGORITHM}\n{stamp}\n{}\n{}", self.scope(stamp), hex(&sha256(canonical.as_bytes())));
        (names, self.signature(stamp, &text))
    }

    /// Adds the headers that sign a request and its body. `now` is in seconds since 1970.
    #[must_use]
    pub fn authorize(&self, mut request: Request, now: i64) -> Request {
        let stamp = stamp(now);
        let digest = hex(&sha256(&request.body));
        request.headers.push(("x-amz-content-sha256".into(), digest.clone()));
        request.headers.push(("x-amz-date".into(), stamp.clone()));
        if let Some(token) = self.token() {
            request.headers.push(("x-amz-security-token".into(), token.to_owned()));
        }
        let (names, signature) = self.sign(&request, &stamp, &digest);
        let credential = self.credential(&stamp);
        let value = format!("{ALGORITHM} Credential={credential},SignedHeaders={names},Signature={signature}");
        request.headers.push(("authorization".into(), value));
        request
    }

    /// The address that lets anybody make a request for `seconds`, with the headers that it has.
    #[must_use]
    pub fn presign(&self, mut request: Request, now: i64, seconds: u32) -> String {
        let stamp = stamp(now);
        let (names, _) = request.canonical_headers();
        let mut add = |name: &str, value: String| request.query.push((name.to_owned(), value));
        add("X-Amz-Algorithm", ALGORITHM.to_owned());
        add("X-Amz-Credential", self.credential(&stamp));
        add("X-Amz-Date", stamp.clone());
        add("X-Amz-Expires", seconds.to_string());
        add("X-Amz-SignedHeaders", names);
        if let Some(token) = self.token() {
            add("X-Amz-Security-Token", token.to_owned());
        }
        let (_, signature) = self.sign(&request, &stamp, UNSIGNED);
        format!("{}&X-Amz-Signature={signature}", request.url())
    }
}
