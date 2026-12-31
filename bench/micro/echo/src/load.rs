//! Sends bytes to an echo server and reads them again: the nanoseconds of a byte of a long stream, and those of a message of
//! 64 bytes that comes back before the next one goes, in each round.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::thread::sleep;
use std::time::{Duration, Instant};

const ROUNDS: usize = 7;
const CHUNK: usize = 64 * 1024;
const CHUNKS: u32 = 16 * 1024;
const MESSAGE: usize = 64;
const MESSAGES: u32 = 50_000;

fn connected(port: u16) -> TcpStream {
    for _ in 0..1000 {
        if let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) {
            return stream;
        }
        sleep(Duration::from_millis(10));
    }
    panic!("nobody listens on {port}");
}

fn streamed(stream: &mut TcpStream, chunks: u32) {
    let mut writer = stream.try_clone().expect("another handle");
    let sender = std::thread::spawn(move || {
        let chunk = vec![7; CHUNK];
        (0..chunks).for_each(|_| writer.write_all(&chunk).expect("the server reads"));
    });
    let mut chunk = vec![0; CHUNK];
    (0..chunks).for_each(|_| stream.read_exact(&mut chunk).expect("the bytes come back"));
    sender.join().expect("everything is sent");
}

fn answered(stream: &mut TcpStream, messages: u32) {
    let mut message = [7; MESSAGE];
    for _ in 0..messages {
        stream.write_all(&message).expect("the server reads");
        stream.read_exact(&mut message).expect("the message comes back");
    }
}

fn rounds(units: f64, mut work: impl FnMut()) -> String {
    let times = (0..ROUNDS).map(|_| {
        let begin = Instant::now();
        work();
        (begin.elapsed().as_secs_f64() * 1e9 / units).to_string()
    });
    times.collect::<Vec<_>>().join(",")
}

fn main() {
    let mut given = std::env::args().skip(1).map(|text| text.parse::<u32>().expect("a number"));
    let port = given.next().and_then(|port| u16::try_from(port).ok()).expect("the port");
    // With 100 parts, a run that measures nothing says whether everything goes well.
    let parts = given.next().unwrap_or(1);
    let (chunks, messages) = (CHUNKS / parts, MESSAGES / parts);
    let mut stream = connected(port);
    stream.set_nodelay(true).expect("the option");
    let bytes = f64::from(chunks) * CHUNK as f64;
    let long = rounds(bytes, || streamed(&mut stream, chunks));
    let message = rounds(f64::from(messages), || answered(&mut stream, messages));
    stream.shutdown(Shutdown::Write).expect("the end");
    println!("{{\"stream\":[{long}],\"message\":[{message}]}}");
}
