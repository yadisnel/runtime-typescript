//! The operations of `tcp` and `unix`.

use std::future::pending;
use std::io;
use std::net::{IpAddr, Shutdown, SocketAddr, SocketAddrV6};
use std::path::Path;
use std::time::Duration;

use rt_abi::calls::{Answer, Arguments, Table};
#[cfg(target_os = "linux")]
use rt_engine::engine::core::reactor::engine_is_ready;

use crate::calls::{Given, OPEN, Operation};
use crate::error::NetError;
use crate::link::Check;
use crate::socket::{Listener, Listening, Place, Stream, interface_number, split_zone};
use crate::{connect as eyeballs, names};

/// Adds a place to an answer.
pub(crate) fn add_place(answer: &mut Answer, place: &Place) {
    let (address, port, family) = place.parts();
    answer.numbers.extend([port.into(), family]);
    answer.texts.push(address);
}

/// The answer with the number of something new and its places.
pub(crate) fn opened(id: i64, places: &[Place]) -> Answer {
    let mut answer = Answer::of_numbers(vec![id]);
    for place in places {
        add_place(&mut answer, place);
    }
    answer
}

fn keep(stream: Stream, syscall: &'static str) -> Given {
    let (here, there) = stream.places().map_err(NetError::of(syscall, ""))?;
    let id = OPEN.with_borrow_mut(|open| open.streams.add(stream));
    Ok(opened(id, &[here, there]))
}

fn stream(id: i64, syscall: &'static str) -> Result<Stream, NetError> {
    OPEN.with_borrow(|open| open.streams.get(id).cloned()).ok_or_else(|| NetError::closed(syscall))
}

/// The nanoseconds that the program gave, if any.
pub(crate) fn time(given: &mut Arguments) -> Option<Duration> {
    given.given().map(Duration::from_nanos)
}

/// Waits for `time` on a core. Elsewhere nothing waits, so the time never comes.
pub async fn sleep(time: Duration) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        let mut alarm = rt_runtime::Alarm::default();
        alarm.set(time);
        return std::future::poll_fn(|context| alarm.poll_rung(context)).await;
    }
    let _ = time;
    pending::<()>().await;
}

/// Waits for `time` before something is tried again. Without an engine the thread waits, as for any operation of the
/// system.
pub async fn pause(time: Duration) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        return sleep(time).await;
    }
    std::thread::sleep(time);
}

/// What `operation` gives, unless it takes more than `wait`.
pub(crate) async fn limited<T>(
    wait: Option<Duration>,
    operation: impl Future<Output = Result<T, NetError>>,
) -> Option<Result<T, NetError>> {
    let mut operation = std::pin::pin!(operation);
    let mut limit = std::pin::pin!(async { if let Some(wait) = wait { sleep(wait).await } else { pending().await } });
    std::future::poll_fn(|context| {
        if let std::task::Poll::Ready(ended) = operation.as_mut().poll(context) {
            return std::task::Poll::Ready(Some(ended));
        }
        limit.as_mut().poll(context).map(|()| None)
    })
    .await
}

/// The place at `port` of an address, in the scope of its zone.
pub(crate) fn place_at(address: IpAddr, port: u16, scope: u32) -> SocketAddr {
    match address {
        IpAddr::V6(v6) => SocketAddrV6::new(v6, port, 0, scope).into(),
        IpAddr::V4(_) => SocketAddr::new(address, port),
    }
}

/// A host without its zone, and the number of the zone: `fe80::1%eth0` is an address of the interface `eth0`.
pub(crate) fn without_zone(host: &str) -> io::Result<(&str, u32)> {
    split_zone(host).map_or(Ok((host, 0)), |(address, zone)| Ok((address, interface_number(zone)?)))
}

/// The place at `port` of the text of an address.
fn read_place(text: &str, port: u16) -> io::Result<SocketAddr> {
    let (address, scope) = without_zone(text)?;
    let ip = address.parse().map_err(|_| io::ErrorKind::AddrNotAvailable)?;
    Ok(place_at(ip, port, scope))
}

/// The address and the port to listen on.
pub(crate) fn local(given: &mut Arguments, syscall: &'static str) -> Result<SocketAddr, NetError> {
    let (text, port) = (given.text(), given.given().unwrap_or_default());
    read_place(&text, port).map_err(NetError::of(syscall, &text))
}

/// Where and how to connect.
pub(crate) struct Target {
    host: String,
    port: u16,
    /// How long the program waits.
    pub(crate) wait: Option<Duration>,
    /// The address of this side, with port 0.
    from: Option<SocketAddr>,
    no_delay: bool,
    idle: Option<Duration>,
    check: Option<Check>,
}

impl Target {
    /// A place that a client of the library connects to, on the addresses that `check` accepts.
    pub(crate) fn new(host: &str, port: u16, wait: Option<Duration>, check: Option<Check>) -> Self {
        Self { host: host.to_owned(), port, wait, from: None, no_delay: true, idle: None, check }
    }

    /// Reads the arguments of [`Operation::Connect`].
    pub(crate) fn of(given: &mut Arguments) -> Result<Self, NetError> {
        let (host, port, wait) = (given.text(), given.given().unwrap_or_default(), time(given));
        let from = Some(given.text()).filter(|from| !from.is_empty());
        let from = from.map(|from| read_place(&from, 0).map_err(NetError::of("bind", &from))).transpose()?;
        Ok(Self { port, wait, from, no_delay: given.flag(), idle: time(given), host, check: None })
    }

    fn place(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// Finds the host and connects to the first of its addresses that answers.
    async fn reach(&self) -> Result<Stream, NetError> {
        let (name, scope) = without_zone(&self.host).map_err(NetError::of("connect", &self.place()))?;
        let (found, is_whole) = names::lookup_soon(name).await?;
        let reached = self.reach_one(&found, scope).await;
        if is_whole || reached.is_ok() {
            return reached;
        }
        // The addresses that were late are the last hope.
        let Ok(mut rest) = names::lookup(name, None).await else { return reached };
        rest.retain(|address| !found.contains(address));
        if rest.is_empty() { reached } else { self.reach_one(&rest, scope).await }
    }

    /// Connects to the first of `found` that answers.
    async fn reach_one(&self, found: &[IpAddr], scope: u32) -> Result<Stream, NetError> {
        let usable = |address: &IpAddr| self.from.is_none_or(|from| from.is_ipv4() == address.is_ipv4());
        let found = self.checked(found.iter().copied().filter(usable).collect())?;
        let attempt = |address| Stream::connect(place_at(address, self.port, scope), self.from, self.wait);
        eyeballs::connect(&found, attempt, sleep).await.map_err(NetError::of("connect", &self.place()))
    }

    /// The addresses that the client may use.
    fn checked(&self, mut found: Vec<IpAddr>) -> Result<Vec<IpAddr>, NetError> {
        let Some(check) = &self.check else { return Ok(found) };
        let mut refused = None;
        found.retain(|address| match check(*address) {
            Ok(()) => true,
            Err(why) => {
                refused = Some(why);
                false
            }
        });
        match refused {
            Some(why) if found.is_empty() => Err(NetError::blocked(&self.place(), &why)),
            _ => Ok(found),
        }
    }

    pub(crate) async fn connect(&self) -> Result<Stream, NetError> {
        let connected = limited(self.wait, self.reach()).await;
        let stream = connected.unwrap_or_else(|| Err(NetError::late("connect", &self.place())))?;
        stream.set_nodelay(self.no_delay).map_err(NetError::of("setsockopt", ""))?;
        stream.set_keep_alive(self.idle).map_err(NetError::of("setsockopt", ""))?;
        Ok(stream)
    }
}

pub(crate) async fn connect(mut given: Arguments) -> Given {
    keep(Target::of(&mut given)?.connect().await?, "connect")
}

pub(crate) async fn connect_unix(path: &Path) -> Given {
    let stream = Stream::connect_unix(path).await;
    keep(stream.map_err(NetError::of("connect", &path.to_string_lossy()))?, "connect")
}

pub(crate) async fn read(id: i64) -> Given {
    let read = stream(id, "read")?.read().await;
    read.map(Answer::of_bytes).map_err(NetError::of("read", ""))
}

pub(crate) async fn write(id: i64, data: Vec<u8>) -> Given {
    let written = stream(id, "write")?.write(data).await;
    written.map(|()| Answer::default()).map_err(NetError::of("write", ""))
}

pub(crate) fn stop_writes(id: i64) {
    if let Ok(stream) = stream(id, "write") {
        stream.stop_writes();
    }
}

/// Closing twice does nothing.
pub(crate) async fn close(id: i64) -> Given {
    let Some(stream) = OPEN.with_borrow_mut(|open| open.streams.take(id)) else { return Ok(Answer::default()) };
    stream.close().await.map(|()| Answer::default()).map_err(NetError::of("close", ""))
}

/// Closes the connections that the program left open.
pub(crate) fn stop(streams: Table<Stream>) {
    #[cfg(target_os = "linux")]
    if engine_is_ready() {
        for stream in streams.into_values() {
            rt_runtime::spawn(async move {
                // Nobody is left to tell.
                let _ = stream.close().await;
            });
        }
        return;
    }
    drop(streams);
}

pub(crate) async fn accept(id: i64) -> Given {
    let listener = OPEN.with_borrow(|open| open.listeners.get(id).cloned());
    let accepted = listener.ok_or_else(|| NetError::closed("accept"))?.accept().await;
    keep(accepted.map_err(NetError::of("accept", ""))?, "accept")
}

fn keep_listener(listener: Listener) -> Given {
    let place = listener.place().map_err(NetError::of("listen", ""))?;
    let id = OPEN.with_borrow_mut(|open| open.listeners.add(listener));
    Ok(opened(id, &[place]))
}

pub(crate) fn listen(given: &mut Arguments) -> Given {
    let address = local(given, "listen")?;
    let how = Listening::new(given.given(), given.flag());
    keep_listener(Listener::listen(address, how).map_err(NetError::of("listen", &address.to_string()))?)
}

pub(crate) fn listen_unix(path: &Path) -> Given {
    keep_listener(Listener::listen_unix(path).map_err(NetError::of("listen", &path.to_string_lossy()))?)
}

pub(crate) fn close_listener(id: i64) {
    if let Some(listener) = OPEN.with_borrow_mut(|open| open.listeners.take(id)) {
        listener.close();
    }
}

pub(crate) fn change(operation: Operation, given: &mut Arguments) -> Given {
    let syscall = if operation == Operation::Shutdown { "shutdown" } else { "setsockopt" };
    let stream = stream(given.number(), syscall)?;
    let changed = match operation {
        Operation::Shutdown => stream.shutdown(match given.number() {
            0 => Shutdown::Read,
            1 => Shutdown::Write,
            _ => Shutdown::Both,
        }),
        Operation::SetNoDelay => stream.set_nodelay(given.flag()),
        _ => stream.set_keep_alive(time(given)),
    };
    changed.map(|()| Answer::default()).map_err(NetError::of(syscall, ""))
}
