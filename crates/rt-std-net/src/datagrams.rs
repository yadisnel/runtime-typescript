//! The operations of `udp`.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::rc::Rc;

use rt_abi::calls::{Answer, Arguments};

use crate::calls::{Given, OPEN, Operation};
use crate::dns::Family;
use crate::error::NetError;
use crate::names;
use crate::socket::{Datagrams, Place};
use crate::streams::{add_place, local, opened, place_at, without_zone};

fn socket(id: i64, syscall: &'static str) -> Result<Rc<Datagrams>, NetError> {
    OPEN.with_borrow(|open| open.datagrams.get(id).cloned()).ok_or_else(|| NetError::closed(syscall))
}

pub(crate) fn bind(given: &mut Arguments) -> Given {
    let address = local(given, "bind")?;
    let bound = Datagrams::bind(address, given.flag(), given.flag());
    let bound = bound.map_err(NetError::of("bind", &address.to_string()))?;
    let place = Place::Ip(bound.address().map_err(NetError::of("getsockname", ""))?);
    let id = OPEN.with_borrow_mut(|open| open.datagrams.add(Rc::new(bound)));
    Ok(opened(id, &[place]))
}

/// The address of `host` that `socket` can send to. A socket of IPv6 sends to IPv4 with a mapped address.
async fn target(socket: &Datagrams, host: &str, port: u16, syscall: &'static str) -> Result<SocketAddr, NetError> {
    let (name, scope) = without_zone(host).map_err(NetError::of(syscall, host))?;
    let is_v4 = socket.address().map_err(NetError::of("getsockname", ""))?.is_ipv4();
    let found = names::lookup(name, is_v4.then_some(Family::V4)).await?;
    // The resolver gives one address at least.
    let first = found.first().copied().ok_or_else(|| crate::dns::Error::NotFound(host.to_owned()))?;
    let address = match first {
        IpAddr::V4(v4) if !is_v4 => v4.to_ipv6_mapped().into(),
        _ => first,
    };
    Ok(place_at(address, port, scope))
}

pub(crate) async fn send(mut given: Arguments) -> Given {
    let socket = socket(given.number(), "send")?;
    let (host, port, data) = (given.text(), given.given(), given.data());
    let to = match port {
        Some(port) => Some(target(&socket, &host, port, "send").await?),
        None => None,
    };
    let place = to.map(|to| to.to_string()).unwrap_or_default();
    socket.send(&data, to).await.map(|()| Answer::default()).map_err(NetError::of("send", &place))
}

pub(crate) async fn receive(id: i64) -> Given {
    let (data, from) = socket(id, "recv")?.receive().await.map_err(NetError::of("recv", ""))?;
    let mut answer = Answer::of_bytes(data);
    add_place(&mut answer, &Place::Ip(from));
    Ok(answer)
}

pub(crate) async fn connect(mut given: Arguments) -> Given {
    let socket = socket(given.number(), "connect")?;
    let (host, port) = (given.text(), given.given().unwrap_or_default());
    let to = target(&socket, &host, port, "connect").await?;
    socket.connect(to).map(|()| Answer::default()).map_err(NetError::of("connect", &to.to_string()))
}

pub(crate) fn change(operation: Operation, given: &mut Arguments) -> Given {
    let id = given.number();
    if operation == Operation::CloseDatagrams {
        if let Some(socket) = OPEN.with_borrow_mut(|open| open.datagrams.take(id)) {
            socket.close();
        }
        return Ok(Answer::default());
    }
    let socket = socket(id, "setsockopt")?;
    let changed = match operation {
        Operation::SetMember => {
            let (group, interface) = (given.text(), given.text());
            let group = group.parse().map_err(|_| io::Error::from(io::ErrorKind::AddrNotAvailable));
            group.and_then(|group| socket.member(group, &interface, given.flag()))
        }
        Operation::SetBroadcast => socket.set_broadcast(given.flag()),
        _ => socket.set_ttl(given.given().unwrap_or_default()),
    };
    changed.map(|()| Answer::default()).map_err(NetError::of("setsockopt", ""))
}
