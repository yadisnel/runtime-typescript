//! `/etc/resolv.conf` and `/etc/hosts`.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6};
use std::time::Duration;

use crate::dns::name::Name;

/// The port of the DNS.
pub const PORT: u16 = 53;
/// The limits of the system's resolver, resolv.conf(5).
const MOST_SERVERS: usize = 3;
const MOST_NDOTS: usize = 15;
const MOST_SECONDS: u64 = 30;
const MOST_ATTEMPTS: u32 = 5;

/// How to ask, from `/etc/resolv.conf`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The servers, in order.
    pub servers: Vec<SocketAddr>,
    /// The domains to try after a short name.
    pub search: Vec<Name>,
    /// A name with this many dots is tried first as it is.
    pub ndots: usize,
    /// How long to wait for each server.
    pub timeout: Duration,
    /// How many times to go through the servers.
    pub attempts: u32,
    /// Whether each query starts with the next server.
    pub rotate: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            servers: vec![(Ipv4Addr::LOCALHOST, PORT).into()],
            search: Vec::new(),
            ndots: 1,
            timeout: Duration::from_secs(5),
            attempts: 2,
            rotate: false,
        }
    }
}

impl Config {
    /// The configuration in the text of `/etc/resolv.conf`. `scope` gives the number of a network interface, for an
    /// address as `fe80::1%eth0`. A line that is not understood counts as nothing.
    #[must_use]
    pub fn parse(text: &str, scope: impl Fn(&str) -> Option<u32>) -> Config {
        let mut config = Config { servers: Vec::new(), ..Config::default() };
        for line in text.lines().filter(|line| !line.starts_with(['#', ';'])) {
            let mut words = line.split_ascii_whitespace();
            match words.next() {
                Some("nameserver") if config.servers.len() < MOST_SERVERS => {
                    config.servers.extend(words.next().and_then(|word| server(word, &scope)));
                }
                // The last line of the two is the one that counts.
                Some("domain") => config.search = words.next().and_then(Name::parse).into_iter().collect(),
                Some("search") => config.search = words.filter_map(Name::parse).collect(),
                Some("options") => words.for_each(|word| config.option(word)),
                _ => {}
            }
        }
        if config.servers.is_empty() {
            config.servers = Config::default().servers;
        }
        config
    }

    fn option(&mut self, word: &str) {
        let (name, value) = word.split_once(':').unwrap_or((word, ""));
        let number = value.parse::<u64>().ok();
        match (name, number) {
            ("rotate", _) => self.rotate = true,
            ("ndots", Some(n)) => self.ndots = usize::try_from(n).map_or(MOST_NDOTS, |n| n.min(MOST_NDOTS)),
            ("timeout", Some(n)) => self.timeout = Duration::from_secs(n.clamp(1, MOST_SECONDS)),
            ("attempts", Some(n)) => {
                self.attempts = u32::try_from(n).map_or(MOST_ATTEMPTS, |n| n.clamp(1, MOST_ATTEMPTS));
            }
            _ => {}
        }
    }
}

fn server(word: &str, scope: impl Fn(&str) -> Option<u32>) -> Option<SocketAddr> {
    let Some((address, zone)) = word.split_once('%') else { return Some((word.parse::<IpAddr>().ok()?, PORT).into()) };
    let number = zone.parse().ok().or_else(|| scope(zone))?;
    Some(SocketAddrV6::new(address.parse::<Ipv6Addr>().ok()?, PORT, 0, number).into())
}

/// The names of `/etc/hosts`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hosts(HashMap<Name, Vec<IpAddr>>);

impl Hosts {
    /// The names in the text of `/etc/hosts`. A line that is not understood counts as nothing.
    #[must_use]
    pub fn parse(text: &str) -> Hosts {
        let mut names: HashMap<Name, Vec<IpAddr>> = HashMap::new();
        for line in text.lines() {
            let line = line.split_once('#').map_or(line, |(before, _)| before);
            let mut words = line.split_ascii_whitespace();
            let Some(Ok(address)) = words.next().map(str::parse) else { continue };
            for name in words.filter_map(Name::parse) {
                let addresses = names.entry(name).or_default();
                if !addresses.contains(&address) {
                    addresses.push(address);
                }
            }
        }
        Hosts(names)
    }

    /// The addresses of `name`, in the order of the file.
    #[must_use]
    pub fn addresses(&self, name: &Name) -> &[IpAddr] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }
}
