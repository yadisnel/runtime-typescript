//! The requests of a bucket.

use core::net::{Ipv4Addr, Ipv6Addr};
use std::fmt;
use std::sync::Arc;

use rt_crypto::sha256;
use rt_json_core::{Object, Value, to_string};
use rt_std_encoding::base64;
use rt_x509::time::civil_from_days;

use crate::sigv4::{Credentials, Request, Signer, encode, stamp};
use crate::xml::escape;

/// The longest key, in bytes.
const LONGEST_KEY: usize = 1024;
/// The metadata of an object, in bytes.
const MOST_METADATA: usize = 2048;
/// How many keys go in a request to delete.
pub const MOST_DELETED: usize = 1000;
/// How long a signed address is good at most: the key that signs it ends after a week.
const LONGEST_EXPIRY: u32 = 604_800;
/// The largest body of a form (5 GiB).
const LARGEST_FORM: u64 = 5 << 30;
const METADATA: &str = "x-amz-meta-";

/// Why there is no request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The name of the bucket or of the region.
    Bucket,
    /// The address of the server.
    Endpoint,
    /// A key that is empty, longer than 1,024 bytes, or with `.` or `..` between its slashes.
    Key,
    /// A header or some metadata that is not printable ASCII, or that is too long.
    Header,
    /// A time out of 1 second to 7 days.
    Expiry,
    /// A range that ends before it starts.
    Range,
    /// No key or more than 1,000 of them.
    Count,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Bucket => "the bucket or its region has a wrong name",
            Error::Endpoint => "the endpoint is not an http or https address without a path",
            Error::Key => "a key has 1 to 1,024 bytes, and no `.` or `..` between its slashes",
            Error::Header => {
                "the headers and the metadata are printable ASCII, and the metadata has 2,048 bytes at most"
            }
            Error::Expiry => "a signed address is good for 1 second to 7 days",
            Error::Range => "the range ends before it starts",
            Error::Count => "a request deletes 1 to 1,000 keys",
        })
    }
}

impl std::error::Error for Error {}

/// Where a bucket is.
#[derive(Clone, Debug, Default)]
pub struct Place {
    /// The name of the bucket.
    pub bucket: String,
    /// The region, or `None` for `us-east-1`.
    pub region: Option<String>,
    /// The address of a server that is not of AWS.
    pub endpoint: Option<String>,
    /// Whether the bucket goes in the path. `None` is for the usual: in the path with an endpoint, and in the name of the
    /// machine with AWS.
    pub force_path_style: Option<bool>,
}

/// What goes with an object.
#[derive(Clone, Debug, Default)]
pub struct PutOptions {
    /// `Content-Type`.
    pub content_type: Option<String>,
    /// `Cache-Control`.
    pub cache_control: Option<String>,
    /// More data of the program.
    pub metadata: Vec<(String, String)>,
}

/// The limits of a form.
#[derive(Clone, Debug, Default)]
pub struct Conditions {
    /// The largest file, in bytes.
    pub max_size: Option<u64>,
    /// How its type starts.
    pub content_type_prefix: Option<String>,
}

/// A form that uploads a file from a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    /// Where it goes.
    pub url: String,
    /// Its fields, which go before the file.
    pub fields: Vec<(String, String)>,
}

/// A bucket and who signs its requests.
#[derive(Clone, Debug)]
pub struct Bucket {
    name: String,
    signer: Signer,
    scheme: String,
    host: String,
    /// The path before the key: `/`, or `/<bucket>/`.
    root: String,
}

fn is_name(name: &str) -> bool {
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || b".-_".contains(&byte);
    (1..=63).contains(&name.len()) && name.bytes().all(fits) && !name.starts_with('.') && !name.contains("..")
}

pub(crate) fn check_key(key: &str) -> Result<(), Error> {
    // A program on the way takes `.` and `..` out of a path, so the key would be another one.
    let is_right = (1..=LONGEST_KEY).contains(&key.len()) && !key.split('/').any(|part| part == "." || part == "..");
    if is_right { Ok(()) } else { Err(Error::Key) }
}

fn is_value(text: &str) -> bool {
    text.bytes().all(|byte| matches!(byte, b' '..=b'~')) && text.trim() == text
}

impl PutOptions {
    pub(crate) fn headers(&self) -> Result<Vec<(String, String)>, Error> {
        let mut out = Vec::new();
        for (name, value) in [("content-type", &self.content_type), ("cache-control", &self.cache_control)] {
            out.extend(value.as_ref().map(|value| (name.to_owned(), value.clone())));
        }
        let is_token = |name: &str| {
            !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        };
        let size: usize = self.metadata.iter().map(|(name, value)| name.len() + value.len()).sum();
        if size > MOST_METADATA || !self.metadata.iter().all(|(name, _)| is_token(name)) {
            return Err(Error::Header);
        }
        for (name, value) in &self.metadata {
            let name = METADATA.to_owned() + &name.to_ascii_lowercase();
            if out.iter().any(|(known, _)| *known == name) {
                return Err(Error::Header);
            }
            out.push((name, value.clone()));
        }
        if out.iter().all(|(_, value)| is_value(value)) { Ok(out) } else { Err(Error::Header) }
    }
}

impl Bucket {
    /// A bucket in its place.
    ///
    /// # Errors
    ///
    /// [`Error::Bucket`] and [`Error::Endpoint`].
    pub fn new(place: &Place, credentials: Credentials) -> Result<Self, Error> {
        let (name, region) = (place.bucket.as_str(), place.region.as_deref().unwrap_or("us-east-1"));
        if !is_name(name) || !is_name(region) {
            return Err(Error::Bucket);
        }
        let (scheme, server) = match &place.endpoint {
            Some(endpoint) => split_endpoint(endpoint)?,
            None if region.starts_with("cn-") => ("https", format!("s3.{region}.amazonaws.com.cn")),
            None => ("https", format!("s3.{region}.amazonaws.com")),
        };
        // The certificate of `*.s3.<region>.amazonaws.com` is not for a name with a dot more, and an address of numbers has
        // no names before it.
        let machine = server.split(':').next().unwrap_or_default();
        let is_number = server.starts_with('[') || machine.parse::<Ipv4Addr>().is_ok();
        let usual = place.endpoint.is_some() || name.contains('.');
        let in_path = is_number || place.force_path_style.unwrap_or(usual);
        let (host, root) =
            if in_path { (server, format!("/{name}/")) } else { (format!("{name}.{server}"), "/".to_owned()) };
        let signer = Signer::new(credentials, region);
        Ok(Self { name: name.to_owned(), signer, scheme: scheme.to_owned(), host, root })
    }

    /// The same bucket with other keys, when those of before end.
    #[must_use]
    pub fn with_credentials(&self, credentials: Credentials, region: &str) -> Self {
        Self { signer: Signer::new(credentials, region), ..self.clone() }
    }

    fn request(&self, method: &'static str, key: &str, query: &[(&str, &str)]) -> Request {
        Request {
            method,
            scheme: self.scheme.clone(),
            host: self.host.clone(),
            path: self.root.clone() + &encode(key, true),
            query: query.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect(),
            headers: Vec::new(),
            body: Arc::default(),
        }
    }

    fn object(&self, method: &'static str, key: &str, query: &[(&str, &str)]) -> Result<Request, Error> {
        check_key(key)?;
        Ok(self.request(method, key, query))
    }

    /// Uploads a whole object.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] and [`Error::Header`], as every request with a key and options.
    pub fn put(&self, key: &str, body: Arc<Vec<u8>>, options: &PutOptions, now: i64) -> Result<Request, Error> {
        let request = Request { headers: options.headers()?, body, ..self.object("PUT", key, &[])? };
        Ok(self.signer.authorize(request, now))
    }

    /// Reads an object, or its bytes from the first of `range` to the last one, both of them included.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] and [`Error::Range`].
    pub fn get(&self, key: &str, range: Option<(u64, u64)>, now: i64) -> Result<Request, Error> {
        let mut request = self.object("GET", key, &[])?;
        if let Some((first, last)) = range {
            if last < first {
                return Err(Error::Range);
            }
            request.headers.push(("range".into(), format!("bytes={first}-{last}")));
        }
        Ok(self.signer.authorize(request, now))
    }

    /// Reads what an object has around it.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn head(&self, key: &str, now: i64) -> Result<Request, Error> {
        Ok(self.signer.authorize(self.object("HEAD", key, &[])?, now))
    }

    /// Deletes an object.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn delete(&self, key: &str, now: i64) -> Result<Request, Error> {
        Ok(self.signer.authorize(self.object("DELETE", key, &[])?, now))
    }

    /// Deletes up to 1,000 objects. The answer has only those that stay.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] and [`Error::Count`].
    pub fn delete_many(&self, keys: &[String], now: i64) -> Result<Request, Error> {
        if !(1..=MOST_DELETED).contains(&keys.len()) {
            return Err(Error::Count);
        }
        keys.iter().try_for_each(|key| check_key(key))?;
        let mut body = "<Delete xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">".to_owned();
        for key in keys {
            for piece in ["<Object><Key>", &escape(key), "</Key></Object>"] {
                body.push_str(piece);
            }
        }
        body.push_str("<Quiet>true</Quiet></Delete>");
        let mut request = Request { body: Arc::new(body.into_bytes()), ..self.request("POST", "", &[("delete", "")]) };
        // S3 takes no such request without a digest of its body.
        request.headers.push(("x-amz-checksum-sha256".into(), base64_text(&sha256(&request.body))));
        Ok(self.signer.authorize(request, now))
    }

    /// Lists a page of keys. `token` is that of the page before.
    #[must_use]
    pub fn list(&self, prefix: &str, delimiter: &str, token: Option<&str>, now: i64) -> Request {
        let mut query = vec![("list-type", "2"), ("encoding-type", "url")];
        let more = [("prefix", Some(prefix)), ("delimiter", Some(delimiter)), ("continuation-token", token)];
        query.extend(
            more.into_iter().filter_map(|(name, value)| Some((name, value.filter(|value| !value.is_empty())?))),
        );
        self.signer.authorize(self.request("GET", "", &query), now)
    }

    /// Copies an object of this bucket.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn copy(&self, from: &str, to: &str, now: i64) -> Result<Request, Error> {
        check_key(from)?;
        let mut request = self.object("PUT", to, &[])?;
        request.headers.push(("x-amz-copy-source".into(), format!("/{}/{}", self.name, encode(from, true))));
        Ok(self.signer.authorize(request, now))
    }

    /// Starts an upload in parts.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] and [`Error::Header`].
    pub fn create_upload(&self, key: &str, options: &PutOptions, now: i64) -> Result<Request, Error> {
        let request = Request { headers: options.headers()?, ..self.object("POST", key, &[("uploads", "")])? };
        Ok(self.signer.authorize(request, now))
    }

    /// Uploads a part.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn upload_part(
        &self,
        key: &str,
        upload: &str,
        number: u32,
        body: Arc<Vec<u8>>,
        now: i64,
    ) -> Result<Request, Error> {
        let query = [("partNumber", number.to_string()), ("uploadId", upload.to_owned())];
        let request = self.object("PUT", key, &query.each_ref().map(|(name, value)| (*name, value.as_str())))?;
        Ok(self.signer.authorize(Request { body, ..request }, now))
    }

    /// Ends an upload with the number and the tag of each part.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn complete_upload(
        &self,
        key: &str,
        upload: &str,
        parts: &[(u32, String)],
        now: i64,
    ) -> Result<Request, Error> {
        let part = |(number, etag): &(u32, String)| {
            format!("<Part><PartNumber>{number}</PartNumber><ETag>{}</ETag></Part>", escape(etag))
        };
        let parts: String = parts.iter().map(part).collect();
        let body = format!(
            "<CompleteMultipartUpload xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">{parts}</CompleteMultipartUpload>"
        );
        let request = self.object("POST", key, &[("uploadId", upload)])?;
        Ok(self.signer.authorize(Request { body: Arc::new(body.into_bytes()), ..request }, now))
    }

    /// Throws away an upload and its parts, which cost money until then.
    ///
    /// # Errors
    ///
    /// [`Error::Key`].
    pub fn abort_upload(&self, key: &str, upload: &str, now: i64) -> Result<Request, Error> {
        Ok(self.signer.authorize(self.object("DELETE", key, &[("uploadId", upload)])?, now))
    }

    /// An address to read an object for `seconds`.
    ///
    /// # Errors
    ///
    /// [`Error::Key`] and [`Error::Expiry`].
    pub fn presign_get(&self, key: &str, seconds: u32, now: i64) -> Result<String, Error> {
        check_expiry(seconds)?;
        Ok(self.signer.presign(self.object("GET", key, &[])?, now, seconds))
    }

    /// An address to upload an object for `seconds`. The upload has to have the type and the size that go here.
    ///
    /// # Errors
    ///
    /// [`Error::Key`], [`Error::Expiry`] and [`Error::Header`].
    pub fn presign_put(
        &self,
        key: &str,
        seconds: u32,
        content_type: Option<&str>,
        size: Option<u64>,
        now: i64,
    ) -> Result<String, Error> {
        check_expiry(seconds)?;
        let options = PutOptions { content_type: content_type.map(str::to_owned), ..PutOptions::default() };
        let mut request = Request { headers: options.headers()?, ..self.object("PUT", key, &[])? };
        request.headers.extend(size.map(|size| ("content-length".to_owned(), size.to_string())));
        Ok(self.signer.presign(request, now, seconds))
    }

    /// A form to upload an object for `seconds`, with the limits of the server.
    ///
    /// # Errors
    ///
    /// [`Error::Key`], [`Error::Expiry`] and [`Error::Header`].
    pub fn presign_post(&self, key: &str, seconds: u32, conditions: &Conditions, now: i64) -> Result<Form, Error> {
        check_expiry(seconds)?;
        check_key(key)?;
        let stamp = stamp(now);
        // The page writes `${filename}` in a key as the name of the file, and the key here is a whole one.
        if key.contains("${filename}") {
            return Err(Error::Key);
        }
        let mut fields = vec![
            ("key".to_owned(), key.to_owned()),
            ("x-amz-algorithm".to_owned(), "AWS4-HMAC-SHA256".to_owned()),
            ("x-amz-credential".to_owned(), self.signer.credential(&stamp)),
            ("x-amz-date".to_owned(), stamp.clone()),
        ];
        fields.extend(self.signer.token().map(|token| ("x-amz-security-token".to_owned(), token.to_owned())));
        let mut rules = vec![object("bucket", &self.name)];
        rules.extend(fields.iter().map(|(name, value)| object(name, value)));
        if let Some(prefix) = &conditions.content_type_prefix {
            if !is_value(prefix) {
                return Err(Error::Header);
            }
            rules.push(Value::Array(["starts-with", "$Content-Type", prefix].map(Value::from).into()));
        }
        if let Some(size) = conditions.max_size {
            let size = i64::try_from(size.min(LARGEST_FORM)).unwrap_or(i64::MAX);
            rules.push(Value::Array(vec!["content-length-range".into(), 0i64.into(), size.into()]));
        }
        let mut policy = Object::new();
        policy.insert("expiration", iso(now + i64::from(seconds)));
        policy.insert("conditions", Value::Array(rules));
        let policy = base64_text(to_string(&Value::Object(policy)).or(Err(Error::Header))?.as_bytes());
        let signature = self.signer.signature(&stamp, &policy);
        fields.extend([("policy".to_owned(), policy), ("x-amz-signature".to_owned(), signature)]);
        Ok(Form { url: format!("{}://{}{}", self.scheme, self.host, self.root), fields })
    }
}

pub(crate) fn check_expiry(seconds: u32) -> Result<(), Error> {
    if (1..=LONGEST_EXPIRY).contains(&seconds) { Ok(()) } else { Err(Error::Expiry) }
}

fn object(name: &str, value: &str) -> Value {
    let mut object = Object::new();
    object.insert(name, value);
    Value::Object(object)
}

fn base64_text(bytes: &[u8]) -> String {
    base64::encode(bytes, false, true).into_iter().map(char::from).collect()
}

/// A moment as `2013-05-24T00:00:00Z`.
fn iso(now: i64) -> String {
    let (year, month, day) = civil_from_days(now.div_euclid(86_400));
    let second = now.rem_euclid(86_400);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", second / 3600, second / 60 % 60, second % 60)
}

/// The scheme and the machine of an address, with the port when it is not the usual one: a client writes `Host` so, and the
/// signature covers it.
fn split_endpoint(endpoint: &str) -> Result<(&'static str, String), Error> {
    let (scheme, rest) = endpoint.split_once("://").ok_or(Error::Endpoint)?;
    let (scheme, usual) = match scheme.to_ascii_lowercase().as_str() {
        "https" => ("https", ":443"),
        "http" => ("http", ":80"),
        _ => return Err(Error::Endpoint),
    };
    let host = rest.strip_suffix('/').unwrap_or(rest).to_ascii_lowercase();
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.ends_with(']') => (name, Some(port)),
        _ => (host.as_str(), None),
    };
    let is_port = port.is_none_or(|port| port.parse::<u16>().is_ok_and(|port| port > 0) && !port.starts_with('+'));
    let is_machine = match name.strip_prefix('[') {
        Some(rest) => rest.strip_suffix(']').is_some_and(|ip| ip.parse::<Ipv6Addr>().is_ok()),
        None => name.len() <= 253 && name.split('.').all(|label| !label.is_empty() && is_name(label)),
    };
    if !is_port || !is_machine {
        return Err(Error::Endpoint);
    }
    Ok((scheme, host.strip_suffix(usual).unwrap_or(&host).to_owned()))
}
