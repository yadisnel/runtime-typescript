//! A connection with TLS, for [`crate::client::Client`].

use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rt_tls::{ClientConfig, Connection, ENTROPY_LEN, Trust};
use rt_x509::Certificate;

use crate::toolchain::done;

const PATIENCE: Duration = Duration::from_secs(10);
/// The most bytes that one read of the socket gives.
const PIECE: usize = 1 << 16;

/// Writes a new certificate for `name` and its key in `folder`: `cert.pem` and `key.pem`.
///
/// # Panics
///
/// When `openssl` does not make them.
pub fn certify(folder: &Path, name: &str) -> Vec<Certificate> {
    let mut command = Command::new("openssl");
    command.args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-days", "30"]);
    command.args(["-subj", &format!("/CN={name}"), "-addext", &format!("subjectAltName=DNS:{name}")]);
    done(command.args(["-keyout", "key.pem", "-out", "cert.pem"]).current_dir(folder));
    let pem = fs::read_to_string(folder.join("cert.pem")).expect("the certificate");
    Certificate::from_pem_all(&pem).expect("a certificate")
}

/// The side of the client.
#[derive(Debug)]
pub struct Secured {
    stream: TcpStream,
    state: Connection,
    opened: Vec<u8>,
}

/// The bytes that make a handshake different from the others of the tests. They keep no secret.
fn entropy(now_ms: i64) -> [u8; ENTROPY_LEN] {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let seed = [now_ms.to_le_bytes(), COUNT.fetch_add(1, Ordering::Relaxed).to_le_bytes()].concat();
    std::array::from_fn(|at| seed[at % seed.len()])
}

impl Secured {
    /// Connects to `address`, as `machine:4000`, and asks for the certificate of `domain`, which one of `anchors` signs.
    /// Without anchors any certificate is good.
    ///
    /// # Errors
    ///
    /// Why the handshake does not end.
    ///
    /// # Panics
    ///
    /// When the clock is before 1970.
    pub fn connect(address: &str, domain: &str, anchors: &[Certificate]) -> io::Result<Self> {
        let stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        let trust = Trust { is_unchecked: anchors.is_empty(), ..Trust::anchors(anchors.to_vec()) };
        let config = Arc::new(ClientConfig { alpn: vec![b"http/1.1".to_vec()], ..ClientConfig::new(trust) });
        let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a time after 1970").as_millis();
        let now = i64::try_from(now).expect("a time of this age");
        let state = Connection::client(config, Some(domain), now, &entropy(now), None).map_err(io::Error::other)?;
        let mut client = Self { stream, state, opened: Vec::new() };
        while client.state.is_handshaking() {
            client.flush()?;
            if !client.feed()? {
                return Err(ErrorKind::UnexpectedEof.into());
            }
        }
        client.flush()?;
        Ok(client)
    }

    /// The certificate of the server.
    ///
    /// # Panics
    ///
    /// Never: a handshake that ended has one.
    #[must_use]
    pub fn certificate(&self) -> Certificate {
        self.state.peer_certificates().first().cloned().expect("the certificate of a server")
    }

    /// Takes what comes next; whether there was something.
    fn feed(&mut self) -> io::Result<bool> {
        let mut sealed = vec![0; PIECE];
        let length = self.stream.read(&mut sealed)?;
        self.state.feed(&sealed[..length]).map_err(io::Error::other)?;
        self.opened.extend(self.state.read());
        Ok(length > 0)
    }
}

impl Read for Secured {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.opened.is_empty() {
            if self.state.peer_closed() {
                return Ok(0);
            }
            if !self.feed()? {
                return Err(ErrorKind::UnexpectedEof.into());
            }
        }
        let length = buffer.len().min(self.opened.len());
        buffer[..length].copy_from_slice(&self.opened[..length]);
        self.opened.drain(..length);
        Ok(length)
    }
}

impl Write for Secured {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.state.write(data).map_err(io::Error::other)?;
        self.flush()?;
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.write_all(&self.state.take_output())
    }
}
