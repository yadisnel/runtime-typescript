//! The records that a program reads from the DNS, from a server of the test that the program has in its `/etc/resolv.conf`.

#![cfg(target_os = "linux")]

use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr, UdpSocket};
use std::path::Path;
use std::process::Command;
use std::thread;

use rt_e2e::toolchain::{Toolchain, done};

/// Where the server is: an address of this machine that is not that of the server of Docker, with the port of the DNS,
/// since `/etc/resolv.conf` has no ports.
const SERVER: &str = "127.0.0.54";
const PORT: u16 = 53;
/// Runs `$2` with the file `$1` as its `/etc/resolv.conf`, which the rest of the machine does not see.
const WITH_FILE: &str = "mount --bind \"$1\" /etc/resolv.conf && exec timeout 60 \"$2\"";

/// The types of records, RFC 1035 (3.2.2), RFC 3596 and RFC 2782.
const A: u16 = 1;
const CNAME: u16 = 5;
const PTR: u16 = 12;
const MX: u16 = 15;
const TXT: u16 = 16;
const AAAA: u16 = 28;
const SRV: u16 = 33;
/// The bytes before the question of a message.
const HEAD: usize = 12;
/// The code of a name that is not there.
const MISSING: u8 = 3;

/// What the program prints.
const EXPECTED: &str = "\
192.0.2.7 300, 192.0.2.8 300
2001:db8::7 60
host.rt.test
mail.rt.test 10, spare.rt.test 20
v=spf1 |-all, one
nats.rt.test 4222 1 5
host.rt.test
192.0.2.7 192.0.2.8 2001:db8::7
ERR_DNS_NOTFOUND
ERR_DNS_NOTFOUND
";

/// A text after its length, as the DNS has the parts of a name and those of a `TXT` record.
fn part(text: &str) -> Vec<u8> {
    [&[u8::try_from(text.len()).expect("a short text")], text.as_bytes()].concat()
}

/// A name on the wire.
fn name(text: &str) -> Vec<u8> {
    text.split('.').flat_map(part).chain([0]).collect()
}

/// A record of numbers and a name, which lasts a minute.
fn numbered(numbers: &[u16], host: &str) -> (u32, Vec<u8>) {
    (60, numbers.iter().flat_map(|number| number.to_be_bytes()).chain(name(host)).collect())
}

/// The seconds and the data of each record of `host` of the type `kind`.
fn records(host: &str, kind: u16) -> Vec<(u32, Vec<u8>)> {
    match (host, kind) {
        ("host.rt.test", A) => [7, 8].map(|last| (300, Ipv4Addr::new(192, 0, 2, last).octets().to_vec())).to_vec(),
        ("host.rt.test", AAAA) => vec![(60, Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 7).octets().to_vec())],
        ("alias.rt.test", CNAME) | ("7.2.0.192.in-addr.arpa", PTR) => vec![numbered(&[], "host.rt.test")],
        ("rt.test", MX) => vec![numbered(&[10], "mail.rt.test"), numbered(&[20], "spare.rt.test")],
        ("rt.test", TXT) => vec![(60, [part("v=spf1 "), part("-all")].concat()), (60, part("one"))],
        ("_nats._tcp.rt.test", SRV) => vec![numbered(&[1, 5, 4222], "nats.rt.test")],
        _ => Vec::new(),
    }
}

/// The name and the type that a query asks for, and where its question ends.
fn question(query: &[u8]) -> (String, u16, usize) {
    let (mut parts, mut at) = (Vec::new(), HEAD);
    while query[at] != 0 {
        let end = at + 1 + usize::from(query[at]);
        parts.push(String::from_utf8_lossy(&query[at + 1..end]).to_ascii_lowercase());
        at = end;
    }
    // After the name go the type and the class, of two bytes each.
    (parts.join("."), u16::from_be_bytes([query[at + 1], query[at + 2]]), at + 5)
}

/// The answer to `query`, RFC 1035 (4.1).
fn answer(query: &[u8]) -> Vec<u8> {
    let (host, kind, end) = question(query);
    let found = records(&host, kind);
    let code = if host.starts_with("missing") { MISSING } else { 0 };
    let count = u8::try_from(found.len()).expect("few records");
    let mut message = [&query[..2], &[0x81, 0x80 | code, 0, 1, 0, count, 0, 0, 0, 0], &query[HEAD..end]].concat();
    for (seconds, data) in found {
        // The name of the record is that of the question.
        message.extend([0xc0, 12]);
        message.extend(kind.to_be_bytes());
        message.extend([0, 1]);
        message.extend(seconds.to_be_bytes());
        message.extend(u16::try_from(data.len()).expect("a short record").to_be_bytes());
        message.extend(data);
    }
    message
}

/// Answers what comes, until the end of the process.
fn serve() {
    let socket = UdpSocket::bind((SERVER, PORT)).expect("the port of the DNS, which a container may take");
    thread::spawn(move || {
        let mut room = [0; 1024];
        while let Ok((length, from)) = socket.recv_from(&mut room) {
            // One that left does not read its answer.
            let _ = socket.send_to(&answer(&room[..length]), from);
        }
    });
}

#[test]
fn a_program_reads_each_type_of_record() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("names", &folder.join("names"));
    let file = folder.join("names-resolv.conf");
    fs::write(&file, format!("nameserver {SERVER}\n")).expect("a file");
    serve();
    let mut command = Command::new("unshare");
    command.args(["--user", "--map-root-user", "--mount", "sh", "-c", WITH_FILE, "names"]).arg(&file).arg(&program);
    command.env("RT_CORES", "1");
    assert_eq!(String::from_utf8_lossy(&done(&mut command).stdout), EXPECTED);
}
