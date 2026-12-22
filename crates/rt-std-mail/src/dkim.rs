//! The signature of a domain on its messages (RFC 6376), with RSA or with Ed25519 (RFC 8463).

use std::fmt;

use rt_crypto::{HashAlgorithm, sha256};
use rt_std_encoding::base64;
use rt_x509::PrivateKey;

use crate::address::is_domain;
use crate::header;

/// The headers that the signature covers when the message has them. RFC 6376 asks for `from`.
const SIGNED: [&str; 11] = [
    "from",
    "to",
    "cc",
    "reply-to",
    "subject",
    "date",
    "message-id",
    "mime-version",
    "content-type",
    "list-unsubscribe",
    "list-unsubscribe-post",
];
/// Those that are signed once more than the message has them, so nobody adds another one on the way.
const SEALED: [&str; 3] = ["from", "subject", "date"];
/// How many characters of the signature go in each line.
const PIECE: usize = 70;

/// Why there is no signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The domain or the selector is not a name.
    Name,
    /// The key is not one of RSA or of Ed25519.
    Key,
    /// The message has no `From`, or no empty line after its headers.
    Message,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Name => "the domain or the selector of DKIM is not a name",
            Error::Key => "the key of DKIM is not one of RSA or of Ed25519",
            Error::Message => "the message has no From header",
        })
    }
}

impl std::error::Error for Error {}

/// Who signs.
#[derive(Clone, Debug)]
pub struct Signer {
    domain: String,
    selector: String,
    key: PrivateKey,
    algorithm: &'static str,
}

fn base64(bytes: &[u8]) -> String {
    base64::encode(bytes, false, true).into_iter().map(char::from).collect()
}

/// A header in the `relaxed` form: its name in small letters and each run of spaces as one.
fn relaxed_header(line: &str) -> String {
    let (name, value) = line.split_once(':').unwrap_or((line, ""));
    let words: Vec<&str> = value.split([' ', '\t', '\r', '\n']).filter(|word| !word.is_empty()).collect();
    format!("{}:{}", name.trim_end().to_ascii_lowercase(), words.join(" "))
}

/// A body in the `relaxed` form: no spaces at the end of a line, each other run of them as one, and no empty lines at the
/// end.
fn relaxed_body(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut empty = 0;
    for line in body.split_inclusive("\r\n") {
        let line = line.trim_end_matches("\r\n").trim_end_matches([' ', '\t']);
        if line.is_empty() {
            empty += 1;
            continue;
        }
        out.push_str(&"\r\n".repeat(std::mem::take(&mut empty)));
        let mut is_space = false;
        for c in line.chars() {
            let was_space = std::mem::replace(&mut is_space, matches!(c, ' ' | '\t'));
            if !is_space {
                out.push(c);
            } else if !was_space {
                out.push(' ');
            }
        }
        out.push_str("\r\n");
    }
    out
}

/// The headers of a message, each one with its lines and without its end.
fn split(headers: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (at, _) in headers.match_indices("\r\n") {
        if !headers[at + 2..].starts_with([' ', '\t']) {
            out.push(&headers[start..at]);
            start = at + 2;
        }
    }
    out
}

impl Signer {
    /// The signer of `domain`, whose public key is in the DNS at `<selector>._domainkey.<domain>`.
    ///
    /// # Errors
    ///
    /// [`Error::Name`] and [`Error::Key`].
    pub fn new(domain: &str, selector: &str, key: PrivateKey) -> Result<Self, Error> {
        if !is_domain(domain) || !is_domain(selector) {
            return Err(Error::Name);
        }
        let algorithm = match key {
            PrivateKey::Rsa(..) => "rsa-sha256",
            PrivateKey::Ed25519(..) => "ed25519-sha256",
            PrivateKey::Ec(..) => return Err(Error::Key),
        };
        Ok(Self { domain: domain.to_owned(), selector: selector.to_owned(), key, algorithm })
    }

    /// The `DKIM-Signature` header of a message, which goes before all of it. `now` is in seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`Error::Message`] and [`Error::Key`], for a key of RSA that is too short.
    pub fn sign(&self, message: &str, now: i64) -> Result<String, Error> {
        let (headers, body) = message.split_once("\r\n\r\n").ok_or(Error::Message)?;
        let headers = format!("{headers}\r\n");
        let headers: Vec<String> = split(&headers).into_iter().map(relaxed_header).collect();
        let having = |name: &str| {
            let is_named = move |header: &&String| header.split_once(':').is_some_and(|(found, _)| found == name);
            headers.iter().filter(is_named).collect::<Vec<_>>()
        };
        if having("from").len() != 1 {
            return Err(Error::Message);
        }
        let mut names = Vec::new();
        let mut signed = String::new();
        for name in SIGNED {
            // The last one goes first (RFC 6376, section 5.4.2).
            for header in having(name).into_iter().rev() {
                names.push(name);
                signed.push_str(header);
                signed.push_str("\r\n");
            }
        }
        names.extend(SEALED);
        let hash = base64(&sha256(relaxed_body(body).as_bytes()));
        let (domain, selector, algorithm) = (&self.domain, &self.selector, self.algorithm);
        let tags = format!(
            "v=1; a={algorithm}; c=relaxed/relaxed; d={domain}; i=@{domain}; q=dns/txt; s={selector}; t={now}; h={}; bh={hash}; b=",
            names.join(" : ")
        );
        let mut out = String::new();
        header::write("DKIM-Signature", tags.split(' '), &mut out);
        signed.push_str(&relaxed_header(&out));
        let signature = base64(&self.sign_text(&signed)?);
        out.truncate(out.len() - 2);
        for piece in signature.as_bytes().chunks(PIECE) {
            out.push_str("\r\n ");
            out.extend(piece.iter().map(|byte| char::from(*byte)));
        }
        out.push_str("\r\n");
        Ok(out)
    }

    fn sign_text(&self, text: &str) -> Result<Vec<u8>, Error> {
        // With Ed25519 the digest is what is signed (RFC 8463, section 3).
        let digest = HashAlgorithm::Sha256.hash(text.as_bytes());
        let input = if matches!(self.key, PrivateKey::Ed25519(..)) { digest.as_ref() } else { text.as_bytes() };
        self.key.sign(input).map_err(|_| Error::Key)
    }
}
