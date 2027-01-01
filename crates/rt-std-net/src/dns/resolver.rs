//! From a name to its records.

use std::cell::{Cell, RefCell};
use std::future::{Future, poll_fn};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::Poll;
use std::time::{Duration, Instant};

use crate::dns::Error;
use crate::dns::cache::{Cache, Entry};
use crate::dns::config::{Config, Hosts};
use crate::dns::message::{Data, Response, Status, Type, query, response};
use crate::dns::name::Name;

/// How many times an alias is followed with a new query.
const MOST_ALIASES: usize = 8;
const NANOS_OF_A_SECOND: u128 = 1_000_000_000;
/// How long a connection waits for the addresses of IPv6 when it has those of IPv4 (RFC 8305, section 3).
pub const RESOLUTION_DELAY: Duration = Duration::from_millis(50);

/// What moves the messages.
pub trait Transport {
    /// Sends `query` to `server` from a port chosen at random and returns the first datagram of that server for which
    /// [`answers`](crate::dns::message::answers) is true. The others may be of an attacker, so they do not end the
    /// wait.
    ///
    /// # Errors
    ///
    /// That of the system, or [`io::ErrorKind::TimedOut`] after `wait`.
    fn udp(&self, server: SocketAddr, query: &[u8], wait: Duration) -> impl Future<Output = io::Result<Vec<u8>>>;

    /// Sends `query` to `server` over a new TCP connection and returns the response, both with their two bytes of
    /// length on the wire and without them here.
    ///
    /// # Errors
    ///
    /// That of the system, or [`io::ErrorKind::TimedOut`] after `wait`.
    fn tcp(&self, server: SocketAddr, query: &[u8], wait: Duration) -> impl Future<Output = io::Result<Vec<u8>>>;

    /// Waits. Where every operation ends the first time that it is polled, no time comes.
    fn pause(&self, _time: Duration) -> impl Future<Output = ()> {
        std::future::pending()
    }

    /// The time.
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// The records of a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// The data, at least one.
    pub records: Vec<Data>,
    /// The seconds that they are still current.
    pub ttl: u32,
}

/// The resolver of a core.
#[derive(Debug)]
pub struct Resolver<T> {
    transport: T,
    random: rt_random::Source,
    config: RefCell<Rc<(Config, Hosts)>>,
    cache: RefCell<Cache>,
    /// The server that the next query starts with, when the configuration rotates them.
    turn: Cell<usize>,
}

impl<T: Transport> Resolver<T> {
    /// A resolver without answers.
    pub fn new(transport: T, config: Config, hosts: Hosts) -> Self {
        Resolver {
            transport,
            random: rt_random::Source::os(),
            config: RefCell::new(Rc::new((config, hosts))),
            cache: RefCell::default(),
            turn: Cell::new(0),
        }
    }

    /// Takes another configuration, for the queries that start from now on.
    pub fn configure(&self, config: Config, hosts: Hosts) {
        *self.config.borrow_mut() = Rc::new((config, hosts));
    }

    /// The addresses of `host`: itself when it is an address, those of `/etc/hosts` when it is there, and those of the
    /// DNS otherwise, where a short name is tried with the search list. IPv4 goes first.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] when it has none, [`Error::NoServer`] when that is not known.
    pub async fn lookup(&self, host: &str, family: Option<Family>) -> Result<Vec<IpAddr>, Error> {
        self.search(host, family, false).await.map(|(found, _)| found)
    }

    /// As [`Resolver::lookup`] with both families, for a connection: when the addresses of IPv4 are there, it waits
    /// [`RESOLUTION_DELAY`] at most for those of IPv6. Says too whether the addresses are all.
    ///
    /// # Errors
    ///
    /// Those of [`Resolver::lookup`].
    pub async fn lookup_soon(&self, host: &str) -> Result<(Vec<IpAddr>, bool), Error> {
        self.search(host, None, true).await
    }

    async fn search(&self, host: &str, family: Option<Family>, is_hurried: bool) -> Result<(Vec<IpAddr>, bool), Error> {
        let wanted = |address: &IpAddr| family.is_none_or(|family| address.is_ipv4() == (family == Family::V4));
        let missing = || Error::NotFound(host.to_owned());
        if let Ok(address) = host.parse::<IpAddr>() {
            return if wanted(&address) { Ok((vec![address], true)) } else { Err(missing()) };
        }
        let name = Name::parse(host).ok_or_else(missing)?;
        let config = Rc::clone(&self.config.borrow());
        let known = config.1.addresses(&name);
        let loopback = [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()];
        // The names of the machine itself never reach a server (RFC 6761, section 6.3).
        let known = if known.is_empty() && name.is_local() { &loopback } else { known };
        if !known.is_empty() {
            let mut found: Vec<IpAddr> = known.iter().copied().filter(wanted).collect();
            found.sort_by_key(IpAddr::is_ipv6);
            return if found.is_empty() { Err(missing()) } else { Ok((found, true)) };
        }
        for candidate in candidates(host, &name, &config.0) {
            let (found, is_whole) = self.addresses(&config.0, &candidate, family, is_hurried).await?;
            if !found.is_empty() {
                return Ok((found, is_whole));
            }
        }
        Err(missing())
    }

    async fn addresses(
        &self,
        config: &Config,
        name: &Name,
        family: Option<Family>,
        is_hurried: bool,
    ) -> Result<(Vec<IpAddr>, bool), Error> {
        let ask = async |kind, skipped| {
            if family == Some(skipped) { Ok(None) } else { self.find(config, name, kind).await.map(Some) }
        };
        let limit = |v4: &Result<Option<Entry>, Error>| {
            let is_enough = matches!(v4, Ok(Some(entry)) if !entry.records.is_empty());
            (is_hurried && is_enough).then(|| self.transport.pause(RESOLUTION_DELAY))
        };
        let (v4, v6) = both(ask(Type::A, Family::V6), ask(Type::Aaaa, Family::V4), limit).await;
        let is_whole = v6.is_some();
        let v6 = v6.unwrap_or(Ok(None));
        // One family is enough when the servers fail with the other.
        let failure = v4.as_ref().err().or(v6.as_ref().err()).cloned();
        let entries = [v4, v6].into_iter().flatten().flatten();
        let found: Vec<IpAddr> = entries
            .flat_map(|entry| entry.records)
            .filter_map(|data| if let Data::Address(address) = data { Some(address) } else { None })
            .collect();
        match failure {
            Some(e) if found.is_empty() => Err(e),
            _ => Ok((found, is_whole)),
        }
    }

    /// The records `kind` of the DNS for `name`, which is taken as a complete name.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] when it has none, [`Error::NoServer`] when that is not known.
    pub async fn resolve(&self, name: &str, kind: Type) -> Result<Answer, Error> {
        let missing = || Error::NotFound(name.to_owned());
        let config = Rc::clone(&self.config.borrow());
        let entry = self.find(&config.0, &Name::parse(name).ok_or_else(missing)?, kind).await?;
        if entry.records.is_empty() {
            return Err(missing());
        }
        // A second that has begun counts, so an answer that has just come has the time of its records.
        let left = entry.until.saturating_duration_since(self.transport.now()).as_nanos().div_ceil(NANOS_OF_A_SECOND);
        Ok(Answer { records: entry.records, ttl: u32::try_from(left).unwrap_or(u32::MAX) })
    }

    /// The names of an address, from its `PTR` records.
    ///
    /// # Errors
    ///
    /// As [`Resolver::resolve`].
    pub async fn reverse(&self, address: IpAddr) -> Result<Vec<Name>, Error> {
        let answer = self.resolve(&reverse_name(address), Type::Ptr).await?;
        let name = |data| if let Data::Name(name) = data { Some(name) } else { None };
        Ok(answer.records.into_iter().filter_map(name).collect())
    }

    /// The records of a name, from the cache or the servers. None is an answer too.
    async fn find(&self, config: &Config, name: &Name, kind: Type) -> Result<Entry, Error> {
        if let Some(entry) = self.cache.borrow().get(name, kind, self.transport.now()) {
            return Ok(entry.clone());
        }
        let (mut current, mut ttl) = (name.clone(), u32::MAX);
        for _ in 0..MOST_ALIASES {
            let response = self.ask(config, &current, kind).await?;
            let (end, records, chain_ttl) = follow(&response, &current, kind);
            ttl = ttl.min(chain_ttl);
            // A server may give only the alias, and then its records have their own query.
            if !records.is_empty() || end == current || response.status == Status::NoName {
                let ttl = if records.is_empty() { ttl.min(response.absent_ttl.unwrap_or(0)) } else { ttl };
                let now = self.transport.now();
                return Ok(self.cache.borrow_mut().put(name.clone(), kind, records, ttl, now));
            }
            current = end;
        }
        Err(Error::NoServer(name.to_string()))
    }

    /// Asks the servers in turn until one answers.
    async fn ask(&self, config: &Config, name: &Name, kind: Type) -> Result<Response, Error> {
        let failure = || Error::NoServer(name.to_string());
        let count = config.servers.len();
        let first = if config.rotate { self.turn.replace(self.turn.get().wrapping_add(1)) } else { 0 };
        for turn in 0..count * usize::try_from(config.attempts).unwrap_or(1) {
            let server = config.servers[first.wrapping_add(turn) % count];
            let id = u16::from_be_bytes(self.random.bytes().map_err(|_| failure())?);
            let query = query(id, name, kind);
            if let Some(response) = self.exchange(server, &query, config.timeout).await {
                return Ok(response);
            }
        }
        Err(failure())
    }

    /// The response of one server, or nothing when it fails.
    async fn exchange(&self, server: SocketAddr, query: &[u8], wait: Duration) -> Option<Response> {
        let message = self.transport.udp(server, query, wait).await.ok()?;
        let mut answer = response(&message, query)?;
        if answer.truncated {
            answer = response(&self.transport.tcp(server, query, wait).await.ok()?, query)?;
        }
        (!answer.truncated && !matches!(answer.status, Status::Failed(_))).then_some(answer)
    }
}

/// Waits for two futures at once. What `limit` gives for the first one is how long the second one has from then on.
async fn both<A, B, L: Future<Output = ()>>(
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
    limit: impl Fn(&A) -> Option<L>,
) -> (A, Option<B>) {
    let (mut first, mut second) = (pin!(first), pin!(second));
    let (mut one, mut other) = (None, None);
    let mut end: Option<Pin<Box<L>>> = None;
    poll_fn(|context| {
        if one.is_none()
            && let Poll::Ready(value) = first.as_mut().poll(context)
        {
            end = limit(&value).map(Box::pin);
            one = Some(value);
        }
        if other.is_none()
            && let Poll::Ready(value) = second.as_mut().poll(context)
        {
            other = Some(value);
        }
        let is_over = other.is_some() || end.as_mut().is_some_and(|end| end.as_mut().poll(context).is_ready());
        match one.take_if(|_| is_over) {
            Some(value) => Poll::Ready((value, other.take())),
            None => Poll::Pending,
        }
    })
    .await
}

/// A family of addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// IPv4.
    V4,
    /// IPv6.
    V6,
}

/// The names to try for `host`, resolv.conf(5).
fn candidates(host: &str, name: &Name, config: &Config) -> Vec<Name> {
    if host.ends_with('.') {
        return vec![name.clone()];
    }
    let searched = config.search.iter().filter_map(|domain| name.inside(domain));
    let dots = host.bytes().filter(|b| *b == b'.').count();
    if dots >= config.ndots {
        std::iter::once(name.clone()).chain(searched).collect()
    } else {
        searched.chain([name.clone()]).collect()
    }
}

/// Follows the aliases of `name` in a response. Returns the last name, its records and the shortest life of all of
/// them.
fn follow(response: &Response, name: &Name, kind: Type) -> (Name, Vec<Data>, u32) {
    let (mut current, mut ttl) = (name.clone(), u32::MAX);
    // Each step looks at all the records. The rest of a longer chain has a query of its own.
    for _ in 0..=MOST_ALIASES {
        let of_name =
            |wanted: Type| response.answers.iter().filter(move |r| r.kind == wanted).filter(|r| r.name == current);
        let records: Vec<_> = of_name(kind).collect();
        if !records.is_empty() {
            ttl = records.iter().fold(ttl, |ttl, record| ttl.min(record.ttl));
            return (current, records.into_iter().map(|record| record.data.clone()).collect(), ttl);
        }
        let Some((Data::Name(target), life)) = of_name(Type::Cname).next().map(|r| (&r.data, r.ttl)) else { break };
        (current, ttl) = (target.clone(), ttl.min(life));
    }
    (current, Vec::new(), ttl)
}

/// The name that has the `PTR` records of an address (RFC 1035, section 3.5, and RFC 3596, section 2.5).
fn reverse_name(address: IpAddr) -> String {
    match address {
        IpAddr::V4(address) => {
            let [a, b, c, d] = address.octets();
            format!("{d}.{c}.{b}.{a}.in-addr.arpa")
        }
        IpAddr::V6(address) => {
            const DIGITS: &[u8; 16] = b"0123456789abcdef";
            let halves = address.octets().into_iter().rev().flat_map(|byte| [byte & 0xf, byte >> 4]);
            let digits = halves.flat_map(|half| [char::from(DIGITS[usize::from(half)]), '.']);
            digits.chain("ip6.arpa".chars()).collect()
        }
    }
}
