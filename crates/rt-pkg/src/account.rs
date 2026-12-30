//! What a person does in a registry with their account (061 `contracts/api-registry.md`): they log in, publish, and
//! withdraw a version.

use std::time::Duration;

use rt_http_proto::http1::{Request, Response};
use rt_json_core::{Value, parse};
use rtc_diag::Code;

use crate::http::{Address, Client};
use crate::name::parts;
use crate::publish::Packed;
use crate::trouble::Trouble;

/// The most bytes of an answer.
pub(crate) const MAX_ANSWER: usize = 1 << 20;
/// How long the registry may take to check a package, which it does before it answers, and some more.
const CHECKING: Duration = Duration::from_mins(6);
/// The name of this client in the device flow (RFC 8628).
const CLIENT_ID: &str = "rt";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const FORM: &str = "application/x-www-form-urlencoded";
/// How long to wait between two questions when the registry does not say it, and how much more when it asks for it
/// (RFC 8628, sections 3.2 and 3.5).
const INTERVAL: u64 = 5;

/// Why a registry did not do it.
#[derive(Debug)]
pub enum Failure {
    /// It does not answer, or not as its contract says.
    Registry(Trouble),
    /// It refuses, with its reason.
    Refused(String),
}

/// The start of a login: what the person opens in a browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    device: String,
    /// The code that the page asks for.
    pub code: String,
    /// The page.
    pub page: String,
    /// The seconds between two questions.
    pub interval: u64,
    /// The seconds that the code lasts.
    pub lasts: u64,
}

/// Where a login is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Login {
    /// The person has not finished.
    Waiting,
    /// The registry asks for more seconds between questions.
    Slower(u64),
    /// The token.
    Done(String),
}

/// An account in a registry.
#[derive(Debug)]
pub struct Account {
    client: Client,
    registry: String,
    token: Option<String>,
}

/// A text of a registry that goes to a terminal: without the characters that move the cursor or change the colours.
#[must_use]
pub fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').collect()
}

pub(crate) fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn seconds(value: &Value, key: &str) -> Option<u64> {
    value.get(key)?.as_i64().and_then(|n| u64::try_from(n).ok())
}

/// A value of a form.
pub(crate) fn escaped(text: &str) -> String {
    let one = |byte: u8| match byte {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
        _ => format!("%{byte:02X}"),
    };
    text.bytes().map(one).collect()
}

pub(crate) fn form(pairs: &[(&str, &str)]) -> Vec<u8> {
    let pairs: Vec<String> = pairs.iter().map(|(key, value)| format!("{key}={}", escaped(value))).collect();
    pairs.join("&").into_bytes()
}

/// Whether a token may go to an address: only over TLS, or without leaving this machine.
pub(crate) fn is_private(address: &Address) -> bool {
    address.is_secure || matches!(address.host.as_str(), "localhost" | "127.0.0.1" | "[::1]")
}

impl Account {
    /// The account of a token in a registry, or nobody.
    ///
    /// # Errors
    ///
    /// When a token cannot go to that address.
    pub fn new(registry: &str, token: Option<String>) -> Result<Self, Failure> {
        let registry = registry.trim_end_matches('/').to_owned();
        let wrong = |why: &str| Failure::Registry(unreachable(&registry, why));
        let address = Address::parse(&registry)
            .ok_or_else(|| wrong("it is not an address that starts with https:// or http://"))?;
        if !is_private(&address) {
            return Err(wrong("an account goes only to an address that starts with https://"));
        }
        let client = Client::new().map_err(|why| wrong(&why))?.waiting(CHECKING);
        Ok(Self { client, registry, token })
    }

    fn odd(&self, status: u16) -> Failure {
        Failure::Registry(unreachable(&self.registry, &format!("it answers with the status {status}")))
    }

    /// Sends a request and gives the answer, whatever its status.
    fn ask(&mut self, method: &str, path: &str, kind: &str, body: Vec<u8>) -> Result<Response, Failure> {
        let mut request = Request::new(method, "/").header("Accept", "application/json").body(body);
        if !request.body.is_empty() {
            request = request.header("Content-Type", kind);
        }
        if let Some(token) = &self.token {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }
        let answer = self.client.send(&format!("{}/api/v1/{path}", self.registry), &request, MAX_ANSWER);
        answer.map_err(|why| Failure::Registry(unreachable(&self.registry, &why)))
    }

    /// Sends a form and gives the answer, whatever its status.
    pub(crate) fn ask_form(&mut self, path: &str, body: Vec<u8>) -> Result<Response, Failure> {
        self.ask("POST", path, FORM, body)
    }

    /// The JSON of an answer that is right; the reason of the registry when it refuses.
    fn done(&self, answer: &Response) -> Result<Value, Failure> {
        let value = parse(&answer.body).ok();
        match answer.status {
            200..=299 => Ok(value.unwrap_or(Value::Null)),
            401 => Err(Failure::Refused(format!("`{}` does not know this account: run `rt login`", self.registry))),
            400..=499 => match value.as_ref().and_then(|value| text(value, "detail")) {
                Some(detail) => Err(Failure::Refused(plain(&detail))),
                None => Err(self.odd(answer.status)),
            },
            status => Err(self.odd(status)),
        }
    }

    /// Uploads a package.
    ///
    /// # Errors
    ///
    /// When the registry refuses it or does not answer.
    pub fn publish(&mut self, package: &Packed) -> Result<(), Failure> {
        let (scope, word) = parts(&package.name);
        let path = format!("packages/{scope}/{word}/{}", package.version);
        let answer = self.ask("PUT", &path, "application/zstd", package.archive.clone())?;
        let value = self.done(&answer)?;
        if text(&value, "checksum").as_deref() == Some(package.checksum.as_str()) {
            return Ok(());
        }
        Err(Failure::Registry(unreachable(&self.registry, "it did not receive the archive that was sent")))
    }

    /// Withdraws a version, or brings it back.
    ///
    /// # Errors
    ///
    /// When the registry refuses it or does not answer.
    pub fn yank(&mut self, name: &str, version: &str, is_yanked: bool) -> Result<(), Failure> {
        let (scope, word) = parts(name);
        let path = format!("packages/{scope}/{word}/{version}/yanked");
        let body = format!("{{\"yanked\":{is_yanked}}}").into_bytes();
        let answer = self.ask("PUT", &path, "application/json", body)?;
        self.done(&answer).map(|_| ())
    }

    /// Starts a login.
    ///
    /// # Errors
    ///
    /// When the registry refuses it or does not answer as its contract says.
    pub fn start(&mut self) -> Result<Start, Failure> {
        let answer = self.ask_form("device/code", form(&[("client_id", CLIENT_ID)]))?;
        let value = self.done(&answer)?;
        let start = || {
            Some(Start {
                device: text(&value, "device_code")?,
                code: plain(&text(&value, "user_code")?),
                page: plain(&text(&value, "verification_uri")?),
                interval: seconds(&value, "interval").unwrap_or(INTERVAL),
                lasts: seconds(&value, "expires_in")?,
            })
        };
        start().ok_or_else(|| self.odd(answer.status))
    }

    /// Asks whether the person has finished.
    ///
    /// # Errors
    ///
    /// When they refused, the code ran out, or the registry does not answer.
    pub fn poll(&mut self, start: &Start) -> Result<Login, Failure> {
        let body = form(&[("grant_type", DEVICE_GRANT), ("device_code", &start.device), ("client_id", CLIENT_ID)]);
        let answer = self.ask_form("device/token", body)?;
        let value = parse(&answer.body).unwrap_or(Value::Null);
        if answer.status == 200 {
            let is_token = |token: &String| !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic());
            let token = text(&value, "access_token").filter(is_token);
            return token.map(Login::Done).ok_or_else(|| self.odd(answer.status));
        }
        match text(&value, "error").as_deref() {
            Some("authorization_pending") => Ok(Login::Waiting),
            Some("slow_down") => Ok(Login::Slower(INTERVAL)),
            Some("access_denied") => Err(Failure::Refused("the login was refused in the browser".to_owned())),
            Some("expired_token") => Err(Failure::Refused("the code ran out: run `rt login` again".to_owned())),
            _ => Err(self.odd(answer.status)),
        }
    }

    /// Makes the token of this account worthless.
    ///
    /// # Errors
    ///
    /// When the registry refuses it or does not answer.
    pub fn end(&mut self) -> Result<(), Failure> {
        let answer = self.ask("DELETE", "tokens/current", "", Vec::new())?;
        // A token that the registry does not know is as good as ended.
        if answer.status == 401 { Ok(()) } else { self.done(&answer).map(|_| ()) }
    }
}

pub(crate) fn unreachable(registry: &str, why: &str) -> Trouble {
    Trouble::of(Code::DepSource, format!("cannot use the registry `{registry}`: {why}"))
}
