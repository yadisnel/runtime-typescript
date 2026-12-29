//! The addresses and the errors of the engine as those of the standard library, and the other way round.

use std::io;
use std::net::{IpAddr, SocketAddr};

use rt_engine::engine::core::future::{ExceptionPtr, SystemError};
use rt_engine::engine::core::sstring::Sstring;
use rt_engine::engine::net::inet_address::InetAddress;
use rt_engine::engine::net::socket_address::unix_domain_addr_text;
use rt_engine::engine::net::socket_defs::{Ipv6Addr, SocketAddress};

use crate::socket::Place;

pub(crate) fn io_error(error: &ExceptionPtr) -> io::Error {
    let known = error.downcast_ref::<SystemError>().map(|e| io::Error::from_raw_os_error(e.code()));
    known.unwrap_or_else(|| io::Error::other(format!("{error:?}")))
}

pub(crate) fn engine_address(address: SocketAddr) -> io::Result<SocketAddress> {
    let text = Sstring::from(address.ip().to_string().as_str());
    let ip = InetAddress::from_sstring(&text).map_err(|e| io_error(&e))?;
    Ok(match address {
        SocketAddr::V6(v6) if v6.scope_id() != 0 => {
            SocketAddress::from_ipv6_addr_scope(&Ipv6Addr::from_inet_address(&ip, address.port()), v6.scope_id())
        }
        _ => SocketAddress::from_inet_address(&ip, address.port()),
    })
}

/// The place that an address of the engine names; empty for a socket of the Unix domain without a name.
pub(crate) fn place_of(address: &SocketAddress) -> io::Result<Place> {
    if address.is_af_unix() {
        const WITHOUT_NAME: &str = "{unnamed}";
        let name = unix_domain_addr_text(address);
        return Ok(Place::Unix(if name == WITHOUT_NAME { String::new() } else { name }));
    }
    let inet = address.addr();
    let bytes = inet.data_bytes();
    let v4 = <[u8; 4]>::try_from(bytes).map(IpAddr::from);
    let ip = v4.or_else(|_| <[u8; 16]>::try_from(bytes).map(IpAddr::from)).map_err(io::Error::other)?;
    Ok(Place::Ip(SocketAddr::new(ip, address.port())))
}
