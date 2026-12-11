//! A listening socket inherited from another process becomes a listener of the shard (002 FR-013, FR-014): a blocking
//! `std` listener given as an `OwnedFd` accepts connections through the engine, on the main shard and on the others,
//! and a listener of the shard gives its descriptor to hand over.

#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use std::io::{Read, Write};
use std::os::fd::OwnedFd;

use rt_engine::engine::core::future::ExceptionPtr;
use rt_engine::engine::core::reactor::{listen_from_fd, listen_with};
use rt_engine::engine::core::smp::Smp;
use rt_engine::engine::core::thread::async_;
use rt_engine::engine::net::api::{ConnectedSocketInputStreamConfig, ListenOptions};
use rt_engine::engine::net::socket_defs::{Ipv4Addr, SocketAddress};
use rt_engine::engine_test_case;

engine_test_case!(an_inherited_socket_accepts_connections, {
    async_(|| -> Result<(), ExceptionPtr> {
        let std_listener =
            std::net::TcpListener::bind("127.0.0.1:0").map_err(ExceptionPtr::from)?;
        let port = std_listener.local_addr().map_err(ExceptionPtr::from)?.port();
        let address = SocketAddress::from_ipv4_addr(Ipv4Addr::from_string_port("127.0.0.1", port)?);
        let mut listener = listen_from_fd(OwnedFd::from(std_listener), address)?;
        assert!(listener.listening_fd().is_some());
        let client = std::thread::spawn(move || {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).expect("connects");
            stream.write_all(b"inherited").expect("writes");
            let mut reply = String::new();
            stream.read_to_string(&mut reply).expect("reads");
            reply
        });
        let mut connection = listener.accept().get()?.connection;
        let mut input = connection.input(ConnectedSocketInputStreamConfig::default());
        let got = input.read().get()?;
        assert_eq!(got.as_slice(), b"inherited");
        let mut output = connection.output(64);
        output.write_str("taken").get()?;
        output.flush().get()?;
        output.close().get()?;
        assert_eq!(client.join().expect("client"), "taken");
        Ok(())
    })
});

engine_test_case!(a_listener_of_the_shard_gives_its_descriptor, {
    async_(|| -> Result<(), ExceptionPtr> {
        let address = SocketAddress::from_ipv4_addr(Ipv4Addr::from_string_port("127.0.0.1", 0)?);
        let options = ListenOptions { reuse_address: true, ..ListenOptions::default() };
        let listener = listen_with(address, options)?;
        let fd = listener.listening_fd().expect("a descriptor");
        assert!(std::os::fd::AsRawFd::as_raw_fd(&fd) > 2);
        Ok(())
    })
});

// The other shards use another network stack than the main one; each takes an inherited socket.
engine_test_case!(every_shard_takes_an_inherited_socket, {
    async_(|| -> Result<(), ExceptionPtr> {
        for shard in 0..Smp::count() {
            let taken = Smp::submit_to(shard, move || -> Result<bool, ExceptionPtr> {
                let std_listener =
                    std::net::TcpListener::bind("127.0.0.1:0").map_err(ExceptionPtr::from)?;
                let port = std_listener.local_addr().map_err(ExceptionPtr::from)?.port();
                let address =
                    SocketAddress::from_ipv4_addr(Ipv4Addr::from_string_port("127.0.0.1", port)?);
                let listener = listen_from_fd(OwnedFd::from(std_listener), address)?;
                Ok(listener.listening_fd().is_some())
            })
            .get()?;
            assert!(taken, "shard {shard} took no socket");
        }
        Ok(())
    })
});
