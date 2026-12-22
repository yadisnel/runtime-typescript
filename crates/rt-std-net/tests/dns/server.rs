//! A DNS server of the test.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};

use rt_std_net::dns::name::Name;

/// A record on the wire.
fn record(name: &str, kind: u16, ttl: u32, data: &[u8]) -> Vec<u8> {
    let name = Name::parse(name).expect(name);
    let length = u16::try_from(data.len()).expect("short data");
    [name.as_bytes(), &kind.to_be_bytes(), &[0, 1], &ttl.to_be_bytes(), &length.to_be_bytes(), data].concat()
}

/// An `A` or `AAAA` record.
pub fn address(name: &str, ttl: u32, text: &str) -> Vec<u8> {
    match text.parse().expect(text) {
        std::net::IpAddr::V4(v4) => record(name, 1, ttl, &v4.octets()),
        std::net::IpAddr::V6(v6) => record(name, 28, ttl, &v6.octets()),
    }
}

/// A `CNAME` record that lasts 60 seconds.
pub fn alias(name: &str, target: &str) -> Vec<u8> {
    record(name, 5, 60, Name::parse(target).expect(target).as_bytes())
}

/// A `PTR` record.
pub fn pointer(name: &str, target: &str) -> Vec<u8> {
    record(name, 12, 60, Name::parse(target).expect(target).as_bytes())
}

/// A `TXT` record of `count` parts of 200 bytes.
pub fn text(name: &str, count: usize) -> Vec<u8> {
    let part = [&[200][..], &[b'x'; 200]].concat();
    record(name, 16, 60, &part.repeat(count))
}

/// The response to `query` with `answers`.
pub fn reply(query: &[u8], code: u8, answers: &[Vec<u8>]) -> Vec<u8> {
    let mut message = query.to_vec();
    (message[2], message[3]) = (0x81, 0x80 | code);
    message[7] = u8::try_from(answers.len()).expect("few answers");
    [message, answers.concat()].concat()
}

/// What the server does with a query of a name and a type.
#[derive(Clone)]
pub enum Reaction {
    /// Answers with a code and records.
    Answer(u8, Vec<Vec<u8>>),
    /// Answers that nothing is there, with the seconds that this may be kept.
    Absent(u8, u32),
    /// Says nothing.
    Silence,
    /// Sends first the responses that an attacker would.
    Attacked(Vec<Vec<u8>>),
}

/// A server on a port of this machine, by UDP and by TCP.
#[derive(Clone)]
pub struct Server {
    pub place: SocketAddr,
    zone: Arc<Mutex<HashMap<(String, u16), Reaction>>>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    pub fn start() -> Server {
        let (udp, tcp) = loop {
            let udp = UdpSocket::bind("127.0.0.1:0").expect("a socket");
            if let Ok(tcp) = TcpListener::bind(udp.local_addr().expect("its address")) {
                break (udp, tcp);
            }
        };
        let server =
            Server { place: udp.local_addr().expect("its address"), zone: Arc::default(), asked: Arc::default() };
        let datagrams = server.clone();
        std::thread::spawn(move || {
            let mut buffer = [0; 512];
            while let Ok((length, client)) = udp.recv_from(&mut buffer) {
                for message in datagrams.answers("udp", &buffer[..length]) {
                    let message = if message.len() > 512 { cut(&buffer[..length]) } else { message };
                    udp.send_to(&message, client).expect("sent");
                }
            }
        });
        let streams = server.clone();
        std::thread::spawn(move || {
            for stream in tcp.incoming() {
                streams.serve(stream.expect("a connection")).expect("served");
            }
        });
        server
    }

    fn serve(&self, mut stream: TcpStream) -> io::Result<()> {
        let query = read_message(&mut stream)?;
        for message in self.answers("tcp", &query) {
            stream.write_all(&with_length(&message))?;
        }
        Ok(())
    }

    /// Sets what to do with a query.
    pub fn on(&self, name: &str, kind: u16, reaction: Reaction) {
        self.zone.lock().expect("the zone").insert((name.to_owned(), kind), reaction);
    }

    /// The queries so far, as `udp a.example 1`, and forgets them.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().expect("the queries"))
    }

    fn answers(&self, how: &str, query: &[u8]) -> Vec<Vec<u8>> {
        let (name, kind) = question(query);
        self.asked.lock().expect("the queries").push(format!("{how} {name} {kind}"));
        let reaction = self.zone.lock().expect("the zone").get(&(name.clone(), kind)).cloned();
        match reaction {
            None => vec![reply(query, 3, &[])],
            Some(Reaction::Silence) => vec![],
            Some(Reaction::Answer(code, records)) => vec![reply(query, code, &records)],
            Some(Reaction::Absent(code, seconds)) => {
                let mut message = reply(query, code, &[]);
                message[9] = 1;
                let data = [&[0; 18][..], &seconds.to_be_bytes()].concat();
                vec![[message, record("example", 6, seconds, &data)].concat()]
            }
            Some(Reaction::Attacked(records)) => {
                let false_records = [address(&name, 60, "203.0.113.66")];
                let mut other_number = reply(query, 0, &false_records);
                other_number[0] ^= 1;
                let mut other_name = reply(query, 0, &false_records);
                other_name[13] ^= 1;
                vec![b"noise".into(), other_number, other_name, reply(query, 0, &records)]
            }
        }
    }
}

/// The name and the type in a query.
fn question(query: &[u8]) -> (String, u16) {
    let (mut labels, mut at) = (Vec::new(), 12);
    while query[at] > 0 {
        let end = at + 1 + usize::from(query[at]);
        labels.push(String::from_utf8(query[at + 1..end].to_vec()).expect("text"));
        at = end;
    }
    (labels.join("."), u16::from_be_bytes([query[at + 1], query[at + 2]]))
}

/// The response that says to ask by TCP.
fn cut(query: &[u8]) -> Vec<u8> {
    let mut message = reply(query, 0, &[]);
    message[2] |= 2;
    message
}

fn with_length(message: &[u8]) -> Vec<u8> {
    [&u16::try_from(message.len()).expect("a length").to_be_bytes(), message].concat()
}

fn read_message(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut length = [0; 2];
    stream.read_exact(&mut length)?;
    let mut message = vec![0; u16::from_be_bytes(length).into()];
    stream.read_exact(&mut message)?;
    Ok(message)
}
