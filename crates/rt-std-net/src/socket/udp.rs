//! The sockets of datagrams: those of the standard library, which has their options. On a core the engine says when there is
//! something to read or room to write, and elsewhere they block.

use std::cell::{Cell, RefCell};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

use super::turns::Turns;

/// The longest datagram.
const LONGEST: usize = 64 * 1024;
/// The most hops that a datagram can take.
const MOST_HOPS: u32 = 255;

pub(crate) struct Datagrams {
    socket: UdpSocket,
    #[cfg(target_os = "linux")]
    ready: Option<ready::Ready>,
    buffer: RefCell<Vec<u8>>,
    reads: Turns,
    writes: Turns,
    is_closed: Cell<bool>,
    /// Where it is connected.
    peer: Cell<Option<SocketAddr>>,
}

/// What a wait is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum For {
    Reading,
    Writing,
}

impl Datagrams {
    /// A socket on `address`, which others with `shared` may use at once.
    pub(crate) fn bind(address: SocketAddr, shared: bool, broadcast: bool) -> io::Result<Self> {
        #[cfg(target_os = "linux")]
        let socket = if shared { ready::bind_shared(address)? } else { UdpSocket::bind(address)? };
        #[cfg(not(target_os = "linux"))]
        let socket = if shared { return Err(io::ErrorKind::Unsupported.into()) } else { UdpSocket::bind(address)? };
        socket.set_broadcast(broadcast)?;
        Ok(Self {
            #[cfg(target_os = "linux")]
            ready: ready::Ready::of(&socket)?,
            socket,
            buffer: RefCell::new(vec![0; LONGEST]),
            reads: Turns::default(),
            writes: Turns::default(),
            is_closed: Cell::default(),
            peer: Cell::default(),
        })
    }

    /// Runs `operation` when it does not have to wait.
    async fn when_ready<T>(&self, what: For, operation: impl Fn(&UdpSocket) -> io::Result<T>) -> io::Result<T> {
        let turns = if what == For::Reading { &self.reads } else { &self.writes };
        let _turn = turns.next().await;
        loop {
            if self.is_closed.get() {
                return Err(io::ErrorKind::NotConnected.into());
            }
            match operation(&self.socket) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                #[cfg(target_os = "linux")]
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => match &self.ready {
                    Some(ready) => {
                        let waited = ready.wait(what).await;
                        // The end of the socket ends the wait with an error that says less.
                        if !self.is_closed.get() {
                            waited?;
                        }
                    }
                    None => return Err(e),
                },
                ended => return ended,
            }
        }
    }

    /// Sends a datagram to `to`, or where the socket is connected. Some systems take no address when it is.
    pub(crate) async fn send(&self, data: &[u8], to: Option<SocketAddr>) -> io::Result<()> {
        let to = to.filter(|to| self.peer.get() != Some(*to));
        self.when_ready(For::Writing, |socket| match to {
            Some(to) => socket.send_to(data, to).map(drop),
            None => socket.send(data).map(drop),
        })
        .await
    }

    /// The next datagram and who sent it.
    pub(crate) async fn receive(&self) -> io::Result<(Vec<u8>, SocketAddr)> {
        self.when_ready(For::Reading, |socket| {
            let mut buffer = self.buffer.borrow_mut();
            let (count, from) = socket.recv_from(&mut buffer)?;
            Ok((buffer[..count].to_vec(), from))
        })
        .await
    }

    pub(crate) fn connect(&self, to: SocketAddr) -> io::Result<()> {
        self.socket.connect(to)?;
        self.peer.set(Some(to));
        Ok(())
    }

    /// Joins or leaves a group: by the interface with the address `interface` for IPv4, and with that number for IPv6.
    pub(crate) fn member(&self, group: IpAddr, interface: &str, joins: bool) -> io::Result<()> {
        let invalid = |_| io::Error::from(io::ErrorKind::AddrNotAvailable);
        match group {
            IpAddr::V4(group) => {
                let none = Ok(Ipv4Addr::UNSPECIFIED);
                let by = if interface.is_empty() { none } else { interface.parse() }.map_err(invalid)?;
                let change = if joins { UdpSocket::join_multicast_v4 } else { UdpSocket::leave_multicast_v4 };
                change(&self.socket, &group, &by)
            }
            IpAddr::V6(group) => {
                let by = if interface.is_empty() { 0 } else { interface_number(interface)? };
                let change = if joins { UdpSocket::join_multicast_v6 } else { UdpSocket::leave_multicast_v6 };
                change(&self.socket, &group, by)
            }
        }
    }

    pub(crate) fn set_broadcast(&self, on: bool) -> io::Result<()> {
        self.socket.set_broadcast(on)
    }

    /// The hops of its datagrams, those of IPv4 and, for a socket of IPv6, also those of its own.
    pub(crate) fn set_ttl(&self, ttl: u32) -> io::Result<()> {
        if !(1..=MOST_HOPS).contains(&ttl) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        #[cfg(target_os = "linux")]
        if self.address()?.is_ipv6() {
            ready::set_hops(&self.socket, ttl)?;
        }
        self.socket.set_ttl(ttl)
    }

    pub(crate) fn address(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    /// Ends the operations that wait, and the ones after them.
    pub(crate) fn close(&self) {
        self.is_closed.set(true);
        #[cfg(target_os = "linux")]
        if let Some(ready) = &self.ready {
            ready.stop();
        }
    }
}

/// The number of an interface, by its number or its name.
pub(crate) fn interface_number(interface: &str) -> io::Result<u32> {
    if let Ok(number) = interface.parse() {
        return Ok(number);
    }
    let unknown = || io::Error::from(io::ErrorKind::AddrNotAvailable);
    if interface.contains('/') {
        return Err(unknown());
    }
    let number = std::fs::read_to_string(format!("/sys/class/net/{interface}/ifindex")).map_err(|_| unknown())?;
    number.trim().parse().map_err(|_| unknown())
}

/// The waits of the engine.
#[cfg(target_os = "linux")]
mod ready {
    use std::io;
    use std::net::{SocketAddr, UdpSocket};
    use std::os::fd::{AsFd as _, OwnedFd};
    use std::rc::Rc;

    use rt_engine::engine::core::internal::pollable_fd::PollableFd;
    use rt_engine::engine::core::posix::FileDesc;
    use rt_engine::engine::core::reactor::engine_is_ready;

    use super::super::core::detached;
    use super::For;
    use crate::address::{engine_address, io_error};

    const SOCK_DGRAM: i32 = 2;
    const SOCK_CLOEXEC: i32 = 0o2_000_000;
    const SOL_SOCKET: i32 = 1;
    const SO_REUSEPORT: i32 = 15;
    const IPPROTO_IPV6: i32 = 41;
    const IPV6_UNICAST_HOPS: i32 = 16;

    /// What says when a socket is ready, on a descriptor of its own.
    pub(super) struct Ready(Rc<std::cell::RefCell<PollableFd>>);

    impl Ready {
        /// Nothing without the engine, where the socket blocks.
        pub(super) fn of(socket: &UdpSocket) -> io::Result<Option<Self>> {
            if !engine_is_ready() {
                return Ok(None);
            }
            socket.set_nonblocking(true)?;
            let descriptor = PollableFd::from_file_desc(FileDesc::from(OwnedFd::from(socket.try_clone()?)));
            Ok(Some(Self(Rc::new(std::cell::RefCell::new(descriptor)))))
        }

        /// Waits until the socket is ready, or [`Ready::stop`].
        pub(super) async fn wait(&self, what: For) -> io::Result<()> {
            let descriptor = Rc::clone(&self.0);
            let waited = detached(async move {
                let waiting = match what {
                    For::Reading => descriptor.borrow_mut().readable(),
                    For::Writing => descriptor.borrow_mut().writeable(),
                };
                // The descriptor lives until the end of the wait.
                waiting.await
            });
            waited.await?.map_err(|e| io_error(&e))
        }

        pub(super) fn stop(&self) {
            self.0.borrow().abort_reader();
        }
    }

    /// Changes the hops of the datagrams of IPv6.
    pub(super) fn set_hops(socket: &UdpSocket, hops: u32) -> io::Result<()> {
        let descriptor = FileDesc::from(OwnedFd::from(socket.try_clone()?));
        let hops = i32::try_from(hops).map_err(io::Error::other)?;
        descriptor.setsockopt_int(IPPROTO_IPV6, IPV6_UNICAST_HOPS, hops).map(drop).map_err(|e| io_error(&e))
    }

    /// A socket on an address that others may use too, with `SO_REUSEPORT`.
    pub(super) fn bind_shared(address: SocketAddr) -> io::Result<UdpSocket> {
        let place = engine_address(address)?;
        let socket = FileDesc::socket(place.family().into(), SOCK_DGRAM | SOCK_CLOEXEC, 0).map_err(|e| io_error(&e))?;
        socket.setsockopt_int(SOL_SOCKET, SO_REUSEPORT, 1).map_err(|e| io_error(&e))?;
        socket.bind_address(&place).map_err(|e| io_error(&e))?;
        socket.as_fd().try_clone_to_owned().map(UdpSocket::from)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::fd::OwnedFd;

    use rt_engine::engine::core::posix::FileDesc;

    use super::*;

    #[test]
    fn a_socket_of_ipv6_changes_the_hops_of_both_families() {
        const HOPS: [(i32, i32); 2] = [(0, 2), (41, 16)];
        let socket = Datagrams::bind("[::]:0".parse().expect("an address"), false, false).expect("a socket");
        socket.set_ttl(7).expect("changed");
        let descriptor = FileDesc::from(OwnedFd::from(socket.socket.try_clone().expect("another descriptor")));
        for (level, name) in HOPS {
            assert!(matches!(descriptor.getsockopt_int(level, name), Ok(7)), "option {name} of {level}");
        }
    }
}
