//! The requests that a rewrite of `rt.toml` sends to another server: what that server gets of the request, and what the
//! client gets of its answer. Both bodies go on as they come. A redirect of that server goes to the client.

use std::cell::OnceCell;
use std::future::poll_fn;
use std::pin::pin;
use std::rc::Rc;
use std::task::Poll;

use rt_abi::console_entry::complain;
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_std_net::NetError;

use crate::client::policy::{Block, Policy};
use crate::client::proxy::Proxies;
use crate::client::{self, Body, Client, Content, Head, Options};
use crate::message::{NOT_IMPLEMENTED, is_for_programs};
use crate::routing::Target;
use crate::sending::Sending;
use crate::upload::{BAD_REQUEST, Upload};

const CONTENT_TOO_LARGE: u16 = 413;
const BAD_GATEWAY: u16 = 502;
const GATEWAY_TIMEOUT: u16 = 504;
/// The code of the error of a server that takes too long to connect.
const LATE: &str = "ETIMEDOUT";
const CONTENT_LENGTH: &str = "content-length";
/// The fields of one connection, which end at this side of it (RFC 9110, section 7.6.1), with those that `Connection`
/// names.
const OF_THE_CONNECTION: [&str; 9] = [
    CONNECTION,
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];
const CONNECTION: &str = "connection";
/// The fields that this server writes in the place of the client, besides those that begin as [`FORWARDED`].
const OF_THIS_SERVER: [&str; 3] = ["expect", "forwarded", "host"];
const FORWARDED: &str = "x-forwarded-";

thread_local! {
    /// The client of this core.
    static CLIENT: OnceCell<Client> = const { OnceCell::new() };
}

/// Who asked, for the server that answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    /// The address of the client.
    pub address: String,
    /// The scheme of the URL that it asked for.
    pub scheme: String,
    /// The host of that URL.
    pub host: String,
}

/// The body of a request that comes in parts, and the most bytes that it may have.
pub type Arriving = (Rc<Upload>, usize);

/// The client of this core, which goes to no address of `denied`. A private address is right: the project wrote it.
fn own_client(denied: &[Block]) -> Client {
    let new = || {
        let proxies = Proxies::from_environment(|name| std::env::var(name).ok()).unwrap_or_else(|error| {
            complain(&format!("warning: the rewrites to other servers use no proxy: {error}"));
            Proxies::default()
        });
        let policy = Policy { allow_private: true, deny: denied.to_vec(), ..Policy::default() };
        Client::new(Options { proxies, policy, ..Options::default() })
    };
    CLIENT.with(|client| client.get_or_init(new).clone())
}

/// `headers` without the fields of their connection.
fn passed(headers: Vec<(String, String)>) -> Vec<(String, String)> {
    let named: Vec<String> = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(CONNECTION))
        .flat_map(|(_, value)| value.split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .collect();
    let stays = |name: &str| {
        let name = name.to_ascii_lowercase();
        OF_THE_CONNECTION.contains(&&*name) || named.contains(&name)
    };
    headers.into_iter().filter(|(name, _)| !stays(name)).collect()
}

/// The fields of the request of `asker` for the other server. The length of a body that is here comes from its bytes.
fn asked_with(headers: Vec<(String, String)>, asker: &Asker, is_arriving: bool) -> Vec<(String, String)> {
    let goes = |name: &str| {
        let name = name.to_ascii_lowercase();
        let is_own = OF_THIS_SERVER.contains(&&*name) || name.starts_with(FORWARDED);
        !is_own && (is_arriving || name != CONTENT_LENGTH)
    };
    let Asker { address, scheme, host } = asker;
    let own = [("for", address), ("proto", scheme), ("host", host)];
    let own = own.map(|(name, value)| (format!("{FORWARDED}{name}"), value.clone()));
    passed(headers).into_iter().filter(|(name, _)| goes(name)).chain(own).collect()
}

/// Gives the body `from` to the request that takes `to`, as it comes.
async fn give((from, most): &Arriving, to: &client::upload::Upload) -> Result<(), u16> {
    loop {
        let part = from.part(*most).await?;
        if part.is_empty() {
            return to.finish().await.map_err(|_| BAD_REQUEST);
        }
        if !to.send(part).await.map_err(|_| BAD_REQUEST)? {
            // The answer says why the server takes no more.
            return Ok(());
        }
    }
}

/// The status of the answer to a request that `target` did not answer.
fn failed(target: &Target, error: &NetError) -> u16 {
    complain(&format!("error: the server {} of a rewrite did not answer: {error}", target.host));
    if error.code == LATE { GATEWAY_TIMEOUT } else { BAD_GATEWAY }
}

/// Whether `headers` say that the body has more bytes than `most`.
fn is_too_long(headers: &[(String, String)], most: usize) -> bool {
    let mut lengths = headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case(CONTENT_LENGTH));
    lengths.any(|(_, length)| length.parse().map_or(true, |length: usize| length > most))
}

/// `request` as `target` gets it, with the body `to` when it is on its way.
fn asked(target: &Target, request: Request, to: Option<&Rc<client::upload::Upload>>, asker: &Asker) -> client::Request {
    let Target { is_tls, host, port, path } = target.clone();
    client::Request {
        method: request.method,
        is_tls,
        host,
        port,
        path,
        headers: asked_with(request.headers, asker, to.is_some()),
        body: to.map_or(Content::Whole(request.body.into()), |to| Content::Parts(Rc::clone(to))),
        redirected_from: None,
    }
}

/// Sends `request` to `target` and gives the head of the answer, with what reads its body. The client goes to no address
/// of `denied`, and the time of the request ends with `late`.
///
/// # Errors
///
/// The status of the answer that the client gets instead: 502 when the other server fails, 504 when it is late, and the
/// one of a body that is too long or does not come.
pub async fn send(
    (target, denied): (&Target, &[Block]),
    request: Request,
    arriving: Option<Arriving>,
    asker: &Asker,
    late: impl Future<Output = ()>,
) -> Result<(Response, Body), u16> {
    if !is_for_programs(&request.method) {
        return Err(NOT_IMPLEMENTED);
    }
    if arriving.as_ref().is_some_and(|(_, most)| is_too_long(&request.headers, *most)) {
        return Err(CONTENT_TOO_LARGE);
    }
    let arriving = arriving.map(|from| (from, Rc::new(client::upload::Upload::default())));
    let request = asked(target, request, arriving.as_ref().map(|(_, to)| to), asker);
    let client = own_client(denied);
    let mut sending = pin!(client.send(&request, None));
    let mut giving = pin!(async {
        match &arriving {
            Some((from, to)) => give(from, to).await,
            None => Ok(()),
        }
    });
    let (mut late, mut is_given) = (pin!(late), false);
    let answered = poll_fn(|context| {
        if !is_given && let Poll::Ready(given) = giving.as_mut().poll(context) {
            is_given = true;
            if let Err(status) = given {
                return Poll::Ready(Err(status));
            }
        }
        if let Poll::Ready(answered) = sending.as_mut().poll(context) {
            return Poll::Ready(answered.map_err(|error| failed(target, &error)));
        }
        late.as_mut().poll(context).map(|()| Err(GATEWAY_TIMEOUT))
    });
    let (Head { status, headers, .. }, body) = answered.await?;
    if !(200..600).contains(&status) {
        complain(&format!("error: the server {} of a rewrite answered with the status {status}", target.host));
        return Err(BAD_GATEWAY);
    }
    Ok((Response { status, headers: passed(headers), body: Vec::new() }, body))
}

/// Gives `body` to the client that takes `sending`, as it comes and until the client leaves.
pub async fn pass(mut body: Body, sending: &Sending) {
    let is_whole = loop {
        match sending.while_taken(body.next()).await {
            None => break false,
            Some(Ok(part)) if part.is_empty() => break true,
            Some(Ok(part)) => {
                if !sending.push(part).await {
                    break false;
                }
            }
            Some(Err(error)) => {
                complain(&format!("error: the answer of the server of a rewrite is not whole: {error}"));
                break false;
            }
        }
    };
    sending.finish(is_whole);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect()
    }

    fn asker() -> Asker {
        Asker { address: "192.0.2.1".to_owned(), scheme: "https".to_owned(), host: "a.test".to_owned() }
    }

    #[test]
    fn the_fields_of_a_connection_end_at_it() {
        let given = fields(&[
            ("Connection", "close, X-One"),
            ("connection", "x-two"),
            ("X-One", "1"),
            ("x-two", "2"),
            ("Keep-Alive", "timeout=5"),
            ("Proxy-Authenticate", "Basic"),
            ("Proxy-Authorization", "Basic YTpi"),
            ("Proxy-Connection", "close"),
            ("TE", "trailers"),
            ("Trailer", "x-sum"),
            ("Transfer-Encoding", "chunked"),
            ("Upgrade", "websocket"),
            ("Set-Cookie", "a=1"),
            ("Set-Cookie", "b=2"),
        ]);
        assert_eq!(passed(given), fields(&[("Set-Cookie", "a=1"), ("Set-Cookie", "b=2")]));
    }

    #[test]
    fn the_other_server_knows_who_asked_from_this_one() {
        let given = fields(&[
            ("Host", "a.test"),
            ("Expect", "100-continue"),
            ("Forwarded", "for=10.0.0.1"),
            ("X-Forwarded-For", "10.0.0.1"),
            ("x-forwarded-port", "1"),
            ("Connection", "x-forwarded-for"),
            ("Content-Length", "3"),
            ("Accept", "*/*"),
        ]);
        let own = [("x-forwarded-for", "192.0.2.1"), ("x-forwarded-proto", "https"), ("x-forwarded-host", "a.test")];
        let whole = [&[("Accept", "*/*")][..], &own].concat();
        assert_eq!(asked_with(given.clone(), &asker(), false), fields(&whole));
        let in_parts = [&[("Content-Length", "3"), ("Accept", "*/*")][..], &own].concat();
        assert_eq!(asked_with(given, &asker(), true), fields(&in_parts));
    }
}
