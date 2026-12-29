//! What `tls_client.rs` and `tls_server.rs` share: the two sides of a connection with fixed keys, the flights of a whole
//! handshake, and the changes that an input makes to them.

use std::sync::{Arc, OnceLock};

use rt_tls::keyschedule::Secret;
use rt_tls::{CertifiedKey, ClientAuth, ClientConfig, Connection, ServerConfig, Trust, Version};
use rt_x509::ext::GeneralName;
use rt_x509::generate::{CertificateParams, issue, self_signed};
use rt_x509::{Name, PrivateKey, oid};

const NOW_MS: i64 = 1_800_000_000_000;
const HOST: &str = "fuzz.test";

/// The two sides of a version of TLS, and what each one writes in a handshake.
pub struct Talk {
    client: Arc<ClientConfig>,
    server: Arc<ServerConfig>,
    pub of_client: Vec<Vec<u8>>,
    pub of_server: Vec<Vec<u8>>,
}

fn params(serial: u8, name: &str) -> CertificateParams {
    let now = NOW_MS / 1000;
    CertificateParams::node([serial; 16], Name::build(&[(oid::COMMON_NAME, name)]), now - 60, now + 86_400)
}

impl Talk {
    /// The connection of the client before anything comes.
    pub fn client(&self) -> Connection {
        Connection::client(Arc::clone(&self.client), Some(HOST), NOW_MS, &[5; 48], None).expect("a client")
    }

    /// The one of the server.
    pub fn server(&self) -> Connection {
        Connection::server(Arc::clone(&self.server), NOW_MS, &[6; 48])
    }

    fn new(version: Version) -> Self {
        let own_key = PrivateKey::ed25519(&[1; 32]);
        let own = CertificateParams { ca: Some(None), ext_key_usage: Vec::new(), ..params(1, "authority") };
        let authority = self_signed(&own, &own_key).expect("an authority");
        let identity = |serial: u8, name: &str| {
            let key = PrivateKey::ed25519(&[serial; 32]);
            let names = vec![GeneralName::Dns(name.to_owned())];
            let params = CertificateParams { alt_names: names, ..params(serial, name) };
            let certificate = issue(&params, &key.public_key(), &authority, &own_key).expect("a certificate");
            CertifiedKey::new(vec![certificate], key)
        };
        let trust = || Trust::anchors(vec![authority.clone()]);
        let server = ServerConfig {
            client_auth: ClientAuth::Optional,
            trust: trust(),
            ticket_key: Some(Secret(vec![4; 32])),
            min_version: version,
            ..ServerConfig::new(identity(2, HOST))
        };
        let client = ClientConfig {
            identity: Some(identity(3, "client")),
            min_version: version,
            max_version: version,
            ..ClientConfig::new(trust())
        };
        let mut talk =
            Self { client: Arc::new(client), server: Arc::new(server), of_client: Vec::new(), of_server: Vec::new() };
        let (mut client, mut server) = (talk.client(), talk.server());
        loop {
            let (to_server, to_client) = (client.take_output(), server.take_output());
            if to_server.is_empty() && to_client.is_empty() {
                assert!(!client.is_handshaking() && !server.is_handshaking());
                return talk;
            }
            server.feed(&to_server).expect("what the client says");
            client.feed(&to_client).expect("what the server says");
            talk.of_client.push(to_server);
            talk.of_server.push(to_client);
        }
    }

    /// The talk of the version that a byte chooses.
    pub fn of(first: u8) -> &'static Self {
        static TALKS: [OnceLock<Talk>; 2] = [const { OnceLock::new() }; 2];
        let is_old = usize::from(first % 2);
        TALKS[is_old].get_or_init(|| Self::new([Version::Tls13, Version::Tls12][is_old]))
    }
}

/// The flights with the changes of an input: each four bytes are what to do, where (two bytes) and with which byte.
/// What no change touches goes as it was.
pub fn changed(flights: &[Vec<u8>], changes: &[u8]) -> Vec<u8> {
    let mut all = flights.concat();
    for change in changes.chunks_exact(4) {
        let at = usize::from(u16::from_be_bytes([change[1], change[2]]));
        if all.is_empty() {
            break;
        }
        let at = at % all.len();
        match change[0] % 5 {
            0 => all[at] ^= change[3] | 1,
            1 => all[at] = change[3],
            2 => all.insert(at, change[3]),
            3 => drop(all.remove(at)),
            _ => all.truncate(at),
        }
    }
    all
}

/// Feeds a side in pieces, and gives its output until its first error, whether it failed, and what it read.
pub fn feed(mut side: Connection, data: &[u8], size: usize) -> (bool, Vec<u8>, Vec<u8>) {
    let is_failed = data.chunks(size).any(|piece| side.feed(piece).is_err());
    assert!(!is_failed || side.is_failed());
    (is_failed, side.take_output(), side.read())
}
