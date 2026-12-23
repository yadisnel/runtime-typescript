//! `SCRAM-SHA-256` (RFC 5802 and RFC 7677): the client proves that it knows the password, and the server too.

use std::fmt;

use rt_cldr::{Form, normalize};
use rt_crypto::ct::ct_eq;
use rt_crypto::pbkdf2::pbkdf2;
use rt_crypto::{HashAlgorithm, Sha256, sha256};
use rt_std_encoding::{Base64, base64};

/// The name of the mechanism, and that of the one that is tied to the certificate of the server.
pub const PLAIN: &str = "SCRAM-SHA-256";
/// See [`PLAIN`].
pub const PLUS: &str = "SCRAM-SHA-256-PLUS";
/// How many rounds a server can ask for. PostgreSQL asks for 4,096, and a million of them take most of a second.
const MOST_ROUNDS: u32 = 1_000_000;

/// Why the exchange stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A message that is not of SCRAM.
    Malformed,
    /// The server does not know the password, so it is another one.
    Impostor,
    /// The server refused the proof, with its word for it.
    Refused(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed => f.write_str("the server sent a message that is not of SCRAM-SHA-256"),
            Error::Impostor => f.write_str("the server did not prove that it knows the password"),
            Error::Refused(reason) => write!(f, "the server refused the password: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

/// What ties the exchange to the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding<'a> {
    /// There is no TLS, or its certificate gives no digest.
    None,
    /// The client could tie it, and the server did not say that it could.
    NotOffered,
    /// The digest of the certificate of the server (`tls-server-end-point` of RFC 5929).
    Certificate(&'a [u8]),
}

/// An exchange.
pub struct Scram {
    password: Vec<u8>,
    nonce: String,
    /// The first message without what goes before it.
    first: String,
    /// What ties the exchange, as the last message repeats it.
    binding: Vec<u8>,
    header: &'static str,
    signature: Option<Vec<u8>>,
}

fn encode(bytes: &[u8]) -> String {
    base64::encode(bytes, false, true).into_iter().map(char::from).collect()
}

fn decode(text: &str) -> Result<Vec<u8>, Error> {
    base64::decode(text.as_bytes(), Base64 { url: false, strict: true }).map_err(|_| Error::Malformed)
}

/// The password as `SASLprep` (RFC 4013) leaves it. PostgreSQL takes one that has forbidden characters as it is.
fn prepare(password: &str) -> Vec<u8> {
    let is_nothing = |c: &char| matches!(c, '\u{ad}' | '\u{34f}' | '\u{1806}' | '\u{180b}'..='\u{180d}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}');
    let space = |c: char| {
        if matches!(c, '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}') {
            ' '
        } else {
            c
        }
    };
    let mapped = password.chars().filter(|c| !is_nothing(c)).map(|c| u32::from(space(c)));
    let text: String = normalize(Form::Nfkc, mapped).filter_map(char::from_u32).collect();
    let is_forbidden = |c: char| {
        let code = u32::from(c);
        c.is_control()
            || matches!(code, 0x340 | 0x341 | 0x6DD | 0x70F | 0x180E | 0x200E | 0x200F | 0x2028..=0x202E | 0x2061..=0x2063 | 0x206A..=0x206F)
            || matches!(code, 0xE000..=0xF8FF | 0xFDD0..=0xFDEF | 0xFFF9..=0xFFFF | 0x2FF0..=0x2FFB | 0x1D173..=0x1D17A | 0xE0001 | 0xE0020..=0xE007F)
            || code >= 0xF0000
            || code & 0xFFFE == 0xFFFE
    };
    if text.is_empty() || text.contains(is_forbidden) { password.as_bytes().to_vec() } else { text.into_bytes() }
}

impl Scram {
    /// Starts an exchange. `nonce` is a random text of printable characters without commas. PostgreSQL knows the user from
    /// before and does not read `user`.
    #[must_use]
    pub fn new(user: &str, password: &str, nonce: &str, binding: Binding<'_>) -> Self {
        let (header, digest): (_, &[u8]) = match binding {
            Binding::None => ("n,,", &[]),
            Binding::NotOffered => ("y,,", &[]),
            Binding::Certificate(digest) => ("p=tls-server-end-point,,", digest),
        };
        let user = user.replace('=', "=3D").replace(',', "=2C");
        Self {
            password: prepare(password),
            nonce: nonce.to_owned(),
            first: format!("n={user},r={nonce}"),
            binding: [header.as_bytes(), digest].concat(),
            header,
            signature: None,
        }
    }

    /// The first message of the client.
    #[must_use]
    pub fn first(&self) -> String {
        format!("{}{}", self.header, self.first)
    }

    /// The last message of the client, after the first one of the server.
    ///
    /// # Errors
    ///
    /// [`Error::Malformed`], and [`Error::Refused`] when the server says so.
    pub fn respond(&mut self, server: &str) -> Result<String, Error> {
        let mut parts = server.split(',');
        let mut part = |name: &str| parts.next().and_then(|part| part.strip_prefix(name)).ok_or(Error::Malformed);
        let (nonce, salt, rounds) = (part("r=")?, decode(part("s=")?)?, part("i=")?);
        let rounds: u32 = rounds.parse().map_err(|_| Error::Malformed)?;
        // The server adds its own letters after those of the client.
        let is_ours = nonce.strip_prefix(self.nonce.as_str()).is_some_and(|added| !added.is_empty());
        if !is_ours || salt.is_empty() || !(1..=MOST_ROUNDS).contains(&rounds) {
            return Err(Error::Malformed);
        }
        let mut salted = [0; 32];
        pbkdf2::<Sha256>(&self.password, &salt, rounds, &mut salted);
        let hmac = |key: &[u8], text: &[u8]| HashAlgorithm::Sha256.hmac(key, text);
        let last = format!("c={},r={nonce}", encode(&self.binding));
        let text = format!("{},{server},{last}", self.first);
        let client = hmac(&salted, b"Client Key");
        let signature = hmac(&sha256(client.as_ref()), text.as_bytes());
        let proof: Vec<u8> = client.as_ref().iter().zip(signature.as_ref()).map(|(key, sign)| key ^ sign).collect();
        let key = hmac(&salted, b"Server Key");
        self.signature = Some(hmac(key.as_ref(), text.as_bytes()).as_ref().to_vec());
        Ok(format!("{last},p={}", encode(&proof)))
    }

    /// Checks the last message of the server.
    ///
    /// # Errors
    ///
    /// Any of [`Error`].
    pub fn finish(&mut self, server: &str) -> Result<(), Error> {
        let expected = self.signature.take().ok_or(Error::Malformed)?;
        let part = server.split(',').next().unwrap_or_default();
        if let Some(reason) = part.strip_prefix("e=") {
            return Err(Error::Refused(reason.to_owned()));
        }
        let signature = decode(part.strip_prefix("v=").ok_or(Error::Malformed)?)?;
        if ct_eq(&signature, &expected) { Ok(()) } else { Err(Error::Impostor) }
    }
}
