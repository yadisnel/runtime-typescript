//! The keys that a container and a machine of AWS give.

use std::future::Future as _;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_std_http::client::policy::Policy;
use rt_std_http::client::{Client, Options};
use rt_std_storage::error::StorageError;
use rt_std_storage::keys::Keys;
use rt_std_storage::sigv4::Credentials;

use crate::server::{Request, Server};

fn keys(variables: &[(&str, &str)]) -> Keys {
    let policy = Policy { allow_private: true, ..Policy::default() };
    let client = Client::new(Options { policy, ..Options::default() });
    let read = |name: &str| variables.iter().find(|(known, _)| *known == name).map(|(_, value)| (*value).to_owned());
    Keys::new(None, client, read).expect("who gives the keys")
}

fn get(keys: &Keys, now: i64) -> Result<Credentials, StorageError> {
    match pin!(keys.get(now)).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(credentials) => credentials,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

fn document(name: &str, end: &str) -> Vec<u8> {
    format!(r#"{{"AccessKeyId":"{name}","SecretAccessKey":"s","Token":"t","Expiration":"{end}"}}"#).into_bytes()
}

#[test]
fn a_container_gives_keys_until_they_end() {
    let mut names = ["first", "second"].into_iter();
    let server = Server::start(move |request: &Request| {
        assert_eq!((&*request.path, &*request.headers["authorization"]), ("/keys", "pass"));
        names.next().map_or((500, Vec::new(), Vec::new()), |name| {
            (
                200,
                Vec::new(),
                document(name, if name == "first" { "1970-01-01T01:00:00Z" } else { "1970-01-01T02:00:00Z" }),
            )
        })
    });
    let keys = keys(&[
        ("AWS_CONTAINER_CREDENTIALS_FULL_URI", &format!("{}/keys", server.url())),
        ("AWS_CONTAINER_AUTHORIZATION_TOKEN", "pass"),
    ]);
    let name = |now| get(&keys, now).map(|credentials| credentials.access_key);
    assert_eq!(name(0).as_deref(), Ok("first"));
    assert_eq!(name(3299).as_deref(), Ok("first"));
    assert_eq!(server.take().len(), 1);
    // Five minutes before their end there are other ones.
    assert_eq!(name(3301).as_deref(), Ok("second"));
    // The ones that are about to end are good until they do.
    assert_eq!(name(7000).as_deref(), Ok("second"));
    assert_eq!(name(7200).unwrap_err().code, "ERR_STORAGE_CREDENTIALS");
}

#[test]
fn a_machine_gives_the_keys_of_its_role() {
    let server = Server::start(|request: &Request| match (&*request.method, &*request.path) {
        ("PUT", "/latest/api/token") => (200, Vec::new(), b"pass".to_vec()),
        _ if request.headers.get("x-aws-ec2-metadata-token").is_none_or(|token| token != "pass") => {
            (401, Vec::new(), Vec::new())
        }
        (_, path) if path.ends_with("/security-credentials/") => (200, Vec::new(), b"web\n".to_vec()),
        (_, path) if path.ends_with("/web") => (200, Vec::new(), document("role", "2100-01-01T00:00:00Z")),
        _ => (404, Vec::new(), Vec::new()),
    });
    let keys = keys(&[("AWS_EC2_METADATA_SERVICE_ENDPOINT", &server.url())]);
    let credentials = get(&keys, 0).expect("some keys");
    assert_eq!((&*credentials.access_key, credentials.session_token.as_deref()), ("role", Some("t")));
}
