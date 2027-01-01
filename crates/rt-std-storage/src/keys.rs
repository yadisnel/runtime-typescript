//! Who gives the keys of an account: the program, the environment, the container or the machine of AWS.

use std::cell::RefCell;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use rt_json_core::parse;
use rt_std_http::client::{Client, Content, Request};
use rt_std_net::wait::Gate;

use crate::answer::iso_date;
use crate::error::StorageError;
use crate::sigv4::Credentials;
use crate::web::{Url, read_all};

/// The address of the keys of a container in Amazon ECS.
const CONTAINER: &str = "http://169.254.170.2";
/// The addresses out of this machine to which a container may send its token: those of ECS and of EKS.
const CONTAINERS: [&str; 3] = ["169.254.170.2", "169.254.170.23", "fd00:ec2::23"];
/// The address of the metadata of a machine of Amazon EC2.
const MACHINE: &str = "http://169.254.169.254";
const ROLES: &str = "/latest/meta-data/iam/security-credentials/";
/// How long the token of the metadata is good, in seconds.
const TOKEN_TIME: &str = "21600";
/// How long an answer of these addresses may take. They are next to the program.
const TIMEOUT: Duration = Duration::from_secs(5);
/// The longest answer of these addresses.
const MOST: usize = 64 << 10;
/// Keys that end in so many seconds are asked for again.
const BEFORE_END: i64 = 300;

fn missing(why: impl Into<String>) -> StorageError {
    StorageError::new("ERR_STORAGE_CREDENTIALS", why)
}

/// Where the token of a container is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    None,
    Text(String),
    /// A file whose text changes while the program runs.
    File(String),
}

/// Who gives the keys.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    Fixed(Credentials),
    Container { url: Url, token: Token },
    Machine(Url),
}

/// The keys of a bucket, which are asked for when they are needed and kept until they end.
#[derive(Debug)]
pub struct Keys {
    source: Source,
    client: Client,
    kept: RefCell<Option<(Credentials, i64)>>,
    /// One request asks for them, and the others wait for it.
    gate: Gate,
}

impl Source {
    fn of(given: Option<Credentials>, read: impl Fn(&str) -> Option<String>) -> Result<Self, StorageError> {
        let value = |name: &str| read(name).filter(|value| !value.is_empty());
        if let Some(credentials) = given {
            return Ok(Self::Fixed(credentials));
        }
        if let (Some(access_key), Some(secret_key)) = (value("AWS_ACCESS_KEY_ID"), value("AWS_SECRET_ACCESS_KEY")) {
            return Ok(Self::Fixed(Credentials { access_key, secret_key, session_token: value("AWS_SESSION_TOKEN") }));
        }
        let token = value("AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE")
            .map(Token::File)
            .or_else(|| value("AWS_CONTAINER_AUTHORIZATION_TOKEN").map(Token::Text))
            .unwrap_or(Token::None);
        if let Some(path) = value("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI") {
            return Ok(Self::Container { url: url_of(&format!("{CONTAINER}{path}"))?, token });
        }
        if let Some(text) = value("AWS_CONTAINER_CREDENTIALS_FULL_URI") {
            let url = url_of(&text)?;
            if !may_have_token(&url) {
                return Err(missing("AWS_CONTAINER_CREDENTIALS_FULL_URI is not https nor an address of a container"));
            }
            return Ok(Self::Container { url, token });
        }
        if value("AWS_EC2_METADATA_DISABLED").is_some_and(|value| value.eq_ignore_ascii_case("true")) {
            return Err(missing("there are no keys in the options nor in the environment"));
        }
        let machine = value("AWS_EC2_METADATA_SERVICE_ENDPOINT").unwrap_or_else(|| MACHINE.to_owned());
        Ok(Self::Machine(url_of(machine.trim_end_matches('/'))?))
    }
}

fn url_of(text: &str) -> Result<Url, StorageError> {
    Url::parse(text).ok_or_else(|| missing(format!("`{text}` is not the address of some keys")))
}

/// Whether the token of a container may go to `url`: with TLS, or to an address that no other machine reads.
fn may_have_token(url: &Url) -> bool {
    let host = url.host.trim_start_matches('[').trim_end_matches(']');
    let is_near = |ip: IpAddr| ip.is_loopback() || CONTAINERS.iter().any(|known| known.parse() == Ok(ip));
    url.is_tls || host.parse().is_ok_and(is_near)
}

impl Keys {
    /// The keys that the program gave or, without them, those that `read` finds in the environment. `client` reaches the
    /// addresses that are only of this machine.
    ///
    /// # Errors
    ///
    /// `ERR_STORAGE_CREDENTIALS` when nobody can give them.
    pub fn new(
        given: Option<Credentials>,
        client: Client,
        read: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, StorageError> {
        Ok(Self { source: Source::of(given, read)?, client, kept: RefCell::default(), gate: Gate::default() })
    }

    fn fresh(&self, now: i64) -> Option<Credentials> {
        self.kept
            .borrow()
            .as_ref()
            .filter(|(_, end)| now < end - BEFORE_END)
            .map(|(credentials, _)| credentials.clone())
    }

    /// The keys that are good at `now`.
    ///
    /// # Errors
    ///
    /// `ERR_STORAGE_CREDENTIALS`.
    pub async fn get(&self, now: i64) -> Result<Credentials, StorageError> {
        if let Source::Fixed(credentials) = &self.source {
            return Ok(credentials.clone());
        }
        let _pass = self.gate.enter().await;
        if let Some(credentials) = self.fresh(now) {
            return Ok(credentials);
        }
        let asked = match &self.source {
            Source::Container { url, token } => self.of_container(url, token).await,
            Source::Machine(url) => self.of_machine(url).await,
            Source::Fixed(credentials) => Ok((credentials.clone(), i64::MAX)),
        };
        // The keys that are about to end are still good if nobody gives other ones.
        let kept = self.kept.borrow().clone().filter(|(_, end)| now < *end);
        let (credentials, end) = asked.or_else(|error| kept.ok_or(error))?;
        self.kept.replace(Some((credentials.clone(), end)));
        Ok(credentials)
    }

    async fn of_container(&self, url: &Url, token: &Token) -> Result<(Credentials, i64), StorageError> {
        let token = match token {
            Token::None => None,
            Token::Text(token) => Some(token.clone()),
            // The file is in the memory of the machine.
            Token::File(path) => {
                let text = std::fs::read_to_string(path).map_err(|error| missing(format!("{path}: {error}")))?;
                Some(text.trim().to_owned())
            }
        };
        let headers = token.map(|token| ("authorization".to_owned(), token)).into_iter().collect();
        read_keys(&self.ask("GET", url, &url.path, headers).await?)
    }

    /// The keys of the role of the machine, with the second version of its metadata.
    async fn of_machine(&self, url: &Url) -> Result<(Credentials, i64), StorageError> {
        let time = ("x-aws-ec2-metadata-token-ttl-seconds".to_owned(), TOKEN_TIME.to_owned());
        let token = self.ask("PUT", url, "/latest/api/token", vec![time]).await?;
        let headers = vec![("x-aws-ec2-metadata-token".to_owned(), token)];
        let roles = self.ask("GET", url, ROLES, headers.clone()).await?;
        let role = roles.lines().next().unwrap_or_default().trim();
        read_keys(&self.ask("GET", url, &format!("{ROLES}{role}"), headers).await?)
    }

    async fn ask(
        &self,
        method: &str,
        url: &Url,
        path: &str,
        headers: Vec<(String, String)>,
    ) -> Result<String, StorageError> {
        let request = Request {
            method: method.to_owned(),
            is_tls: url.is_tls,
            host: url.host.clone(),
            port: url.port,
            path: path.to_owned(),
            headers,
            body: Content::Whole(Arc::default()),
            redirected_from: None,
        };
        let lost = |error: rt_std_net::NetError| missing(format!("nobody gives the keys: {}", error.message));
        let (head, mut body) = self.client.send(&request, Some(TIMEOUT)).await.map_err(lost)?;
        let body = read_all(&mut body, MOST).await.map_err(lost)?;
        if head.status != 200 {
            return Err(missing(format!("who gives the keys answered {}", head.status)));
        }
        String::from_utf8(body).map_err(|_| missing("the keys are no text"))
    }
}

/// Reads the keys of an answer, and when they end.
fn read_keys(text: &str) -> Result<(Credentials, i64), StorageError> {
    let wrong = || missing("the answer has no keys");
    let value = parse(text.as_bytes()).map_err(|_| wrong())?;
    let field = |name: &str| value.get(name).and_then(|value| value.as_str()).map(str::to_owned);
    let credentials = Credentials {
        access_key: field("AccessKeyId").ok_or_else(wrong)?,
        secret_key: field("SecretAccessKey").ok_or_else(wrong)?,
        session_token: field("Token"),
    };
    Ok((credentials, field("Expiration").and_then(|end| iso_date(&end)).unwrap_or(i64::MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(variables: &[(&str, &str)]) -> Result<Source, StorageError> {
        let read =
            |name: &str| variables.iter().find(|(known, _)| *known == name).map(|(_, value)| (*value).to_owned());
        Source::of(None, read)
    }

    #[test]
    fn the_first_of_the_environment_gives_the_keys() {
        let fixed = source(&[
            ("AWS_ACCESS_KEY_ID", "a"),
            ("AWS_SECRET_ACCESS_KEY", "b"),
            ("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", "/c"),
        ]);
        assert!(matches!(fixed, Ok(Source::Fixed(keys)) if keys.session_token.is_none()));
        let container = source(&[("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", "/c"), ("AWS_ACCESS_KEY_ID", "a")]);
        assert!(
            matches!(container, Ok(Source::Container { url, .. }) if (&*url.host, &*url.path) == ("169.254.170.2", "/c"))
        );
        assert!(matches!(source(&[]), Ok(Source::Machine(url)) if url.host == "169.254.169.254"));
        assert_eq!(source(&[("AWS_EC2_METADATA_DISABLED", "TRUE")]).unwrap_err().code, "ERR_STORAGE_CREDENTIALS");
    }

    #[test]
    fn a_token_goes_only_to_a_near_address_or_with_tls() {
        let is_right = |url: &str| source(&[("AWS_CONTAINER_CREDENTIALS_FULL_URI", url)]).is_ok();
        for url in ["https://a.example/k", "http://127.0.0.1:90/k", "http://[::1]/k", "http://169.254.170.23/v1"] {
            assert!(is_right(url), "{url}");
        }
        for url in ["http://a.example/k", "http://10.0.0.1/k", "ftp://127.0.0.1/", "nothing"] {
            assert!(!is_right(url), "{url}");
        }
    }

    #[test]
    fn keys_have_their_end() {
        let text = r#"{"AccessKeyId":"a","SecretAccessKey":"b","Token":"c","Expiration":"1970-01-01T00:01:00Z"}"#;
        let (keys, end) = read_keys(text).expect("some keys");
        assert_eq!((keys.session_token.as_deref(), end), (Some("c"), 60));
        for text in ["", "{}", r#"{"AccessKeyId":"a"}"#] {
            assert!(read_keys(text).is_err(), "{text}");
        }
    }
}
