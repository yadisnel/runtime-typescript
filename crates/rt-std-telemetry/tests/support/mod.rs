//! A collector of this program, for the tests of what the threads send.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Reads a request as its lines and its body.
fn request(stream: &mut BufReader<TcpStream>) -> Option<(String, String)> {
    let (mut head, mut length) = (String::new(), 0);
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        let line = line.to_ascii_lowercase();
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
        head.push_str(&line);
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    Some((head, String::from_utf8_lossy(&body).into_owned()))
}

fn talk(stream: TcpStream, answers: &mut impl Iterator<Item = &'static str>, says: &Sender<(String, String)>) {
    let mut stream = BufReader::new(stream);
    while let Some(came) = request(&mut stream) {
        let answer = answers.next().unwrap_or("200 OK\r\n");
        // The test ends before the collector.
        let _ = says.send(came);
        if write!(stream.get_mut(), "HTTP/1.1 {answer}content-length: 0\r\n\r\n").is_err() {
            return;
        }
    }
}

/// A collector that gives `answers` and then 200, with its port and what comes to it.
pub fn collector(answers: &'static [&'static str]) -> (u16, Receiver<(String, String)>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a listener");
    let port = listener.local_addr().expect("an address").port();
    let (says, came) = channel();
    std::thread::spawn(move || {
        let mut answers = answers.iter().copied();
        while let Ok((stream, _)) = listener.accept() {
            talk(stream, &mut answers, &says);
        }
    });
    (port, came)
}
