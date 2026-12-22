//! The servers of a cluster, and when to try the next one.

/// The port of a server when its address has none.
const PORT: u16 = 4222;
/// The first wait after every server failed, and the longest one, in milliseconds.
const FIRST_WAIT: u64 = 100;
const LONGEST_WAIT: u64 = 10_000;

/// The address of a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    /// The name or the address of the machine.
    pub host: String,
    /// The port.
    pub port: u16,
    /// Whether its URL asks for TLS.
    pub is_tls: bool,
}

impl Server {
    /// Reads `nats://host:port`, `tls://host`, `host:port` or `[::1]:port`. A URL with a user or a path is `None`: the
    /// options of the connection have the user.
    #[must_use]
    pub fn parse(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://").unwrap_or(("nats", url));
        let is_tls = match scheme {
            "nats" => false,
            "tls" => true,
            _ => return None,
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let (host, port) = if let Some(rest) = rest.strip_prefix('[') {
            let (host, port) = rest.split_once(']')?;
            (host, if port.is_empty() { None } else { Some(port.strip_prefix(':')?) })
        } else {
            rest.split_once(':').map_or((rest, None), |(host, port)| (host, Some(port)))
        };
        let is_host = !host.is_empty() && !host.contains(|c: char| c.is_whitespace() || "@/?#".contains(c));
        let port = port.map_or(Some(PORT), |port| port.parse().ok())?;
        is_host.then(|| Self { host: host.to_owned(), port, is_tls })
    }
}

#[derive(Debug)]
struct Known {
    server: Server,
    /// Whether another server told of it.
    is_told: bool,
}

/// The servers, in the order of the attempts.
#[derive(Debug)]
pub struct Servers {
    known: Vec<Known>,
    /// The place of the server of the last attempt.
    at: usize,
    /// The attempts that failed since the last connection.
    failures: usize,
}

impl Servers {
    /// The servers of the options. `noise` is a random number that chooses the first one, so the clients spread.
    ///
    /// The list is not empty, or there is nothing to try.
    #[must_use]
    pub fn new(servers: Vec<Server>, noise: u64) -> Self {
        let mut known: Vec<Known> = servers.into_iter().map(|server| Known { server, is_told: false }).collect();
        let first = below(known.len() as u64, noise);
        known.rotate_left(usize::try_from(first).unwrap_or(0));
        let at = known.len().saturating_sub(1);
        Self { known, at, failures: 0 }
    }

    /// The next server to try, and how many milliseconds to wait before. There is no wait until each one failed once.
    pub fn next_server(&mut self, noise: u64) -> Option<(&Server, u64)> {
        let count = self.known.len();
        self.at = (self.at + 1) % count.max(1);
        let round = u32::try_from(self.failures / count.max(1)).unwrap_or(u32::MAX);
        self.failures += 1;
        let wait = match round {
            0 => 0,
            _ => FIRST_WAIT.saturating_mul(1 << (round - 1).min(16)).min(LONGEST_WAIT),
        };
        // From half of the wait to the whole one.
        Some((&self.known.get(self.at)?.server, wait - below(wait / 2 + 1, noise)))
    }

    /// Notes that the last server took the connection.
    pub fn connected(&mut self) {
        self.failures = 0;
    }

    /// Takes the addresses that a server tells. Those that were told before and are not among them leave, but for the
    /// server of the connection.
    pub fn told(&mut self, addresses: &[String]) {
        let is_tls = self.known.get(self.at).is_some_and(|known| known.server.is_tls);
        let told: Vec<Server> = addresses
            .iter()
            .filter_map(|address| Server::parse(address))
            .map(|server| Server { is_tls, ..server })
            .collect();
        if told.is_empty() {
            return;
        }
        let (mut at, mut kept) = (0, Vec::new());
        for (place, known) in std::mem::take(&mut self.known).into_iter().enumerate() {
            let is_current = place == self.at;
            if is_current || !known.is_told || told.contains(&known.server) {
                if is_current {
                    at = kept.len();
                }
                kept.push(known);
            }
        }
        for server in told {
            let is_same = |known: &Known| known.server.host == server.host && known.server.port == server.port;
            if !kept.iter().any(is_same) {
                kept.push(Known { server, is_told: true });
            }
        }
        (self.known, self.at) = (kept, at);
    }
}

fn below(end: u64, noise: u64) -> u64 {
    noise % end.max(1)
}
