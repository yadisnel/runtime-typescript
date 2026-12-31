//! The operations of `tls`.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Buffer};
use rt_tls::{Connection, ServerConfig, Version};
use rt_x509::Certificate;
use rt_x509::ext::GeneralName;

use crate::calls::{Given, OPEN};
use crate::error::NetError;
use crate::socket::{Secured, Stream};
use crate::streams::{self, limited, opened};
use crate::tls::options::{Client, ClientOptions, ServerOptions, Staples};
use crate::tls::shared::Server;

fn texts(given: &mut Arguments) -> Vec<String> {
    (0..given.number()).map(|_| given.text()).collect()
}

/// The options of a client: `ca`, `cert`, `key`, `crl`, whether TLS 1.2 is refused, whether any certificate is accepted,
/// what to do with the OCSP response (0 for `stapled`, 1 for `required` and 2 for `off`) and the protocols, after how many
/// there are. This is what `withOptions` of `std/net/tls.ts` writes.
#[must_use]
pub fn client_options(given: &mut Arguments) -> ClientOptions {
    ClientOptions {
        ca: given.text(),
        cert: given.text(),
        key: given.text(),
        crl: given.text(),
        only_13: given.flag(),
        is_insecure: given.flag(),
        ocsp: match given.number() {
            0 => Staples::Stapled,
            1 => Staples::Required,
            _ => Staples::Off,
        },
        alpn: texts(given),
    }
}

/// The names of a certificate as Node writes them.
fn names(certificate: &Certificate) -> Vec<String> {
    let shown = |name: &GeneralName| match name {
        GeneralName::Dns(name) => Some(format!("DNS:{name}")),
        GeneralName::Email(name) => Some(format!("email:{name}")),
        GeneralName::Uri(name) => Some(format!("URI:{name}")),
        GeneralName::Ip(bytes) => {
            let v4 = <[u8; 4]>::try_from(bytes.as_slice()).map(|b| std::net::IpAddr::from(b).to_string());
            let v6 = || <[u8; 16]>::try_from(bytes.as_slice()).map(|b| std::net::IpAddr::from(b).to_string());
            v4.or_else(|_| v6()).ok().map(|address| format!("IP Address:{address}"))
        }
        _ => None,
    };
    certificate.subject_alt_names.iter().filter_map(shown).collect()
}

/// Adds what the two sides agreed: whether the version is TLS 1.3, whether there is a protocol, whether there is a
/// certificate and the seconds since 1970 between which it is valid; the protocol, and the subject, the issuer and the names
/// of the certificate; and its DER.
fn add_agreed(mut answer: Answer, state: &Connection) -> Answer {
    let certificate = state.peer_certificates().first();
    let protocol = state.alpn_protocol();
    let is_13 = state.version() == Some(Version::Tls13);
    answer.numbers.extend([is_13, protocol.is_some(), certificate.is_some()].map(i64::from));
    answer.texts.push(protocol.map(|name| String::from_utf8_lossy(name).into_owned()).unwrap_or_default());
    if let Some(certificate) = certificate {
        answer.numbers.extend([certificate.not_before, certificate.not_after]);
        answer.texts.extend([certificate.subject.to_rfc4514(), certificate.issuer.to_rfc4514()]);
        answer.texts.extend(names(certificate));
        answer.numbers.push(i64::try_from(certificate.der().len()).unwrap_or_default());
        answer.bytes.push(Buffer::Outside(certificate.der().to_vec()));
    }
    answer
}

/// Keeps a connection whose handshake is `handshake`, and closes the one under it when that fails or takes too long.
async fn keep(
    under: Stream,
    wait: Option<Duration>,
    handshake: impl Future<Output = std::io::Result<Secured>>,
) -> Given {
    let handshake = async { handshake.await.map_err(NetError::of("tls", "")) };
    let ended = limited(wait, handshake).await.unwrap_or_else(|| Err(NetError::late("tls", "")));
    let secured = match ended {
        Ok(secured) => Rc::new(secured),
        Err(error) => {
            // The error of the handshake says more.
            let _ = under.close().await;
            return Err(error);
        }
    };
    let (here, there) = under.places().map_err(NetError::of("tls", ""))?;
    let id = OPEN.with_borrow_mut(|open| open.streams.add(Stream::Secured(Rc::clone(&secured))));
    Ok(secured.agreed(|state| add_agreed(opened(id, &[here, there]), state)))
}

pub(crate) async fn connect(mut given: Arguments) -> Given {
    let to = streams::Target::of(&mut given)?;
    let (name, options) = (given.text(), client_options(&mut given));
    let client = Client::of(options)?;
    let start = std::time::Instant::now();
    let wait = to.wait;
    let under = to.connect().await?;
    let left = wait.map(|wait| wait.saturating_sub(start.elapsed()));
    keep(under.clone(), left, Secured::connect(under, client, &name)).await
}

/// Takes from the program the connection that TLS goes over.
fn taken(id: i64) -> Result<Stream, NetError> {
    OPEN.with_borrow_mut(|open| open.streams.take(id)).ok_or_else(|| NetError::closed("tls"))
}

pub(crate) async fn upgrade(mut given: Arguments) -> Given {
    let under = taken(given.number())?;
    let (wait, name) = (streams::time(&mut given), given.text());
    let client = match Client::of(client_options(&mut given)) {
        Ok(client) => client,
        Err(error) => {
            // The options are what is wrong.
            let _ = under.close().await;
            return Err(error);
        }
    };
    keep(under.clone(), wait, Secured::connect(under, client, &name)).await
}

pub(crate) async fn accept(mut given: Arguments) -> Given {
    let under = taken(given.number())?;
    let server = OPEN.with_borrow(|open| open.servers.get(given.number()).cloned());
    let server = server.ok_or_else(|| NetError::closed("tls"))?;
    keep(under.clone(), streams::time(&mut given), Secured::accept(under, &server)).await
}

pub(crate) fn new_server(given: &mut Arguments) -> Given {
    let options = ServerOptions {
        cert: given.text(),
        key: given.text(),
        client_ca: given.text(),
        client_crl: given.text(),
        only_13: given.flag(),
        needs_client: given.flag(),
        ocsp: given.data(),
        alpn: texts(given),
    };
    let server = Server::of(options)?;
    Ok(Answer::of_numbers(vec![OPEN.with_borrow_mut(|open| open.servers.add(server))]))
}

/// What gives the configuration of the server with the number `id`, as the program has left it when somebody asks.
#[must_use]
pub fn server_config(id: i64) -> Option<impl Fn() -> Arc<ServerConfig> + 'static> {
    let server = OPEN.with_borrow(|open| open.servers.get(id).cloned())?;
    Some(move || server.config())
}

pub(crate) fn reload(given: &mut Arguments) -> Given {
    let server = OPEN.with_borrow(|open| open.servers.get(given.number()).cloned());
    let server = server.ok_or_else(|| NetError::closed("tls"))?;
    server.reload(given.text(), given.text(), given.data())?;
    Ok(Answer::default())
}
